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

-- 1. BRONZE PUPPET (V2 lean heroic 3/4 Qin bronze war-automaton facing left)
do
  local c = K.new(48, 48)
  K.ellipse(c, 22, 44, 11.0, 1.8, 1)
  -- Sweeping crimson horsehair plume behind Qin helm
  K.bezier_ribbon(c, { 22, 5 }, { 31, 4 }, { 33, 13 }, 2.2, 0.7, 27, 25, 24, 22)
  -- Upright angled Ji war-halberd + fluttering cyan talisman pennant
  K.line(c, 37, 8, 36, 43, 9); K.line(c, 38, 8, 37, 43, 10)
  K.fill_poly(c, { { 37, 2 }, { 39, 10 }, { 35, 10 } }, 15)
  K.line(c, 37, 3, 37, 9, 31)
  K.line(c, 38, 10, 42, 13, 28); K.line(c, 38, 11, 41, 15, 29)
  K.fill_poly(c, { { 39, 14 }, { 42, 14 }, { 43, 22 }, { 41, 20 }, { 39, 22 } }, 30, true)
  K.line(c, 40, 15, 40, 19, 17)
  -- Separated striding articulated bronze greaves
  K.fill_poly(c, { { 16, 33 }, { 20, 33 }, { 19, 44 }, { 14, 44 } }, 28)
  K.line(c, 16, 34, 15, 43, 29); K.line(c, 15, 38, 19, 38, 18)
  K.fill_poly(c, { { 24, 33 }, { 28, 33 }, { 30, 44 }, { 25, 44 } }, 24)
  K.line(c, 25, 34, 26, 43, 28); K.line(c, 25, 38, 29, 38, 18)
  -- Crimson waist tassets + bronze center apron banner
  K.fill_poly(c, { { 15, 28 }, { 20, 28 }, { 17, 36 }, { 12, 35 } }, 25)
  K.fill_poly(c, { { 24, 28 }, { 29, 28 }, { 32, 35 }, { 27, 36 } }, 24)
  K.rect_bevel(c, 20, 28, 5, 8, 29, 28, 24); K.line(c, 21, 30, 23, 30, 18)
  -- Tapered ribbed Qin bronze cuirass
  K.fill_poly(c, { { 14, 18 }, { 30, 18 }, { 28, 28 }, { 16, 28 } }, 28)
  K.fill_poly(c, { { 14, 18 }, { 22, 18 }, { 21, 28 }, { 16, 28 } }, 29)
  K.line(c, 15, 22, 29, 22, 8); K.line(c, 16, 25, 28, 25, 8)
  K.line(c, 16, 18, 20, 18, 18); K.line(c, 24, 18, 28, 18, 18)
  -- Octagonal glowing cyan spirit-core furnace
  K.ellipse(c, 22, 23, 3.0, 2.8, 1)
  K.ellipse(c, 22, 23, 1.8, 1.8, 30, true); K.px(c, 21.5, 22.5, 31, true)
  -- Lamellar pauldrons + dynamic arms
  K.dither_ellipse(c, 13, 19, 3.8, 3.0, 29, 28, 24); K.line(c, 10, 21, 16, 21, 18)
  K.dither_ellipse(c, 31, 19, 3.8, 3.0, 29, 28, 24); K.line(c, 28, 21, 34, 21, 18)
  K.fill_poly(c, { { 13, 21 }, { 10, 28 }, { 13, 31 }, { 16, 26 } }, 28)
  K.fill_poly(c, { { 30, 21 }, { 37, 24 }, { 36, 27 }, { 29, 25 } }, 28)
  -- Lean sculpted Qin bronze war-helm facing 3/4 left
  K.fill_poly(c, { { 17, 8 }, { 26, 8 }, { 27, 16 }, { 22, 18 }, { 16, 15 } }, 28)
  K.fill_poly(c, { { 17, 8 }, { 22, 8 }, { 22, 16 }, { 16, 14 } }, 29)
  K.rect(c, 20, 5, 4, 3, 29); K.px(c, 20, 5, 31)
  K.rect(c, 16, 11, 9, 3, 1)
  K.px(c, 18, 12, 30, true); K.px(c, 23, 12, 30, true)
  save_sp(c, "bronze_puppet")
