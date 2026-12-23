-- Generates all 9 non-humanoid 48x48 creatures/cart + 3 iconic gear relics.
-- 100% pure layered Aseprite pixel art (ZERO AI generation).

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")
local out_dir = K.lib.join_path(K.palettes.repo_root, "art/aseprite")

local function save_sp(ctx, name, opts)
  K.save(ctx, K.lib.join_path(out_dir, name .. ".aseprite"), opts)
end

-- 1. BRONZE PUPPET (48x48 Qin automaton guardian with halberd & cyan talisman pennant)
do
  local c = K.new(48, 48)
  -- Sweeping crimson plume behind helm
  K.bezier_ribbon(c, { 21, 5 }, { 29, 5 }, { 30, 13 }, 2.4, 0.9, 27, 25, 24, 24)
  -- Legs & bronze greaves
  K.rect(c, 15, 34, 6, 7, 28); K.line(c, 15, 34, 15, 40, 29); K.line(c, 20, 34, 20, 40, 24)
  K.line(c, 16, 38, 19, 38, 18); K.rect(c, 14, 41, 7, 2, 9); K.line(c, 15, 41, 19, 41, 28)
  K.rect(c, 23, 34, 6, 7, 28); K.line(c, 23, 34, 23, 40, 29); K.line(c, 28, 34, 28, 40, 24)
  K.line(c, 24, 38, 27, 38, 18); K.rect(c, 23, 41, 7, 2, 9); K.line(c, 24, 41, 28, 41, 28)
  -- Crimson waist tassets + bronze center banner
  K.rect(c, 13, 29, 18, 7, 25); K.line(c, 13, 29, 20, 29, 26); K.line(c, 13, 35, 30, 35, 28)
  K.rect(c, 20, 29, 4, 8, 28); K.line(c, 20, 29, 20, 36, 29); K.line(c, 23, 29, 23, 36, 24)
  -- Ribbed bronze cuirass
  K.fill_poly(c, { { 13, 18 }, { 30, 18 }, { 28, 29 }, { 15, 29 } }, 28)
  K.line(c, 14, 18, 29, 18, 29); K.line(c, 14, 19, 15, 28, 29); K.line(c, 29, 19, 28, 28, 24)
  K.line(c, 15, 22, 28, 22, 8); K.line(c, 15, 26, 28, 26, 8)
  K.line(c, 16, 19, 19, 19, 18); K.line(c, 24, 19, 27, 19, 18) -- verdigris trim
  -- Octagonal glowing cyan spirit-core furnace
  K.ellipse(c, 21.5, 22.5, 3.6, 3.4, 0)
  K.ellipse(c, 21.5, 22.5, 2.2, 2.0, 30, true); K.px(c, 21, 21.5, 31, true)
  -- Curved lamellar pauldrons with verdigris rim
  K.shaded_ellipse(c, 11, 19, 4.4, 3.6, 29, 28, 24); K.line(c, 8, 22, 14, 22, 18)
  K.shaded_ellipse(c, 32, 19, 4.4, 3.6, 29, 28, 24); K.line(c, 29, 22, 35, 22, 18)
  -- Arms
  K.rect(c, 8, 23, 5, 9, 28); K.line(c, 8, 23, 8, 31, 29); K.line(c, 9, 28, 12, 28, 18)
  K.rect(c, 31, 24, 7, 4, 28); K.line(c, 31, 24, 37, 24, 29)
  -- Crested Qin bronze helm
  K.fill_poly(c, { { 17, 8 }, { 26, 8 }, { 28, 17 }, { 15, 17 } }, 28)
  K.line(c, 17, 8, 25, 8, 29); K.line(c, 16, 9, 16, 16, 29); K.line(c, 27, 9, 27, 16, 24)
  K.rect(c, 20, 5, 4, 4, 29); K.px(c, 20, 5, 31)
  K.px(c, 21, 9, 30, true); K.px(c, 22, 9, 30, true)
  -- Visor + fierce cyan eyes
  K.rect(c, 17, 12, 10, 3, 1)
  K.rect(c, 18, 13, 2, 1, 30, true); K.px(c, 18, 13, 31, true)
  K.rect(c, 24, 13, 2, 1, 30, true); K.px(c, 24, 13, 31, true)
  -- Upright halberd (Ji) + cyan talisman pennant
  K.line(c, 37, 10, 37, 42, 9); K.line(c, 38, 10, 38, 42, 8)
  K.rect(c, 36, 25, 3, 3, 28); K.px(c, 36, 25, 29)
  K.fill_poly(c, { { 37, 3 }, { 39, 11 }, { 36, 11 } }, 30)
  K.line(c, 37, 4, 37, 10, 31, true)
  K.bezier_ribbon(c, { 38, 12 }, { 43, 10 }, { 42, 16 }, 1.2, 0.8, 29, 28, 24, 16)
  K.fill_poly(c, { { 39, 14 }, { 42, 14 }, { 43, 22 }, { 41, 20 }, { 39, 22 } }, 30, true)
  K.line(c, 40, 15, 40, 19, 17)
  save_sp(c, "bronze_puppet")
end

-- 2. BRONZE SPIDER (48x48 Shang clockwork mechanical spider)
do
  local c = K.new(48, 48)
  local function leg(hx, hy, kx, ky, ax, ay, fx, fy, lit)
    local cm = lit and 28 or 10
    local cs = lit and 24 or 8
    local ch = lit and 29 or 28
    K.line(c, hx, hy + 1, kx, ky + 1, cs); K.line(c, hx, hy, kx, ky, cm); K.line(c, hx, hy - 1, kx, ky - 1, ch)
    K.line(c, kx, ky, ax, ay, cm); K.line(c, ax, ay, fx, fy, cm)
    K.ellipse(c, kx, ky, 1.5, 1.5, 29); K.px(c, kx - 0.5, ky - 0.5, 31)
    K.px(c, ax, ay, 18); K.px(c, fx, fy, 8)
  end
  leg(18, 19, 11, 12, 6, 17, 4, 24, true);  leg(29, 19, 36, 12, 41, 17, 43, 24, false)
  leg(17, 23, 9, 19, 4, 25, 3, 33, true);   leg(30, 23, 38, 19, 43, 25, 44, 33, false)
  leg(17, 26, 10, 27, 6, 33, 6, 40, true);  leg(30, 26, 37, 27, 41, 33, 41, 40, false)
  leg(18, 29, 13, 33, 12, 39, 14, 43, true); leg(29, 29, 34, 33, 35, 39, 33, 43, false)
  K.shaded_ellipse(c, 23.5, 16.5, 10.5, 8.8, 29, 28, 24)
  K.line(c, 16, 13, 31, 13, 18); K.line(c, 15, 18, 32, 18, 17); K.line(c, 23, 9, 23, 22, 18)
  K.ellipse(c, 23.5, 15.5, 3.0, 2.4, 0)
  K.ellipse(c, 23.5, 15.5, 1.8, 1.5, 30, true); K.px(c, 23, 15, 31, true)
  K.rect(c, 19, 23, 10, 3, 8); K.line(c, 19, 24, 28, 24, 29)
  K.shaded_ellipse(c, 23.5, 29.0, 7.6, 5.6, 29, 28, 24)
  K.line(c, 18, 27, 23, 26, 18); K.line(c, 24, 26, 29, 27, 18)
  K.rect(c, 18, 29, 11, 3, 1)
  for _, ex in ipairs({ { 19, 30 }, { 21, 30 }, { 22, 31 }, { 25, 31 }, { 26, 30 }, { 28, 30 } }) do
    K.px(c, ex[1], ex[2], 30, true)
  end
  K.px(c, 21, 30, 31, true); K.px(c, 26, 30, 31, true)
  K.line(c, 20, 33, 19, 37, 29); K.px(c, 19, 37, 31)
  K.line(c, 27, 33, 28, 37, 29); K.px(c, 28, 37, 31)
  save_sp(c, "bronze_spider")
end