end

-- 2. BRONZE SPIDER (V2 crisp 3/4 Shang clockwork arachnid with Taotie carapace)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 42, 14.0, 2.0, 1)
  local function leg(hx, hy, kx, ky, ax, ay, fx, fy, lit)
    local cm = lit and 28 or 10
    local cs = lit and 24 or 8
    local ch = lit and 29 or 28
    K.line(c, hx, hy + 1, kx, ky + 1, cs); K.line(c, hx, hy, kx, ky, cm); K.line(c, hx, hy - 1, kx, ky - 1, ch)
    K.line(c, kx, ky, ax, ay, cm); K.line(c, ax, ay, fx, fy, cs)
    K.ellipse(c, kx, ky, 1.4, 1.4, 29); K.px(c, kx - 0.5, ky - 0.5, 31)
    K.px(c, ax, ay, 18); K.px(c, fx, fy, 1)
  end
  leg(18, 20, 10, 11, 5, 17, 3, 26, true);  leg(29, 20, 37, 11, 42, 17, 44, 26, false)
  leg(17, 23, 8, 19, 3, 27, 2, 35, true);   leg(30, 23, 39, 19, 44, 27, 45, 35, false)
  leg(17, 26, 10, 28, 6, 35, 6, 42, true);  leg(30, 26, 37, 28, 41, 35, 41, 42, false)
  leg(19, 29, 13, 34, 12, 40, 14, 44, true); leg(28, 29, 34, 34, 35, 40, 33, 44, false)
  -- Domed Shang Taotie bronze-and-verdigris carapace
  K.dither_ellipse(c, 23.5, 17.5, 10.5, 8.2, 29, 28, 24)
  K.line(c, 16, 13, 31, 13, 18); K.line(c, 15, 18, 32, 18, 17); K.line(c, 23.5, 9, 23.5, 22, 18)
  K.ellipse(c, 23.5, 16.0, 2.8, 2.2, 1)
  K.ellipse(c, 23.5, 16.0, 1.5, 1.4, 30, true); K.px(c, 23, 15.5, 31, true)
  -- Segmented waist ring & recessed multi-lens optic head
  K.rect_bevel(c, 19, 24, 9, 3, 28, 10, 8)
  K.fill_poly(c, { { 17, 27 }, { 30, 27 }, { 31, 32 }, { 27, 36 }, { 20, 36 }, { 16, 32 } }, 28)
  K.line(c, 18, 27, 29, 27, 29); K.line(c, 18, 35, 29, 35, 18)
  K.rect(c, 18, 30, 11, 3, 1)
  for _, ex in ipairs({ { 19, 31 }, { 21, 31 }, { 22, 32 }, { 25, 32 }, { 26, 31 }, { 28, 31 } }) do
    K.px(c, ex[1], ex[2], 30, true)
  end
  K.px(c, 21, 31, 31, true); K.px(c, 26, 31, 31, true)
  -- Sharp curved bronze mandibles
  K.line(c, 20, 36, 18, 41, 29); K.px(c, 18, 41, 31)
  K.line(c, 27, 36, 29, 41, 29); K.px(c, 29, 41, 31)
  save_sp(c, "bronze_spider")
end