-- 3. LANTERN MOTH (48x48 velvet wings + golden eye-spots + glowing lantern abdomen)
do
  local c = K.new(48, 48)
  -- Upper forewings
  K.fill_poly(c, { { 22, 16 }, { 5, 11 }, { 4, 21 }, { 12, 27 }, { 22, 24 } }, 5)
  K.fill_poly(c, { { 25, 16 }, { 42, 11 }, { 43, 21 }, { 35, 27 }, { 25, 24 } }, 3)
  -- Emerald wing border stripes
  K.line(c, 5, 11, 4, 21, 19); K.line(c, 6, 12, 5, 21, 18)
  K.line(c, 42, 11, 43, 21, 18); K.line(c, 41, 12, 42, 21, 17)
  K.line(c, 4, 21, 12, 27, 18); K.line(c, 43, 21, 35, 27, 17)
  -- Lower hindwings + swallow-tails
  K.fill_poly(c, { { 22, 24 }, { 10, 27 }, { 13, 39 }, { 21, 34 } }, 4)
  K.fill_poly(c, { { 25, 24 }, { 37, 27 }, { 34, 39 }, { 26, 34 } }, 2)
  K.line(c, 13, 38, 11, 43, 18); K.px(c, 11, 42, 20)
  K.line(c, 34, 38, 36, 43, 17); K.px(c, 36, 42, 19)
  -- Luminous golden eye-spots
  for _, cx in ipairs({ 13, 34 }) do
    K.ellipse(c, cx, 19, 3.8, 3.2, 24)
    K.ellipse(c, cx, 19, 2.6, 2.2, 28)
    K.ellipse(c, cx, 19, 1.5, 1.3, 29)
    K.px(c, cx - 0.5, 18.5, 31, true)
  end
  -- Fuzzy thorax + glowing lantern abdomen
  K.shaded_ellipse(c, 23.5, 17.5, 3.8, 4.2, 6, 4, 2)
  K.shaded_ellipse(c, 23.5, 29.0, 4.2, 7.2, 29, 28, 24)
  K.ellipse(c, 23.5, 29.5, 2.0, 3.0, 30, true); K.px(c, 23, 29, 31, true)
  K.line(c, 20, 26, 27, 26, 24); K.line(c, 20, 31, 27, 31, 24); K.line(c, 21, 34, 26, 34, 24)
  -- Head & feathery golden antennae
  K.ellipse(c, 23.5, 13, 2.8, 2.4, 3)
  K.px(c, 22, 13, 30, true); K.px(c, 25, 13, 30, true)
  K.bezier_ribbon(c, { 21, 11 }, { 18, 6 }, { 13, 6 }, 1.0, 0.5, 29, 28, 24, 16)
  K.bezier_ribbon(c, { 26, 11 }, { 29, 6 }, { 34, 6 }, 1.0, 0.5, 29, 28, 24, 16)
  save_sp(c, "lantern_moth")
end

-- 4. MOSS JIANGSHI (48x48 classic hopping cavern undead)
do
  local c = K.new(48, 48)
  -- Boots
  K.rect(c, 17, 39, 5, 4, 1); K.rect(c, 26, 39, 5, 4, 1)
  -- Tattered Qing funeral robe
  for y = 22, 39 do
    local sp = math.floor((y - 22) * 0.25)
    for x = 15 - sp, 32 + sp do
      if not (y == 39 and ((x + 1) % 4 == 0)) then
        K.px(c, x, y, (x < 19) and 4 or (x > 28 and 2 or 3))
      end
    end
  end
  K.rect(c, 19, 26, 10, 8, 2); K.line(c, 19, 26, 28, 26, 29); K.line(c, 19, 33, 28, 33, 28)
  K.rect(c, 22, 28, 4, 4, 28); K.px(c, 23, 29, 29)
  K.line(c, 23, 21, 23, 38, 28)
  -- Outstretched arms + clawed jade hands
  K.rect(c, 7, 21, 10, 6, 3); K.line(c, 7, 21, 16, 21, 4); K.line(c, 7, 26, 16, 26, 1)
  K.rect(c, 31, 21, 10, 6, 2); K.line(c, 31, 21, 40, 21, 3); K.line(c, 31, 26, 40, 26, 1)
  K.rect(c, 4, 22, 4, 4, 19); K.line(c, 3, 22, 2, 25, 1)
  K.rect(c, 40, 22, 4, 4, 18); K.line(c, 44, 22, 45, 25, 1)
  -- Pale sunken jade face + blazing red eyes + fangs
  K.shaded_ellipse(c, 23.5, 15.5, 6.2, 5.8, 21, 19, 17)
  K.rect(c, 19, 14, 3, 2, 1); K.px(c, 20, 15, 26, true); K.px(c, 20, 14, 27, true)
  K.rect(c, 25, 14, 3, 2, 1); K.px(c, 26, 15, 26, true); K.px(c, 26, 14, 27, true)
  K.line(c, 21, 19, 26, 19, 1); K.px(c, 22, 20, 31); K.px(c, 25, 20, 31)
  -- Round Qing funeral cap + red button
  K.ellipse(c, 23.5, 9.5, 7.6, 3.6, 2); K.ellipse(c, 22, 8.2, 4.2, 1.6, 4)
  K.line(c, 16, 11, 31, 11, 3); K.ellipse(c, 23.5, 5.5, 2.0, 1.5, 25); K.px(c, 23, 5, 27)
  -- Yellow Daoist talisman over brow
  K.rect(c, 22, 11, 4, 8, 29); K.line(c, 22, 11, 22, 18, 31)
  K.px(c, 23, 13, 25); K.px(c, 24, 15, 26); K.px(c, 23, 17, 25)
  -- Lush emerald moss clusters
  for _, mc in ipairs({ { 16, 9, 2.4, 1.6 }, { 28, 10, 2.2, 1.4 }, { 14, 21, 3.0, 1.8 }, { 33, 21, 2.6, 1.7 }, { 16, 35, 2.6, 1.6 }, { 30, 34, 2.2, 1.5 } }) do
    K.ellipse(c, mc[1], mc[2], mc[3], mc[4], 18); K.px(c, mc[1] - 1, mc[2] - 1, 21)
  end
  K.px(c, 14, 20, 22, true); K.px(c, 31, 33, 22, true)
  save_sp(c, "moss_jiangshi")
end

-- 5. SWORD SPIRIT SENTINEL (48x48 radiant floating greatsword + rune ring)
do
  local c = K.new(48, 48)
  -- Orbiting golden Dao rune ring behind blade
  for a = 0, 359, 6 do
    local rad = math.rad(a)
    local rx = 23.5 + math.cos(rad) * 14.0
    local ry = 22.5 + math.sin(rad) * 14.0
    K.px(c, rx, ry, (ry < 20) and 29 or 28)
  end
  -- Flowing azure spirit ribbons
  K.bezier_ribbon(c, { 16, 20 }, { 5, 16 }, { 8, 35 }, 2.0, 0.8, 31, 30, 14, 28)
  K.bezier_ribbon(c, { 31, 20 }, { 42, 16 }, { 39, 35 }, 2.0, 0.8, 30, 14, 5, 28)
  -- Spectral shoulder pauldrons
  K.fill_poly(c, { { 10, 16 }, { 19, 18 }, { 17, 25 }, { 10, 22 } }, 5)
  K.fill_poly(c, { { 37, 16 }, { 28, 18 }, { 30, 25 }, { 37, 22 } }, 4)
  K.line(c, 10, 16, 18, 18, 30); K.line(c, 37, 16, 29, 18, 15)
  -- Centerpiece upright radiant greatsword!
  K.fill_poly(c, { { 23.5, 3 }, { 27, 12 }, { 27, 30 }, { 20, 30 }, { 20, 12 } }, 14)
  K.fill_poly(c, { { 23.5, 3 }, { 23.5, 30 }, { 20, 30 }, { 20, 12 } }, 30)
  K.line(c, 23.5, 5, 23.5, 29, 31, true)
  -- Golden winged crossguard + hilt + glowing tassel
  K.fill_poly(c, { { 14, 30 }, { 33, 30 }, { 30, 34 }, { 17, 34 } }, 28)
  K.line(c, 14, 30, 32, 30, 29); K.px(c, 23.5, 31.5, 30, true)
  K.rect(c, 22, 34, 3, 7, 25); K.ellipse(c, 23.5, 41.5, 2.2, 2.2, 29)
  K.star_mote(c, 23.5, 3, false, 31, 30)
  K.star_mote(c, 11, 11, false, 31, 30)
  K.star_mote(c, 36, 12, false, 31, 30)
  save_sp(c, "sword_spirit_sentinel", { outline_glow = false })
end