-- 3. LANTERN MOTH (V2 organic scalloped-wing giant velvet nocturnal moth)
do
  local c = K.new(48, 48)
  -- Sweeping curved forewings (indigo-velvet with emerald scalloped rims & veins)
  K.fill_poly(c, { { 22, 16 }, { 7, 8 }, { 3, 17 }, { 6, 24 }, { 14, 27 }, { 22, 23 } }, 5)
  K.fill_poly(c, { { 21, 16 }, { 9, 10 }, { 6, 17 }, { 11, 24 }, { 20, 22 } }, 4)
  K.fill_poly(c, { { 25, 16 }, { 40, 8 }, { 44, 17 }, { 41, 24 }, { 33, 27 }, { 25, 23 } }, 3)
  K.fill_poly(c, { { 26, 16 }, { 38, 10 }, { 41, 17 }, { 36, 24 }, { 27, 22 } }, 2)
  K.line(c, 7, 8, 3, 17, 20); K.line(c, 3, 17, 6, 24, 19); K.line(c, 6, 24, 14, 27, 18)
  K.line(c, 40, 8, 44, 17, 19); K.line(c, 44, 17, 41, 24, 18); K.line(c, 41, 24, 33, 27, 17)
  -- Delicate venation lines
  K.line(c, 20, 17, 8, 13, 14); K.line(c, 20, 20, 9, 22, 14)
  K.line(c, 27, 17, 39, 13, 6); K.line(c, 27, 20, 38, 22, 6)
  -- Long sweeping swallowtail hindwings
  K.fill_poly(c, { { 22, 23 }, { 9, 27 }, { 12, 39 }, { 16, 36 }, { 21, 33 } }, 4)
  K.fill_poly(c, { { 25, 23 }, { 38, 27 }, { 35, 39 }, { 31, 36 }, { 26, 33 } }, 2)
  K.line(c, 12, 38, 10, 44, 20); K.px(c, 10, 43, 31)
  K.line(c, 35, 38, 37, 44, 18); K.px(c, 37, 43, 20)
  -- Luminous golden eye-spots
  for _, cx in ipairs({ 13, 34 }) do
    K.ellipse(c, cx, 18, 3.6, 3.0, 24)
    K.ellipse(c, cx, 18, 2.4, 2.0, 28)
    K.ellipse(c, cx, 18, 1.3, 1.1, 29)
    K.px(c, cx - 0.5, 17.5, 31, true)
  end
  -- Fuzzy dark thorax & warm glowing amber-gold segmented lantern abdomen
  K.dither_ellipse(c, 23.5, 17.0, 3.8, 4.0, 6, 4, 2)
  K.dither_ellipse(c, 23.5, 29.0, 4.0, 7.2, 29, 28, 24)
  K.ellipse(c, 23.5, 29.5, 1.8, 2.8, 30, true); K.px(c, 23, 29, 31, true)
  K.line(c, 20, 26, 27, 26, 24); K.line(c, 20, 31, 27, 31, 24); K.line(c, 21, 34, 26, 34, 24)
  -- Head & delicate feathery golden antennae
  K.ellipse(c, 23.5, 12.5, 2.6, 2.2, 3)
  K.px(c, 22, 12.5, 30, true); K.px(c, 25, 12.5, 30, true)
  K.bezier_ribbon(c, { 21, 10 }, { 17, 5 }, { 12, 5 }, 0.9, 0.4, 29, 28, 24, 16)
  K.bezier_ribbon(c, { 26, 10 }, { 30, 5 }, { 35, 5 }, 0.9, 0.4, 29, 28, 24, 16)
  K.star_mote(c, 7, 36, false, 31, 29); K.star_mote(c, 41, 34, false, 31, 30)
  save_sp(c, "lantern_moth")
end

-- 4. MOSS JIANGSHI (V2 lean hunched 3/4 hopping Qing Jiangshi lunging left)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 44, 10.0, 1.6, 1)
  -- Mid-hop angled dark boots
  K.fill_poly(c, { { 18, 36 }, { 22, 36 }, { 20, 42 }, { 16, 42 } }, 1)
  K.fill_poly(c, { { 26, 35 }, { 30, 35 }, { 31, 41 }, { 27, 41 } }, 2)
  -- Lean tattered Qing burial robe with parted lower hem
  K.fill_poly(c, { { 18, 20 }, { 29, 20 }, { 33, 38 }, { 25, 39 }, { 24, 33 }, { 21, 39 }, { 15, 37 } }, 3)
  K.fill_poly(c, { { 18, 20 }, { 23, 20 }, { 21, 38 }, { 15, 37 } }, 4)
  K.rect_bevel(c, 20, 24, 7, 6, 29, 28, 24); K.rect(c, 22, 26, 3, 2, 2)
  K.line(c, 23, 20, 23, 33, 28)
  -- Both outstretched clawed pale-jade arms lunging left-front!
  K.fill_poly(c, { { 24, 21 }, { 11, 21 }, { 11, 25 }, { 22, 25 } }, 4)
  K.fill_poly(c, { { 19, 24 }, { 7, 25 }, { 7, 29 }, { 19, 28 } }, 3)
  K.rect(c, 7, 21, 4, 3, 19); K.line(c, 6, 21, 4, 24, 1)
  K.rect(c, 4, 25, 4, 4, 18); K.line(c, 3, 25, 2, 28, 1)
  -- Lean gaunt sunken jade face facing 3/4 left + blazing red eyes + fangs
  K.fill_poly(c, { { 18, 10 }, { 27, 10 }, { 29, 15 }, { 26, 19 }, { 21, 20 }, { 17, 17 }, { 17, 13 } }, 19)
  K.fill_poly(c, { { 18, 10 }, { 24, 10 }, { 24, 18 }, { 18, 17 } }, 21)
  K.rect(c, 18, 14, 2, 2, 1); K.px(c, 18, 14, 26, true)
  K.rect(c, 23, 14, 2, 2, 1); K.px(c, 23, 14, 26, true)
  K.line(c, 18, 18, 23, 18, 1); K.px(c, 19, 19, 31); K.px(c, 22, 19, 31)
  -- Qing funeral cap + red bead + fluttering yellow cinnabar talisman
  K.ellipse(c, 23, 9, 6.8, 3.0, 2); K.ellipse(c, 22, 8, 3.8, 1.4, 4)
  K.line(c, 17, 11, 29, 11, 18); K.ellipse(c, 23, 5, 1.8, 1.4, 25); K.px(c, 23, 5, 27)
  K.rect(c, 19, 10, 4, 8, 29); K.px(c, 20, 12, 25); K.px(c, 21, 14, 26); K.px(c, 20, 16, 25)
  -- Lush emerald cave-moss clusters
  for _, mc in ipairs({ { 27, 9, 2.4, 1.5 }, { 29, 21, 2.6, 1.8 }, { 16, 35, 2.4, 1.5 }, { 30, 34, 2.3, 1.6 } }) do
    K.ellipse(c, mc[1], mc[2], mc[3], mc[4], 18); K.px(c, mc[1] - 1, mc[2] - 1, 21)
  end
  K.px(c, 28, 20, 22, true)
  save_sp(c, "moss_jiangshi")
end

-- 5. SWORD SPIRIT SENTINEL (V2 radiant hovering greatsword + tilted rune ring depth)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 44, 10.0, 1.6, 14); K.ellipse(c, 24, 44, 6.0, 1.0, 31)
  -- BACK half of tilted golden Dao rune ring
  for a = 180, 359, 6 do
    local rad = math.rad(a)
    local rx = 24 + math.cos(rad) * 15.0
    local ry = 22 + math.sin(rad) * 5.8
    K.px(c, rx, ry, 28, false)
  end
  -- Flowing azure spirit ribbons behind blade
  K.bezier_ribbon(c, { 17, 20 }, { 6, 14 }, { 9, 35 }, 1.8, 0.7, 31, 30, 14, 24)
  K.bezier_ribbon(c, { 31, 20 }, { 42, 14 }, { 39, 35 }, 1.8, 0.7, 30, 14, 5, 24)
  -- Floating layered spectral shoulder armor
  K.fill_poly(c, { { 10, 15 }, { 19, 17 }, { 17, 24 }, { 10, 21 } }, 5)
  K.fill_poly(c, { { 38, 15 }, { 29, 17 }, { 31, 24 }, { 38, 21 } }, 4)
  K.line(c, 10, 15, 18, 17, 30); K.line(c, 38, 15, 30, 17, 15)
  -- Centerpiece upright radiant jade-steel greatsword
  K.fill_poly(c, { { 24, 3 }, { 27.5, 12 }, { 27.5, 29 }, { 20.5, 29 }, { 20.5, 12 } }, 14)
  K.fill_poly(c, { { 24, 3 }, { 24, 29 }, { 20.5, 29 }, { 20.5, 12 } }, 30)
  K.line(c, 24, 5, 24, 28, 31, true)
  -- Golden winged crossguard + wrapped hilt + glowing tassel
  K.fill_poly(c, { { 14, 29 }, { 34, 29 }, { 31, 33 }, { 17, 33 } }, 28)
  K.line(c, 14, 29, 33, 29, 29); K.px(c, 24, 30.5, 30, true)
  K.rect(c, 22, 33, 4, 6, 25); K.ellipse(c, 24, 40.5, 2.0, 2.0, 29)
  -- FRONT half of tilted golden Dao rune ring
  for a = 0, 180, 5 do
    local rad = math.rad(a)
    local rx = 24 + math.cos(rad) * 15.0
    local ry = 22 + math.sin(rad) * 5.8
    K.px(c, rx, ry, 29, false)
  end
  K.star_mote(c, 24, 3, false, 31, 30)
  K.star_mote(c, 11, 10, false, 31, 30)
  K.star_mote(c, 37, 11, false, 31, 30)
  save_sp(c, "sword_spirit_sentinel", { outline_glow = false })