-- 6. TRIBULATION SPIRIT (48x48 crackling thundercloud warrior + 5 golden drums)
do
  local c = K.new(48, 48)
  -- Arc of 5 golden thunder drums behind shoulders
  local drums = { { 10, 17 }, { 15, 9 }, { 23.5, 6 }, { 32, 9 }, { 37, 17 } }
  for i = 1, 4 do K.line(c, drums[i][1], drums[i][2], drums[i + 1][1], drums[i + 1][2], 24) end
  for _, d in ipairs(drums) do
    K.shaded_ellipse(c, d[1], d[2], 3.2, 3.2, 29, 28, 24)
    K.px(c, d[1], d[2], 25)
  end
  -- Swirling lower thundercloud vortex
  K.ellipse(c, 23.5, 35, 8.5, 5.0, 3)
  K.ellipse(c, 23.5, 39, 5.5, 3.5, 2)
  K.ellipse(c, 23.5, 42, 2.5, 2.0, 4)
  -- Broad storm-indigo cloud warrior torso
  K.shaded_ellipse(c, 23.5, 24, 11.5, 9.5, 6, 4, 2)
  K.shaded_ellipse(c, 11, 23, 5.0, 4.2, 7, 5, 3)
  K.shaded_ellipse(c, 36, 23, 5.0, 4.2, 6, 4, 2)
  -- Wrathful head + electric horns
  K.shaded_ellipse(c, 23.5, 16, 6.2, 5.4, 6, 4, 2)
  K.line(c, 18, 12, 14, 7, 30, true); K.line(c, 29, 12, 33, 7, 30, true)
  -- Blinding golden-white eyes + crackling chest runes
  K.rect(c, 19, 15, 3, 2, 31, true); K.rect(c, 25, 15, 3, 2, 31, true)
  K.line(c, 23.5, 20, 20, 25, 30, true); K.line(c, 20, 25, 26, 25, 31, true); K.line(c, 26, 25, 22, 31, 30, true)
  K.line(c, 9, 25, 5, 32, 30, true); K.line(c, 38, 25, 42, 32, 30, true)
  save_sp(c, "tribulation_spirit", { outline_glow = false })
end

-- 7. HEART DEMON SHADOW (48x48 haunting phantom wraith with cracked porcelain mask)
do
  local c = K.new(48, 48)
  -- Floating tattered ink-and-crimson robes
  K.fill_poly(c, { { 15, 18 }, { 32, 18 }, { 37, 37 }, { 31, 34 }, { 28, 42 }, { 23, 37 }, { 19, 43 }, { 15, 35 }, { 10, 38 } }, 2)
  K.fill_poly(c, { { 15, 18 }, { 20, 18 }, { 14, 37 }, { 10, 38 } }, 4)
  -- Crimson torn spirit sash streaks
  K.line(c, 18, 22, 29, 32, 25); K.line(c, 19, 22, 30, 32, 24)
  K.line(c, 27, 25, 17, 36, 25)
  -- Wide shadowy arms + wicked claws reaching forward
  K.fill_poly(c, { { 15, 19 }, { 6, 20 }, { 9, 29 }, { 16, 26 } }, 3)
  K.fill_poly(c, { { 32, 19 }, { 41, 20 }, { 38, 29 }, { 31, 26 } }, 2)
  K.line(c, 6, 20, 3, 17, 1); K.line(c, 6, 22, 2, 21, 1); K.line(c, 6, 24, 3, 25, 1)
  K.line(c, 41, 20, 44, 17, 1); K.line(c, 41, 22, 45, 21, 1); K.line(c, 41, 24, 44, 25, 1)
  -- Hood + cracked porcelain-white mask!
  K.shaded_ellipse(c, 23.5, 12.5, 7.6, 6.8, 4, 2, 1)
  K.shaded_ellipse(c, 23.5, 13.0, 5.2, 5.0, 31, 15, 13)
  K.line(c, 26, 9, 25, 13, 1); K.line(c, 25, 13, 27, 17, 1)
  K.rect(c, 20, 12, 2, 2, 26, true); K.px(c, 20, 12, 31, true)
  K.rect(c, 25, 12, 2, 2, 26, true); K.px(c, 25, 12, 31, true)
  K.wisp(c, 9, 13, 27, 25); K.wisp(c, 38, 12, 27, 25)
  save_sp(c, "heart_demon_shadow", { outline_glow = false })
end

-- 8. SENTIENT PILL (48x48 golden-jade celestial elixir pill spirit)
do
  local c = K.new(48, 48)
  -- Radiant golden orbiting qi halo
  for a = 0, 359, 8 do
    local rad = math.rad(a)
    local hx = 23.5 + math.cos(rad) * 15.5
    local hy = 24.5 + math.sin(rad) * 10.5
    K.px(c, hx, hy, (a % 32 == 0) and 31 or 29, true)
  end
  -- Swirling crimson-gold alchemy ribbons
  K.bezier_ribbon(c, { 12, 29 }, { 6, 20 }, { 14, 12 }, 1.6, 0.8, 29, 26, 24, 24)
  K.bezier_ribbon(c, { 35, 29 }, { 41, 20 }, { 33, 12 }, 1.6, 0.8, 29, 28, 24, 24)
  -- Cute plump celestial elixir pill orb!
  K.shaded_ellipse(c, 23.5, 24.5, 10.5, 10.5, 29, 28, 24)
  K.shaded_ellipse(c, 23.5, 24.5, 7.6, 7.6, 22, 20, 18)
  K.ellipse(c, 20.5, 20.5, 2.5, 1.8, 31)
  -- Adorable glowing eyes & smile!
  K.rect(c, 19, 24, 2, 3, 1); K.px(c, 19, 24, 31, true)
  K.rect(c, 26, 24, 2, 3, 1); K.px(c, 26, 24, 31, true)
  K.px(c, 22, 28, 24); K.px(c, 23, 29, 24); K.px(c, 24, 29, 24); K.px(c, 25, 28, 24)
  K.star_mote(c, 11, 10, false, 31, 30)
  K.star_mote(c, 37, 13, false, 31, 29)
  save_sp(c, "sentient_pill", { outline_glow = false })