end

-- 6. TRIBULATION SPIRIT (V2 fierce 3/4 Lei Gong storm-warrior + 5 golden drums)
do
  local c = K.new(48, 48)
  -- Arc of 5 carved golden-and-crimson thunder drums (Leigu) behind shoulders
  local drums = { { 9, 17 }, { 14, 9 }, { 24, 5 }, { 34, 9 }, { 39, 17 } }
  for i = 1, 4 do K.line(c, drums[i][1], drums[i][2], drums[i + 1][1], drums[i + 1][2], 24) end
  for _, d in ipairs(drums) do
    K.dither_ellipse(c, d[1], d[2], 3.2, 3.2, 29, 28, 24)
    K.ellipse(c, d[1], d[2], 1.5, 1.5, 25)
    K.px(c, d[1], d[2], 31)
  end
  -- Swirling lower dark-violet vortex funnel
  K.ellipse(c, 24, 35, 9.0, 3.8, 3); K.line(c, 16, 35, 31, 35, 5)
  K.ellipse(c, 24, 39, 6.2, 2.8, 2); K.line(c, 19, 39, 28, 39, 4)
  K.ellipse(c, 24, 43, 3.2, 1.8, 1); K.px(c, 24, 43, 30, true)
  -- Muscular tapered storm-indigo warrior torso
  K.fill_poly(c, { { 14, 18 }, { 34, 18 }, { 29, 33 }, { 19, 33 } }, 4)
  K.fill_poly(c, { { 14, 18 }, { 23, 18 }, { 22, 33 }, { 19, 33 } }, 6)
  K.line(c, 16, 20, 20, 26, 30, true); K.line(c, 20, 26, 27, 25, 31, true); K.line(c, 27, 25, 23, 32, 30, true)
  -- Raised dynamic clawed arms channeling crackling arcs!
  K.fill_poly(c, { { 14, 19 }, { 7, 22 }, { 6, 28 }, { 12, 26 } }, 5)
  K.fill_poly(c, { { 34, 19 }, { 41, 22 }, { 42, 28 }, { 36, 26 } }, 4)
  K.line(c, 6, 28, 4, 35, 30, true); K.line(c, 42, 28, 44, 35, 30, true)
  -- Fierce storm-horned head facing 3/4 left
  K.fill_poly(c, { { 18, 11 }, { 28, 11 }, { 30, 17 }, { 25, 21 }, { 19, 20 }, { 17, 16 } }, 5)
  K.fill_poly(c, { { 18, 11 }, { 24, 11 }, { 24, 19 }, { 18, 18 } }, 6)
  K.line(c, 18, 11, 13, 6, 30, true); K.line(c, 28, 11, 33, 6, 30, true)
  K.rect(c, 19, 15, 2, 2, 31, true); K.rect(c, 24, 15, 2, 2, 31, true)
  save_sp(c, "tribulation_spirit", { outline_glow = false })
end