end

-- 9. SPIRIT OX CART (48x48 Biaoju escort cart + jade-horned spirit ox)
do
  local c = K.new(48, 48)
  -- Banner pole & crimson Biaoju escort flag on cart
  K.line(c, 10, 6, 10, 26, 10)
  K.fill_poly(c, { { 11, 7 }, { 21, 9 }, { 19, 15 }, { 11, 14 } }, 26)
  K.line(c, 12, 10, 17, 11, 29)
  -- Wooden covered cart body (left half)
  K.rect(c, 4, 20, 19, 14, 10); K.line(c, 4, 20, 22, 20, 28)
  K.fill_poly(c, { { 2, 20 }, { 13.5, 13 }, { 25, 20 } }, 25)
  K.line(c, 3, 19, 13.5, 13, 27); K.line(c, 13.5, 13, 24, 19, 24)
  K.rect(c, 7, 24, 13, 7, 28); K.line(c, 7, 24, 19, 24, 29) -- cargo crate slats
  K.px(c, 13, 27, 30, true) -- glowing ward seal
  -- Cart spoke wheel
  K.ellipse(c, 13, 36, 6.2, 6.2, 8); K.ellipse(c, 13, 36, 4.4, 4.4, 10); K.ellipse(c, 13, 36, 2.6, 2.6, 1)
  K.line(c, 13, 31, 13, 41, 28); K.line(c, 8, 36, 18, 36, 28); K.px(c, 13, 36, 29)
  -- Yoke shaft connecting cart to ox
  K.line(c, 22, 29, 31, 27, 10); K.line(c, 22, 30, 31, 28, 8)
  -- Jade-horned Spirit Ox (right half)
  K.rect(c, 27, 33, 4, 8, 13); K.rect(c, 36, 33, 4, 8, 12)
  K.line(c, 27, 40, 30, 40, 8); K.line(c, 36, 40, 39, 40, 8)
  K.shaded_ellipse(c, 33, 29, 8.5, 6.0, 31, 14, 12)
  -- Harness sash
  K.line(c, 30, 23, 32, 34, 25); K.line(c, 31, 23, 33, 34, 28)
  -- Ox head, muzzle & curved glowing jade horns!
  K.shaded_ellipse(c, 41, 26, 4.5, 4.2, 31, 15, 13)
  K.ellipse(c, 43, 28, 2.5, 2.0, 28); K.px(c, 41, 25, 1)
  K.bezier_ribbon(c, { 39, 23 }, { 37, 18 }, { 42, 16 }, 1.5, 0.7, 22, 20, 18, 16)
  K.bezier_ribbon(c, { 42, 23 }, { 46, 19 }, { 46, 15 }, 1.4, 0.7, 22, 20, 18, 16)
  save_sp(c, "spirit_ox_cart")
end