-- 7. HEART DEMON SHADOW (V2 gaunt slender 3/4 inner-demon phantom + cracked mask)
do
  local c = K.new(48, 48)
  -- Subtle hollow crimson aura ring on BASE behind cowl
  for a = 0, 359, 6 do
    local rad = math.rad(a)
    K.px(c, 24 + math.cos(rad) * 10.0, 13 + math.sin(rad) * 10.0, 25, false)
  end
  K.ellipse(c, 24, 13, 8.6, 8.6, 1, false)
  -- Slender tattered ink-and-crimson flowing robes
  K.fill_poly(c, {
    { 19, 20 }, { 29, 20 }, { 31, 30 }, { 34, 41 },
    { 29, 37 }, { 27, 45 }, { 24, 38 }, { 20, 44 },
    { 17, 36 }, { 14, 41 }, { 17, 30 },
  }, 2)
  K.fill_poly(c, { { 19, 20 }, { 25, 20 }, { 24, 34 }, { 18, 32 } }, 4)
  -- Torn crimson sash streaks
  K.line(c, 20, 22, 29, 34, 26); K.line(c, 27, 23, 18, 36, 25)
  -- Slender reaching clawed shadowy arms
  K.bezier_ribbon(c, { 19, 21 }, { 11, 24 }, { 9, 34 }, 1.6, 0.5, 14, 4, 2, 20)
  K.bezier_ribbon(c, { 29, 21 }, { 37, 24 }, { 39, 34 }, 1.6, 0.5, 14, 4, 2, 20)
  K.line(c, 9, 34, 6, 37, 1); K.line(c, 39, 34, 42, 37, 1)
  -- Crisp cracked porcelain-white mask facing 3/4 left
  K.fill_poly(c, { { 20, 10 }, { 27, 10 }, { 28, 14 }, { 26, 18 }, { 23, 19 }, { 20, 17 }, { 19, 14 } }, 31)
  K.line(c, 25, 10, 26, 18, 15)
  K.line(c, 25, 10, 24, 14, 1); K.line(c, 24, 14, 26, 17, 1)
  K.rect(c, 20, 13, 2, 2, 26, true); K.px(c, 20, 13, 31, true)
  K.rect(c, 24, 13, 2, 2, 26, true); K.px(c, 24, 13, 31, true)
  K.wisp(c, 11, 14, 27, 25); K.wisp(c, 37, 13, 27, 25)
  save_sp(c, "heart_demon_shadow", { outline_glow = false })
end

-- 8. SENTIENT PILL (V2 plump golden-jade celestial elixir spirit + tilted halo)
do
  local c = K.new(48, 48)
  -- Back half of tilted golden qi halo
  for a = 180, 359, 6 do
    local rad = math.rad(a)
    K.px(c, 24 + math.cos(rad) * 16.0, 24 + math.sin(rad) * 7.0, 28, false)
  end
  -- Swirling crimson-gold alchemy ribbons
  K.bezier_ribbon(c, { 12, 29 }, { 5, 19 }, { 13, 11 }, 1.6, 0.7, 29, 26, 24, 22)
  K.bezier_ribbon(c, { 36, 29 }, { 43, 19 }, { 35, 11 }, 1.6, 0.7, 29, 28, 24, 22)
  -- Radiant golden-jade elixir pill orb with crisp specular crescent
  K.dither_ellipse(c, 24, 24, 10.2, 10.2, 29, 28, 24)
  K.dither_ellipse(c, 24, 24, 7.6, 7.6, 22, 20, 17)
  K.line(c, 17, 25, 31, 25, 29); K.line(c, 18, 26, 30, 26, 24)
  K.ellipse(c, 20.5, 19.5, 2.5, 1.5, 31)
  -- Lively eyes & cheerful smile
  K.rect(c, 19, 22, 2, 3, 1); K.px(c, 19, 22, 31, true)
  K.rect(c, 26, 22, 2, 3, 1); K.px(c, 26, 22, 31, true)
  K.px(c, 22, 28, 31); K.px(c, 23, 29, 31); K.px(c, 24, 29, 31); K.px(c, 25, 28, 31)
  -- Front half of tilted golden qi halo
  for a = 0, 180, 6 do
    local rad = math.rad(a)
    K.px(c, 24 + math.cos(rad) * 16.0, 24 + math.sin(rad) * 7.0, 29, true)
  end
  K.star_mote(c, 11, 9, false, 31, 30)
  K.star_mote(c, 37, 12, false, 31, 29)
  save_sp(c, "sentient_pill", { outline_glow = false })
end

-- 9. SPIRIT OX CART (V2 crisp 3/4 Biaoju escort wagon + true 4-legged Spirit Ox)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 20.0, 1.8, 1)
  -- Banner pole & fluttering crimson Biaoju escort flag on cart
  K.line(c, 9, 5, 9, 24, 10)
  K.fill_poly(c, { { 10, 6 }, { 20, 8 }, { 18, 14 }, { 10, 13 } }, 26)
  K.line(c, 11, 9, 16, 10, 29)
  -- Wooden covered cart body with arched crimson canopy (left half)
  K.rect_bevel(c, 3, 21, 19, 13, 11, 10, 8)
  K.fill_poly(c, { { 2, 21 }, { 5, 14 }, { 20, 14 }, { 23, 21 } }, 25)
  K.fill_poly(c, { { 3, 20 }, { 6, 14 }, { 14, 14 }, { 12, 20 } }, 27)
  K.line(c, 2, 21, 23, 21, 29)
  K.rect_bevel(c, 6, 24, 13, 7, 29, 28, 24)
  K.px(c, 12, 27, 30, true)
  -- Multi-spoke cart wheel
  K.ellipse(c, 12, 36, 6.0, 6.0, 8); K.ellipse(c, 12, 36, 4.4, 4.4, 10); K.ellipse(c, 12, 36, 2.8, 2.8, 1)
  K.line(c, 12, 31, 12, 41, 28); K.line(c, 7, 36, 17, 36, 28)
  K.line(c, 8, 32, 16, 40, 24); K.line(c, 16, 32, 8, 40, 24); K.px(c, 12, 36, 29)
  -- Wooden yoke shafts connecting cart to ox
  K.line(c, 21, 28, 31, 26, 10); K.line(c, 21, 29, 31, 27, 8)
  -- True 4-legged anatomical 3/4 white Spirit Ox (right half facing right)
  K.line(c, 26, 31, 25, 36, 14); K.px(c, 24, 37, 28) -- wagging tail
  -- Far legs shaded
  K.rect(c, 29, 33, 3, 9, 13); K.rect(c, 37, 33, 3, 9, 13)
  -- Muscular arched white torso & shoulder hump
  K.fill_poly(c, { { 26, 24 }, { 34, 21 }, { 40, 23 }, { 41, 31 }, { 34, 33 }, { 26, 31 } }, 15)
  K.fill_poly(c, { { 27, 24 }, { 34, 21 }, { 38, 24 }, { 34, 28 }, { 27, 28 } }, 31)
  -- Near striding legs
  K.rect(c, 27, 32, 3, 10, 15); K.line(c, 27, 41, 30, 41, 8)
  K.rect(c, 35, 32, 3, 10, 31); K.line(c, 35, 41, 38, 41, 8)
  -- Crimson silk harness sash
  K.line(c, 33, 22, 35, 33, 25); K.line(c, 34, 22, 36, 33, 28)
  -- Sculpted ox head, muzzle, eye & sweeping luminous emerald-jade horns
  K.fill_poly(c, { { 38, 22 }, { 44, 23 }, { 46, 28 }, { 41, 30 }, { 38, 27 } }, 31)
  K.rect(c, 43, 26, 3, 3, 28); K.px(c, 42, 24, 1)
  K.bezier_ribbon(c, { 40, 22 }, { 37, 16 }, { 42, 13 }, 1.4, 0.6, 22, 20, 18, 16)
  K.bezier_ribbon(c, { 43, 22 }, { 46, 17 }, { 47, 13 }, 1.3, 0.6, 22, 20, 18, 16)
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