-- 10. STARFALL HEAVEN JIAN (48x48 razor-clean diagonal blade + orbiting star motes)
do
  local c = K.new(48, 48)
  local ox, oy, s2 = 17.0, 31.0, 0.70710678
  -- Flowing crimson silk tassel
  K.bezier_ribbon(c, { 8, 40 }, { 10, 45 }, { 16, 43 }, 1.8, 0.7, 27, 25, 24, 20)
  K.ellipse(c, 9.5, 38.5, 2.5, 2.5, 28); K.px(c, 8.5, 37.5, 31); K.px(c, 9.5, 38.5, 30, true)
  -- Wrapped crimson grip
  for s = 0, 5 do
    local hx, hy = 11 + s, 36 - s
    K.ellipse(c, hx, hy, 1.6, 1.6, (s % 2 == 0) and 25 or 24)
    K.px(c, hx - 1, hy - 1, (s % 2 == 0) and 27 or 29)
  end
  -- Winged golden cloud-scroll crossguard
  K.bezier_ribbon(c, { 11, 25 }, { 17, 31 }, { 23, 37 }, 1.8, 1.8, 31, 29, 24, 24)
  K.bezier_ribbon(c, { 11, 25 }, { 11, 22 }, { 13, 21 }, 1.4, 0.7, 31, 29, 28, 12)
  K.bezier_ribbon(c, { 23, 37 }, { 26, 37 }, { 27, 35 }, 1.4, 0.7, 29, 28, 24, 12)
  -- Razor-tapered starlight blade
  for y = 4, 33 do
    for x = 15, 44 do
      local dx, dy = x - ox, y - oy
      local t = (dx - dy) * s2
      local u = (dx + dy) * s2
      if t >= 1.2 and t <= 36.2 then
        local hw = (t < 4.5) and (3.2 - (t - 1.2) * 0.1) or ((t < 27.5) and (2.85 - (t - 4.5) * 0.02) or math.max(0.0, 2.38 * (1.0 - (t - 27.5) / 8.7)))
        if math.abs(u) <= hw then
          local nu = math.abs(u) / math.max(hw, 0.01)
          if math.abs(u) < 0.62 and t < 31 then
            K.px(c, x, y, (math.floor(t) % 5 == 0) and 30 or 3, math.floor(t) % 5 == 0)
          elseif u < 0 then
            K.px(c, x, y, (nu > 0.72) and ((t > 26) and 31 or 15) or ((nu > 0.35) and 13 or 6))
          else
            K.px(c, x, y, (nu > 0.78) and 5 or ((nu > 0.38) and 3 or 2))
          end
        end
      end
    end
  end
  K.px(c, 17, 30, 30, true); K.px(c, 16, 30, 31, true)
  K.px(c, 42, 6, 31, true); K.px(c, 41, 7, 30, true)
  K.star_mote(c, 28, 13, true, 31, 30)
  K.star_mote(c, 40, 16, false, 31, 30)
  K.star_mote(c, 34, 7, false, 31, 30)
  save_sp(c, "starfall_heaven_jian", { outline_glow = false })
end

-- 11. DRAGON SCALE WAR ROBE (48x48 sculpted emerald-gold armor icon)
do
  local c = K.new(48, 48)
  -- Flared dark emerald martial sleeves
  K.fill_poly(c, { { 8, 14 }, { 15, 14 }, { 15, 28 }, { 4, 28 } }, 17)
  K.fill_poly(c, { { 32, 14 }, { 39, 14 }, { 43, 28 }, { 32, 28 } }, 16)
  K.line(c, 5, 27, 14, 27, 29); K.line(c, 33, 27, 42, 27, 28)
  -- Flared armored battle skirt tassets
  K.fill_poly(c, { { 14, 28 }, { 33, 28 }, { 40, 42 }, { 7, 42 } }, 18)
  K.fill_poly(c, { { 28, 28 }, { 33, 28 }, { 40, 42 }, { 30, 42 } }, 17)
  K.rect(c, 20, 28, 8, 14, 19)
  K.line(c, 20, 28, 20, 41, 29); K.line(c, 27, 28, 27, 41, 28)
  K.line(c, 8, 41, 39, 41, 28); K.line(c, 9, 40, 20, 40, 29)
  K.line(c, 19, 29, 19, 40, 26); K.line(c, 28, 29, 28, 40, 25)
  K.line(c, 23.5, 33, 21.5, 36, 29); K.line(c, 24.5, 33, 26.5, 36, 28)
  K.line(c, 21.5, 36, 23.5, 39, 28); K.line(c, 26.5, 36, 24.5, 39, 28)
  K.px(c, 23.5, 36, 30, true)
  -- Emerald dragon-scale chest cuirass
  K.fill_poly(c, { { 16, 10 }, { 31, 10 }, { 33, 27 }, { 14, 27 } }, 18)
  K.fill_poly(c, { { 27, 10 }, { 31, 10 }, { 33, 27 }, { 28, 27 } }, 16)
  K.rect(c, 21, 10, 6, 4, 1)
  for row = 0, 3 do
    local sy = 16 + row * 3
    local off = (row % 2 == 0) and 0 or 2
    for sx = 17 + off, 29, 4 do
      K.px(c, sx, sy, 21); K.px(c, sx + 1, sy, 19); K.px(c, sx, sy + 1, 16); K.px(c, sx + 1, sy + 1, 16)
    end
  end
  -- Crossed gold-and-ivory Hanfu lapel collar
  K.line(c, 18, 10, 24, 18, 26); K.line(c, 19, 10, 25, 18, 31); K.line(c, 20, 10, 26, 18, 28)
  K.line(c, 29, 10, 26, 14, 25); K.line(c, 28, 10, 25, 14, 29)
  -- Swept winged golden dragon pauldrons
  K.shaded_ellipse(c, 11, 14, 5.2, 4.0, 29, 28, 24); K.line(c, 7, 11, 4, 8, 31); K.px(c, 11, 13, 22)
  K.shaded_ellipse(c, 36, 14, 5.2, 4.0, 29, 28, 24); K.line(c, 40, 11, 43, 8, 29); K.px(c, 36, 13, 22)
  -- Broad crimson sash & jade dragon clasp
  K.rect(c, 14, 26, 20, 4, 25); K.line(c, 14, 26, 27, 26, 29); K.line(c, 14, 29, 33, 29, 24)
  K.rect(c, 20, 25, 8, 5, 28); K.line(c, 20, 25, 26, 25, 29); K.px(c, 20, 25, 31)
  K.rect(c, 22, 26, 4, 3, 20); K.px(c, 22, 26, 31, true); K.px(c, 23, 26, 30, true)
  save_sp(c, "dragon_scale_war_robe")
end

-- 12. YAMA SOUL JUDGE STAFF (48x48 obsidian Khakkhara + crimson ribbons + halo rings)
do
  local c = K.new(48, 48)
  -- Fluttering crimson underworld silk ribbons
  K.bezier_ribbon(c, { 27, 20 }, { 21, 22 }, { 19, 31 }, 1.6, 0.7, 27, 25, 24, 20)
  K.bezier_ribbon(c, { 29, 21 }, { 32, 26 }, { 26, 32 }, 1.4, 0.6, 26, 25, 24, 18)
  -- Diagonal obsidian-iron shaft
  K.thick_line(c, 8, 40, 29, 19, 1.4, 2)
  K.line(c, 7, 39, 28, 18, 5)
  -- Bronze collar bands + golden butt-cap
  for _, ct in ipairs({ { 13, 35 }, { 21, 27 }, { 28, 20 } }) do
    K.line(c, ct[1] - 2, ct[2] - 2, ct[1] + 2, ct[2] + 2, 28)
    K.line(c, ct[1] - 2, ct[2] - 2, ct[1], ct[2], 31)
  end
  K.fill_poly(c, { { 4, 43 }, { 9, 38 }, { 10, 41 }, { 7, 44 } }, 28); K.px(c, 6, 41, 31)
  -- Grand arched golden Khakkhara halo ring
  for a = 0, 359, 4 do
    local rad = math.rad(a)
    local hx = 34.5 + math.cos(rad) * 8.2
    local hy = 13.5 + math.sin(rad) * 8.2
    K.ellipse(c, hx, hy, 1.2, 1.2, (hx + hy < 48) and 29 or 28)
  end
  K.fill_poly(c, { { 40, 4 }, { 43, 8 }, { 39, 9 } }, 29); K.px(c, 40, 5, 31)
  -- 6 tiny dangling golden jingling rings
  for _, rc in ipairs({ { 25, 11 }, { 24, 16 }, { 26, 21 }, { 35, 23 }, { 40, 21 }, { 43, 17 } }) do
    K.ellipse(c, rc[1], rc[2], 1.5, 1.5, 29)
    K.erase(c, rc[1], rc[2])
  end
  -- Floating faceted crimson-and-cyan Karma Lantern / Soul Eye
  K.fill_poly(c, { { 34.5, 9 }, { 38.5, 13.5 }, { 34.5, 18 }, { 30.5, 13.5 } }, 26)
  K.fill_poly(c, { { 34.5, 11 }, { 36.5, 13.5 }, { 34.5, 16 }, { 32.5, 13.5 } }, 30, true)
  K.px(c, 34.5, 13.5, 31, true)
  K.star_mote(c, 42, 6, false, 31, 29)
  save_sp(c, "yama_soul_judge_staff", { outline_glow = false })
end

print("BUILT 12 HANDCRAFTED CREATURE, CART, AND RELIC SPRITES.")
