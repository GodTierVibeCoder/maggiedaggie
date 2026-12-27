-- Generates ALL 9 giant handcrafted boss sprites (ZERO AI generation, enhanced detail pass):
--   96x96 Apex Bosses:  nine_plume_astral_roc, star_iron_void_behemoth, abyssal_nether_qilin,
--                       primordial_jade_horn_dragon, yao_king_herald
--   72x72 Major Bosses: corpse_king, elder_spirit_boar, astral_fiend, fallen_star_monarch

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

local function save_boss(ctx, name, opts)
  K.save_sprite(ctx, name, opts)
end

-- ============================================================================
-- 1. NINE-PLUME ASTRAL ROC (96x96)
-- Layered wing coverts, separated pinion barbs, jeweled gorget, double-ringed star-eyes
-- ============================================================================
do
  local c = K.new(96, 96)
  -- Nine splayed cosmic tail plumes with gold shafts and double-ringed star-eyes
  local tail_angles = { -68, -50, -33, -16, 0, 17, 34, 51, 69 }
  for i, deg in ipairs(tail_angles) do
    local rad = math.rad(deg + 90)
    local len = (i % 2 == 1) and 38 or 32
    local ex = 48 + math.cos(rad) * len
    local ey = 54 + math.sin(rad) * (len - 2)
    local mx = 48 + math.cos(rad) * (len * 0.52)
    local my = 56 + math.sin(rad) * (len * 0.48)
    K.bezier_ribbon(c, { 48, 56 }, { mx, my }, { ex, ey }, 2.8, 1.3, 6, 4, 2, 24)
    -- Central golden feather shaft & barb notches
    K.line(c, 48, 58, ex, ey, (i % 2 == 1) and 28 or 14)
    -- Outer indigo/violet eye ring + gold rim + glowing cyan iris
    K.ellipse(c, ex, ey, 4.8, 4.6, 1)
    K.ellipse(c, ex, ey, 4.0, 3.8, (deg < 0) and 5 or 3)
    K.px(c, ex - 2, ey - 2, 29)
    K.px(c, ex + 2, ey + 2, 24)
    K.ellipse(c, ex, ey, 2.3, 2.3, 30, true)
    K.px(c, ex - 0.5, ey - 0.5, 31, true)
  end

  -- Sweeping outspread cosmic wings with layered coverts + separated pinion tips
  for _, side in ipairs({ -1, 1 }) do
    local lit = (side == -1)
    -- Wing base silhouette
    K.fill_poly(c, {
      { 48 + side * 6, 42 },
      { 48 + side * 22, 19 },
      { 48 + side * 43, 12 },
      { 48 + side * 45, 22 },
      { 48 + side * 42, 34 },
      { 48 + side * 32, 48 },
      { 48 + side * 14, 52 },
    }, lit and 4 or 2)
    -- Secondary mid-wing indigo-violet covert layer (scalloped rows)
    for row = 0, 2 do
      local count = 4 + row
      for k = 0, count - 1 do
        local cx = 48 + side * (14 + k * 5.2 + row * 2)
        local cy = 36 - row * 5.5 + k * 1.6
        if cx > 6 and cx < 90 and cy > 14 and cy < 52 then
          K.scale_arc(c, cx, cy, 3.0, lit and 14 or 6, lit and 5 or 3, 2)
        end
      end
    end
    -- Separated primary pinion feathers with glowing cyan barbs
    for f = 0, 6 do
      local tx = 48 + side * (45 - f * 2.5)
      local ty = 13 + f * 6.0
      local sx = 48 + side * (12 + f * 1.8)
      local sy = 42 - f * 1.2
      K.bezier_ribbon(c, { sx, sy }, { 48 + side * (28 + f * 1.2), (sy + ty) * 0.5 - 2 }, { tx, ty }, 2.9, 1.0, lit and 15 or 6, lit and 5 or 3, 1, 20)
      K.line(c, tx - side * 5, ty, tx, ty, 30, true)
      K.px(c, tx, ty, 31, true)
    end
    -- Upper golden wing-edge armor trim (outer upper leading edge, clear of head/beak)
    K.bezier_ribbon(c, { 48 + side * 16, 26 }, { 48 + side * 28, 16 }, { 48 + side * 42, 12 }, 1.2, 0.8, 31, 29, 24, 16)
    K.dither_ellipse(c, 48 + side * 20, 27, 4.4, 3.6, 31, 29, 24)
    K.ellipse(c, 48 + side * 20, 27, 1.8, 1.8, 30, true)
    K.px(c, 48 + side * 20 - 0.5, 27 - 0.5, 31, true)
  end

  -- Muscular indigo-violet bird torso with feathered breast V-striations
  K.dither_ellipse(c, 48, 46, 11.8, 13.8, 6, 4, 2)
  for row = 0, 3 do
    local y = 41 + row * 4
    K.bezier_ribbon(c, { 41 + row * 0.8, y }, { 48, y + 4 }, { 55 - row * 0.8, y }, 1.6, 1.6, 14, 5, 3, 14)
  end
  -- Jeweled golden chest gorget
  K.bezier_ribbon(c, { 40, 38 }, { 48, 43 }, { 56, 38 }, 2.2, 2.2, 31, 29, 24, 16)
  K.ellipse(c, 48, 40, 2.4, 2.4, 30, true)
  K.px(c, 47, 39, 31, true)

  -- Curled golden talons gripping swirling astral wind
  for _, tx in ipairs({ 42, 54 }) do
    K.rect_bevel(c, tx - 2, 56, 4, 5, 29, 28, 24)
    K.line(c, tx - 1, 60, tx - 5, 65, 28); K.px(c, tx - 5, 66, 31)
    K.line(c, tx, 61, tx, 67, 29); K.px(c, tx, 68, 31)
    K.line(c, tx + 1, 60, tx + 5, 65, 24); K.px(c, tx + 5, 66, 29)
  end
  K.bezier_ribbon(c, { 26, 66 }, { 48, 72 }, { 70, 66 }, 1.2, 0.7, 31, 30, 14, 22)

  -- Sculpted crested head, horned golden crown, hooked beak & fierce cyan eyes
  K.dither_ellipse(c, 48, 30, 8.6, 7.8, 6, 4, 2)
  K.fill_poly(c, { { 40, 26 }, { 37, 15 }, { 43, 21 }, { 48, 11 }, { 53, 21 }, { 59, 14 }, { 56, 26 } }, 29)
  K.fill_poly(c, { { 48, 11 }, { 53, 21 }, { 59, 14 }, { 56, 26 } }, 28)
  K.line(c, 48, 12, 48, 23, 31)
  K.px(c, 48, 11, 31, true)
  -- Hooked raptor beak with ridge highlight
  K.fill_poly(c, { { 46, 31 }, { 59, 35 }, { 57, 39 }, { 50, 41 }, { 44, 36 } }, 29)
  K.line(c, 47, 32, 58, 35, 31)
  K.line(c, 46, 37, 56, 38, 24)
  K.rect(c, 42, 29, 3, 2, 1); K.rect(c, 43, 29, 2, 2, 30, true); K.px(c, 43, 29, 31, true)
  K.rect(c, 50, 29, 3, 2, 1); K.rect(c, 50, 29, 2, 2, 30, true); K.px(c, 51, 29, 31, true)
  K.star_mote(c, 16, 10, true, 31, 30)
  K.star_mote(c, 80, 12, false, 31, 30)
  K.star_mote(c, 13, 46, false, 31, 30)
  K.star_mote(c, 83, 48, false, 31, 30)
  save_boss(c, "nine_plume_astral_roc", { outline_glow = false })
end

-- ============================================================================
-- 2. STAR-IRON VOID BEHEMOTH (96x96)
-- Dynamic heroic wide stance, hexagonal riveted armor, spatial-rift core, floating shards
-- ============================================================================
do
  local c = K.new(96, 96)
  -- Broken rune-inscribed floating obsidian-gold halo
  for a = 192, 348, 3 do
    if a < 252 or a > 288 then
      local rad = math.rad(a)
      local hx = 48 + math.cos(rad) * 32
      local hy = 34 + math.sin(rad) * 28
      K.ellipse(c, hx, hy, 2.8, 2.8, 3)
      K.px(c, hx, hy - 1, 29)
      if a % 18 == 0 then K.px(c, hx, hy, 30, true) end
    end
  end
  -- Floating star-iron armor shards near pauldrons
  K.fill_poly(c, { { 8, 20 }, { 14, 15 }, { 16, 24 }, { 11, 26 } }, 4)
  K.line(c, 8, 20, 14, 15, 30, true)
  K.fill_poly(c, { { 82, 16 }, { 88, 22 }, { 83, 27 }, { 79, 21 } }, 3)
  K.line(c, 82, 16, 88, 22, 30, true)

  -- Dynamic wide-stance armored legs (angled outward, sculptural knees & sabatons)
  K.fill_poly(c, { { 29, 56 }, { 43, 56 }, { 38, 72 }, { 23, 72 } }, 4)
  K.fill_poly(c, { { 23, 72 }, { 38, 72 }, { 35, 86 }, { 18, 86 } }, 3)
  K.rivet_plate(c, 22, 68, 16, 7, 14, 5, 2, 29) -- left knee guard
  K.fill_poly(c, { { 15, 83 }, { 36, 83 }, { 39, 90 }, { 14, 90 } }, 4)
  K.line(c, 15, 83, 36, 83, 29); K.line(c, 16, 88, 37, 88, 28)

  K.fill_poly(c, { { 53, 56 }, { 67, 56 }, { 73, 72 }, { 58, 72 } }, 3)
  K.fill_poly(c, { { 58, 72 }, { 73, 72 }, { 78, 86 }, { 61, 86 } }, 2)
  K.rivet_plate(c, 58, 68, 16, 7, 6, 4, 2, 28) -- right knee guard
  K.fill_poly(c, { { 60, 83 }, { 81, 83 }, { 82, 90 }, { 57, 90 } }, 3)
  K.line(c, 60, 83, 81, 83, 28); K.line(c, 58, 88, 81, 88, 24)

  -- Overlapping waist fauld tassets & rune-trimmed center tabard
  for _, tx in ipairs({ 26, 37, 49, 60 }) do
    K.rivet_plate(c, tx, 51, 10, 12, (tx < 48) and 6 or 4, (tx < 48) and 4 or 3, 2, 28)
  end
  K.fill_poly(c, { { 43, 50 }, { 53, 50 }, { 51, 70 }, { 48, 73 }, { 45, 70 } }, 25)
  K.line(c, 43, 50, 53, 50, 29); K.line(c, 45, 69, 48, 72, 29); K.line(c, 51, 69, 48, 72, 28)
  K.line(c, 48, 55, 48, 66, 30, true)

  -- Sculpted hexagonal star-iron chest cuirass (broad shoulders tapering to armored waist)
  K.fill_poly(c, { { 22, 26 }, { 34, 21 }, { 62, 21 }, { 74, 26 }, { 66, 52 }, { 30, 52 } }, 4)
  K.fill_poly(c, { { 22, 26 }, { 34, 21 }, { 48, 21 }, { 48, 52 }, { 30, 52 } }, 5)
  K.line(c, 34, 21, 62, 21, 14)
  K.line(c, 22, 26, 30, 52, 14)
  -- Layered pectoral armor ridges & gold rivets
  K.line(c, 27, 30, 44, 32, 6); K.line(c, 69, 30, 52, 32, 2)
  K.px(c, 29, 27, 29); K.px(c, 67, 27, 28); K.px(c, 34, 48, 29); K.px(c, 62, 48, 28)

  -- Jagged radiant cyan spatial-rift core with glowing cracks!
  K.fill_poly(c, { { 48, 29 }, { 55, 36 }, { 53, 45 }, { 48, 49 }, { 43, 45 }, { 41, 36 } }, 0)
  K.ellipse(c, 48, 39, 4.4, 5.2, 30, true)
  K.ellipse(c, 47.5, 38.5, 2.2, 2.8, 31, true)
  K.line(c, 42, 36, 31, 30, 30, true); K.line(c, 31, 30, 27, 35, 30, true)
  K.line(c, 54, 36, 65, 31, 30, true); K.line(c, 65, 31, 68, 38, 30, true)
  K.line(c, 48, 48, 48, 53, 30, true)

  -- Multi-tiered horned pauldrons with bronze trim & carved spikes
  for _, side in ipairs({ -1, 1 }) do
    local px = 48 + side * 27
    K.dither_ellipse(c, px, 29, 12.2, 9.6, (side == -1) and 14 or 6, (side == -1) and 5 or 3, 2)
    K.bezier_ribbon(c, { px - 10, 34 }, { px, 38 }, { px + 10, 34 }, 1.6, 1.4, 31, 29, 24, 16)
    for _, sp in ipairs({ { -7, -8, -12, -18 }, { 0, -9, 1, -21 }, { 7, -7, 13, -15 } }) do
      K.fill_poly(c, {
        { px + side * (sp[1] - 2.2), 29 + sp[2] },
        { px + side * (sp[1] + 2.2), 29 + sp[2] },
        { px + side * sp[3], 29 + sp[4] },
      }, 28)
      K.line(c, px + side * sp[1], 29 + sp[2], px + side * sp[3], 29 + sp[4], 31)
    end
  end

  -- Sculpted armored arms & massive spiked gauntlets (left arm raised w/ void arc, right braced)
  K.bezier_ribbon(c, { 21, 35 }, { 14, 46 }, { 15, 58 }, 7.0, 8.2, 14, 5, 2, 18)
  K.rivet_plate(c, 7, 52, 17, 14, 14, 5, 2, 29)
  K.line(c, 9, 59, 22, 62, 30, true)
  K.bezier_ribbon(c, { 8, 66 }, { 15, 72 }, { 24, 65 }, 1.4, 0.8, 31, 30, 14, 14) -- crackling void arc

  K.bezier_ribbon(c, { 75, 35 }, { 83, 42 }, { 80, 52 }, 6.8, 8.0, 6, 4, 2, 18)
  K.rivet_plate(c, 72, 46, 16, 13, 6, 4, 2, 28)
  K.line(c, 74, 51, 86, 54, 30, true)

  -- Horned iron war-mask helm with fierce glowing visor & third-eye rune
  K.dither_ellipse(c, 48, 20, 8.8, 9.2, 14, 5, 2)
  K.bezier_ribbon(c, { 41, 16 }, { 32, 11 }, { 35, 4 }, 2.6, 0.8, 31, 29, 8, 16)
  K.bezier_ribbon(c, { 55, 16 }, { 64, 11 }, { 61, 4 }, 2.6, 0.8, 29, 28, 8, 16)
  K.fill_poly(c, { { 41, 18 }, { 55, 18 }, { 53, 25 }, { 48, 27 }, { 43, 25 } }, 1)
  K.line(c, 42, 21, 54, 21, 30, true)
  K.px(c, 48, 21, 31, true)
  K.px(c, 48, 15, 30, true)
  save_boss(c, "star_iron_void_behemoth")
end

-- ============================================================================
-- 3. ABYSSAL NETHER QILIN (96x96)
-- Overlapping flank scales, beveled chest plates, roaring flame breath, multi-tined antlers
-- ============================================================================
do
  local c = K.new(96, 96)
  -- Arched scaled tail wreathed in crimson-amber & cyan nether flames
  K.bezier_ribbon(c, { 66, 50 }, { 84, 43 }, { 78, 22 }, 4.2, 2.2, 19, 17, 2, 24)
  K.flame_tuft(c, 79, 19, 14, 20, 25, 27, 29, false)
  K.flame_tuft(c, 77, 19, 6, 11, 30, 31, nil, true)

  -- Articulated stag-dragon legs with fetlock tufts & burning cloven hooves
  K.fill_poly(c, { { 55, 57 }, { 66, 57 }, { 69, 72 }, { 60, 72 } }, 3)
  K.fill_poly(c, { { 60, 72 }, { 69, 72 }, { 71, 82 }, { 63, 82 } }, 2)
  K.fill_poly(c, { { 66, 55 }, { 75, 55 }, { 78, 70 }, { 70, 70 } }, 2)
  K.fill_poly(c, { { 70, 70 }, { 78, 70 }, { 79, 78 }, { 72, 78 } }, 1)
  K.fill_poly(c, { { 35, 57 }, { 46, 57 }, { 41, 72 }, { 32, 72 } }, 4)
  K.fill_poly(c, { { 32, 72 }, { 41, 72 }, { 40, 84 }, { 32, 84 } }, 3)
  -- Raised roaring front hoof!
  K.fill_poly(c, { { 28, 50 }, { 37, 56 }, { 26, 65 }, { 19, 59 } }, 5)
  K.fill_poly(c, { { 20, 59 }, { 26, 65 }, { 18, 70 }, { 12, 64 } }, 4)
  for _, hf in ipairs({ { 15, 67 }, { 36, 84 }, { 67, 82 }, { 76, 78 } }) do
    K.ellipse(c, hf[1], hf[2], 4.4, 3.0, 8)
    K.line(c, hf[1] - 3, hf[2] + 1, hf[1] + 3, hf[2] + 1, 1)
    K.flame_tuft(c, hf[1] - 1, hf[2] - 4, 7, 9, 25, 27, 29, false)
    K.px(c, hf[1] - 1, hf[2] - 6, 30, true)
  end

  -- Muscular obsidian-jade torso with overlapping flank scales
  K.dither_ellipse(c, 50, 52, 20.5, 12.8, 5, 3, 1)
  for row = 0, 2 do
    for col = 0, 4 do
      local sx = 39 + col * 5.2 + (row % 2) * 2.4
      local sy = 45 + row * 4.5
      K.scale_arc(c, sx, sy, 2.8, 19, 17, 16)
    end
  end
  -- Segmented emerald-ivory armored chest plate
  K.dither_ellipse(c, 34, 46, 11.8, 13.8, 20, 18, 16)
  for sy = 37, 57, 4 do
    K.bezier_ribbon(c, { 24, sy }, { 33, sy + 2 }, { 42, sy }, 1.2, 1.0, 22, 19, 16, 12)
  end

  -- Multi-layered blazing crimson-gold-cyan nether flame mane
  K.flame_tuft(c, 26, 20, 20, 18, 24, 26, 29, false)
  K.flame_tuft(c, 38, 22, 18, 18, 25, 27, 29, false)
  K.flame_tuft(c, 42, 38, 16, 18, 25, 27, 29, false)
  K.flame_tuft(c, 31, 18, 6, 10, 30, 31, nil, true)

  -- Golden jagged dorsal spines
  for i = 0, 5 do
    local sx = 43 + i * 5.2
    K.fill_poly(c, { { sx, 42 }, { sx + 2.5, 33 }, { sx + 5.5, 42 } }, 28)
    K.line(c, sx + 1, 41, sx + 2.5, 34, 31)
  end

  -- Roaring Qilin dragon-stag head, fanged jaws, nether breath & multi-tined golden antlers
  K.dither_ellipse(c, 32, 28, 10.8, 8.4, 20, 18, 16)
  K.fill_poly(c, { { 24, 27 }, { 13, 29 }, { 15, 35 }, { 26, 33 } }, 18)
  K.line(c, 14, 30, 24, 28, 22)
  K.fill_poly(c, { { 15, 33 }, { 26, 33 }, { 23, 40 }, { 14, 38 } }, 24)
  K.px(c, 17, 34, 31); K.px(c, 20, 34, 31); K.px(c, 18, 37, 31); K.px(c, 21, 37, 31)
  -- Nether flame breath curl
  K.flame_tuft(c, 10, 36, 9, 8, 30, 31, nil, true)
  -- Multi-tined branching golden antlers
  K.bezier_ribbon(c, { 34, 22 }, { 27, 10 }, { 17, 6 }, 2.7, 0.8, 31, 29, 28, 18)
  K.line(c, 28, 12, 33, 6, 31); K.line(c, 23, 9, 22, 4, 29)
  K.bezier_ribbon(c, { 38, 22 }, { 45, 9 }, { 54, 5 }, 2.7, 0.8, 29, 28, 24, 18)
  K.line(c, 45, 13, 40, 7, 29); K.line(c, 49, 10, 50, 4, 28)
  -- Fierce glowing crimson-amber eye
  K.rect(c, 25, 24, 5, 3, 1); K.rect(c, 26, 25, 3, 2, 26, true); K.px(c, 27, 25, 31, true)
  save_boss(c, "abyssal_nether_qilin")
end

-- ============================================================================
-- 4. PRIMORDIAL JADE-HORN DRAGON (96x96)
-- Scalloped jade scales along every S-coil, interlocking belly scutes, multi-ring Dao Pearl
-- ============================================================================
do
  local c = K.new(96, 96)
  -- Back coils
  K.bezier_ribbon(c, { 72, 68 }, { 89, 55 }, { 76, 39 }, 7.2, 6.4, 21, 18, 16, 32)
  K.bezier_ribbon(c, { 76, 39 }, { 58, 17 }, { 38, 27 }, 7.4, 7.8, 21, 18, 16, 36)
  K.bezier_ribbon(c, { 28, 72 }, { 7, 60 }, { 17, 41 }, 6.8, 5.8, 20, 18, 16, 32)
  -- Forward main torso coil
  K.bezier_ribbon(c, { 38, 27 }, { 49, 48 }, { 42, 72 }, 8.0, 7.4, 22, 18, 16, 36)
  K.bezier_ribbon(c, { 42, 72 }, { 56, 86 }, { 74, 70 }, 7.2, 5.4, 21, 18, 16, 32)

  -- Scalloped jade dragon scales stamped along curves
  local scale_pts = {
    { 76, 46 }, { 78, 52 }, { 75, 58 }, { 64, 26 }, { 58, 25 }, { 52, 26 },
    { 17, 50 }, { 16, 56 }, { 20, 62 }, { 47, 42 }, { 48, 50 }, { 47, 58 }, { 49, 76 }, { 57, 80 }, { 65, 76 },
  }
  for _, pt in ipairs(scale_pts) do
    K.scale_arc(c, pt[1], pt[2], 3.0, 22, 19, 16)
  end

  -- Interlocking cream-gold belly scutes along main front curve
  K.bezier_ribbon(c, { 39, 32 }, { 45, 50 }, { 42, 72 }, 3.5, 3.1, 31, 29, 28, 28)
  for by = 36, 70, 4 do
    K.line(c, 38, by, 45, by, 24)
    K.line(c, 39, by + 1, 44, by + 1, 31)
  end

  -- Sharp golden dorsal crest fins along upper & side coils
  for _, pt in ipairs({ { 52, 19 }, { 58, 21 }, { 64, 26 }, { 71, 32 }, { 79, 41 }, { 83, 49 }, { 81, 58 }, { 12, 46 }, { 9, 55 } }) do
    K.fill_poly(c, { { pt[1] - 2.2, pt[2] + 3 }, { pt[1] + 2, pt[2] - 6 }, { pt[1] + 5.2, pt[2] + 3 } }, 29)
    K.line(c, pt[1], pt[2] + 2, pt[1] + 2, pt[2] - 5, 31)
  end

  -- Flowing emerald-gold mane tufts on elbows & tail tip
  K.flame_tuft(c, 74, 70, 12, 14, 18, 21, 29, false)
  K.bezier_ribbon(c, { 46, 61 }, { 59, 66 }, { 56, 80 }, 4.0, 2.8, 21, 18, 16, 16)
  K.line(c, 53, 81, 49, 86, 31); K.line(c, 56, 82, 56, 88, 31); K.line(c, 59, 80, 63, 85, 29)
  K.bezier_ribbon(c, { 36, 56 }, { 25, 60 }, { 24, 68 }, 3.5, 2.6, 21, 18, 16, 16)

  -- Multi-ringed radiant Dao Pearl with orbiting cyan qi ribbons!
  K.bezier_ribbon(c, { 12, 72 }, { 22, 58 }, { 32, 70 }, 1.2, 0.8, 31, 30, 14, 18)
  K.ellipse(c, 22, 70, 7.0, 7.0, 30, true)
  K.ellipse(c, 21.5, 69.5, 4.4, 4.4, 31, true)
  K.line(c, 22, 61, 17, 65, 31); K.line(c, 27, 63, 29, 70, 29); K.line(c, 16, 73, 20, 78, 28)

  -- Majestic horned dragon head with expressive brow ridges & cheek mane
  K.dither_ellipse(c, 34, 28, 11.4, 9.0, 22, 18, 16)
  K.flame_tuft(c, 42, 31, 10, 12, 19, 22, 31, false)
  K.fill_poly(c, { { 26, 26 }, { 13, 29 }, { 15, 36 }, { 28, 35 } }, 20)
  K.line(c, 14, 30, 26, 27, 23)
  K.line(c, 16, 34, 27, 34, 16); K.px(c, 18, 35, 31); K.px(c, 22, 35, 31)
  K.bezier_ribbon(c, { 35, 20 }, { 31, 8 }, { 22, 5 }, 2.7, 0.8, 31, 29, 28, 16)
  K.bezier_ribbon(c, { 40, 21 }, { 46, 9 }, { 54, 6 }, 2.7, 0.8, 29, 28, 24, 16)
  K.line(c, 32, 12, 38, 7, 31); K.line(c, 45, 13, 40, 8, 29)
  K.bezier_ribbon(c, { 17, 31 }, { 6, 27 }, { 11, 43 }, 1.3, 0.5, 31, 29, 28, 18)
  K.bezier_ribbon(c, { 26, 33 }, { 35, 43 }, { 28, 47 }, 1.3, 0.5, 29, 28, 24, 16)
  -- Golden brow ridge & blazing eye
  K.line(c, 26, 24, 34, 23, 29)
  K.rect(c, 27, 25, 4, 3, 1); K.rect(c, 28, 25, 3, 2, 29, true); K.px(c, 29, 25, 31, true)
  K.star_mote(c, 13, 62, false, 31, 30)
  K.star_mote(c, 31, 80, false, 31, 30)
  save_boss(c, "primordial_jade_horn_dragon", { outline_glow = false })
end

-- ============================================================================
-- 5. YAO KING HERALD (96x96) - NEW 5th Apex Boss!
-- Colossal crowned ancient Yao-King War Boar Sovereign
-- ============================================================================
do
  local c = K.new(96, 96)
  -- Sweeping obsidian-and-amber jagged dorsal spines anchored cleanly into back ridge
  for i = 0, 6 do
    local sx = 22 + i * 5.8
    local sy = 36 - math.sin(i * 0.5) * 4
    K.fill_poly(c, { { sx - 3, sy + 7 }, { sx - 6, sy - 10 - (i % 2) * 3 }, { sx + 2, sy + 4 } }, 3)
    K.line(c, sx - 5, sy - 9 - (i % 2) * 3, sx - 1, sy + 4, (i % 2 == 0) and 29 or 28)
    K.px(c, sx - 6, sy - 10 - (i % 2) * 3, 31)
  end

  -- Heavy bronze-shod pillar legs in charging stance
  K.fill_poly(c, { { 22, 62 }, { 34, 62 }, { 32, 86 }, { 19, 86 } }, 9)
  K.fill_poly(c, { { 33, 60 }, { 45, 60 }, { 43, 88 }, { 31, 88 } }, 8)
  K.fill_poly(c, { { 56, 62 }, { 68, 62 }, { 71, 86 }, { 58, 86 } }, 9)
  K.fill_poly(c, { { 66, 58 }, { 78, 58 }, { 82, 84 }, { 70, 84 } }, 8)
  for _, lg in ipairs({ { 19, 82, 14 }, { 31, 84, 13 }, { 58, 82, 14 }, { 70, 80, 13 } }) do
    K.rivet_plate(c, lg[1], lg[2], lg[3], 6, 31, 29, 24, 28) -- bronze war-greaves
    K.line(c, lg[1], lg[2] + 6, lg[1] + lg[3] - 1, lg[2] + 6, 1)
  end

  -- Massive hunched dark-iron furred war boar body with coarse fur shading
  K.dither_ellipse(c, 46, 52, 28, 20, 11, 9, 8)
  -- Flank battle scars (crimson & amber-gold)
  K.line(c, 22, 48, 36, 56, 25); K.line(c, 23, 47, 37, 55, 29)
  K.line(c, 24, 54, 34, 60, 24); K.line(c, 25, 53, 35, 59, 26)
  -- Tail with dark tuft
  K.bezier_ribbon(c, { 18, 48 }, { 10, 44 }, { 12, 58 }, 1.8, 1.0, 10, 8, 1, 12)

  -- Ornate gold-trimmed crimson imperial war saddlecloth bearing golden king-sigil!
  K.rivet_plate(c, 36, 34, 20, 34, 27, 25, 24, 29)
  K.line(c, 36, 37, 55, 37, 29); K.line(c, 36, 64, 55, 64, 29)
  K.rivet_plate(c, 41, 46, 10, 10, 31, 29, 28, 24)
  K.ellipse(c, 46, 51, 2.2, 2.2, 26, true); K.px(c, 46, 51, 31, true)
  -- Gold tassels hanging along bottom hem
  for tx = 38, 54, 4 do
    K.line(c, tx, 68, tx, 72, 29)
    K.px(c, tx, 73, 26)
  end

  -- Muscular bull neck & snarling armored head
  K.dither_ellipse(c, 68, 42, 14.5, 13.5, 11, 10, 8)
  -- Heavy bronze jawplate & ferocious snout
  K.fill_poly(c, { { 72, 42 }, { 88, 44 }, { 86, 53 }, { 70, 52 } }, 9)
  K.line(c, 74, 46, 86, 48, 24)
  -- Upturned colossal ivory tusk bound with metallic ring!
  K.bezier_ribbon(c, { 76, 50 }, { 87, 45 }, { 86, 26 }, 4.2, 1.6, 31, 31, 14, 22)
  K.line(c, 77, 45, 84, 44, 28); K.line(c, 77, 46, 84, 45, 24) -- metal tusk-ring
  K.px(c, 86, 25, 31, true)
  -- Glowing crimson war eye under scarred brow
  K.line(c, 68, 36, 77, 38, 1)
  K.fill_poly(c, { { 69, 39 }, { 77, 40 }, { 74, 44 }, { 68, 42 } }, 26, true)
  K.px(c, 72, 41, 31, true)
  K.line(c, 71, 37, 73, 46, 25) -- vertical eye scar

  -- Towering triple-spired ruby-inlaid golden war crown!
  K.rivet_plate(c, 60, 26, 20, 8, 31, 29, 24, 28)
  K.rect_bevel(c, 62, 13, 3, 13, 31, 29, 28)
  K.rect_bevel(c, 68.5, 8, 3, 18, 31, 29, 28)
  K.rect_bevel(c, 75, 13, 3, 13, 31, 29, 28)
  K.px(c, 70, 7, 31, true); K.px(c, 63, 12, 31, true); K.px(c, 76, 12, 31, true)
  K.rect_bevel(c, 67, 27, 6, 6, 27, 25, 24, true)
  K.px(c, 69, 29, 31, true)

  -- Orbiting crimson-gold herald star motes
  K.star_mote(c, 16, 26, false, 31, 26)
  K.star_mote(c, 50, 12, false, 31, 29)
  K.star_mote(c, 89, 17, false, 31, 29)
  K.star_mote(c, 18, 66, false, 31, 26)
  K.star_mote(c, 87, 63, false, 31, 26)
  save_boss(c, "yao_king_herald", { outline_glow = false })
end

-- ============================================================================
-- 6. CORPSE KING (72x72)
-- Layered imperial burial robes, gold cloud-scroll hem, buzi rank badge, beaded mian crown
-- ============================================================================
do
  local c = K.new(72, 72)
  for y = 38, 66 do
    local sp = math.floor((y - 38) * 0.48)
    for x = 22 - sp, 49 + sp do
      if not (y >= 62 and ((x * 3 + y) % 7 == 0)) then
        local col = (x <= 25) and 5 or (x >= 44 and 2 or 3)
        if y > 50 and (x == 24 or x == 47) then col = 1 end -- vertical robe pleats
        K.px(c, x, y, col)
      end
    end
  end
  -- Center crimson-and-gold inner burial stole
  for y = 40, 62 do
    K.px(c, 31, y, 24); K.px(c, 32, y, 25); K.px(c, 39, y, 25); K.px(c, 40, y, 24)
    K.px(c, 33, y, 29); K.px(c, 38, y, 28)
    for x = 34, 37 do K.px(c, x, y, 1) end
  end
  -- Gold cloud-scroll hem trim
  for x = 13, 58, 5 do
    if x < 29 or x > 42 then
      K.px(c, x, 60, 28); K.px(c, x + 1, 58, 29); K.px(c, x + 2, 59, 31); K.px(c, x + 3, 60, 28)
    end
  end
  -- Torso & detailed dragon-rank buzi chest badge
  for y = 27, 42 do
    for x = 21, 50 do K.px(c, x, y, (x < 28) and 5 or (x > 44 and 2 or 3)) end
  end
  K.rivet_plate(c, 28, 33, 16, 12, 27, 25, 24, 29)
  K.ellipse(c, 35.5, 39.0, 4.0, 3.0, 28)
  K.px(c, 34, 38, 31); K.px(c, 37, 38, 31); K.px(c, 35.5, 40, 26)
  K.fill_poly(c, { { 20, 26 }, { 51, 26 }, { 48, 33 }, { 23, 33 } }, 25)
  K.line(c, 23, 32, 48, 32, 29)
  -- Billowing tattered layered sleeves + curled obsidian claws
  K.fill_poly(c, { { 23, 29 }, { 9, 32 }, { 9, 46 }, { 23, 42 } }, 3)
  K.fill_poly(c, { { 48, 29 }, { 62, 32 }, { 62, 46 }, { 48, 42 } }, 2)
  K.line(c, 10, 32, 10, 44, 29); K.line(c, 61, 32, 61, 44, 28)
  K.line(c, 14, 35, 21, 37, 5); K.line(c, 50, 37, 57, 35, 4) -- cloth folds
  K.dither_ellipse(c, 10, 36, 4.6, 3.6, 22, 19, 17)
  K.line(c, 6, 34, 2, 36, 1); K.line(c, 5, 36, 2, 39, 1); K.line(c, 7, 39, 4, 42, 1)
  K.dither_ellipse(c, 61, 36, 4.6, 3.6, 20, 18, 16)
  K.line(c, 65, 34, 69, 36, 1); K.line(c, 66, 36, 69, 39, 1); K.line(c, 64, 39, 67, 42, 1)

  -- Sunken jade-gray face, blazing crimson eyes & fangs
  K.dither_ellipse(c, 35.5, 22.0, 8.4, 7.8, 22, 19, 17)
  K.line(c, 29, 24, 31, 26, 16); K.line(c, 42, 24, 40, 26, 16) -- sunken cheek lines
  K.rect(c, 28, 19, 6, 4, 1); K.rect(c, 29, 20, 4, 2, 26, true); K.px(c, 31, 20, 31, true)
  K.rect(c, 38, 19, 6, 4, 1); K.rect(c, 39, 20, 4, 2, 26, true); K.px(c, 40, 20, 31, true)
  K.rect(c, 31, 25, 10, 3, 1); K.line(c, 32, 25, 39, 25, 31)
  K.px(c, 32, 26, 31); K.px(c, 39, 26, 31)

  -- Crooked gold-and-jade beaded imperial mian crown + red-ink yellow talisman
  K.rivet_plate(c, 25, 11, 22, 6, 5, 3, 1, 28)
  K.line(c, 19, 9, 52, 11, 28); K.line(c, 19, 8, 52, 10, 31); K.line(c, 19, 10, 52, 12, 24)
  for _, bx in ipairs({ 21, 25, 46, 50 }) do
    for by = 11, 18, 2 do K.px(c, bx, by, (by % 4 == 1) and 31 or 22) end
  end
  K.ellipse(c, 36, 7, 3.0, 2.4, 25); K.px(c, 35, 6, 31, true)
  K.rect(c, 34, 11, 5, 11, 29); K.line(c, 34, 11, 34, 21, 31)
  K.line(c, 35, 13, 37, 13, 25); K.px(c, 36, 15, 26); K.px(c, 35, 17, 25); K.line(c, 35, 19, 37, 19, 25)
  K.wisp(c, 14, 20, 31, 30); K.wisp(c, 57, 19, 31, 30)
  K.wisp(c, 10, 50, 31, 30); K.wisp(c, 61, 49, 31, 30)
  save_boss(c, "corpse_king", { outline_glow = false })
end

-- ============================================================================
-- 7. ELDER SPIRIT BOAR (72x72)
-- Jagged coarse fur tufts, cracked mossy stone armor, crystal clusters, notched tusks
-- ============================================================================
do
  local c = K.new(72, 72)
  -- Stocky charging cloven legs
  K.fill_poly(c, { { 48, 48 }, { 57, 48 }, { 56, 62 }, { 47, 62 } }, 8)
  K.fill_poly(c, { { 37, 50 }, { 46, 50 }, { 45, 64 }, { 36, 64 } }, 9)
  K.fill_poly(c, { { 22, 48 }, { 31, 48 }, { 30, 63 }, { 21, 63 } }, 9)
  K.fill_poly(c, { { 12, 52 }, { 21, 52 }, { 20, 65 }, { 11, 65 } }, 10)
  for _, hx in ipairs({ 11, 21, 36, 47 }) do
    K.line(c, hx, 62, hx + 8, 62, 1)
    K.px(c, hx + 4, 63, 14) -- split cloven hoof highlight
  end

  -- Massive arched shaggy iron-brown boar body with jagged fur tufts
  K.dither_ellipse(c, 40, 38, 22.5, 16.5, 11, 9, 8)
  K.dither_ellipse(c, 28, 36, 15.5, 15.5, 11, 10, 8)
  for fx = 22, 56, 5 do
    K.fill_poly(c, { { fx, 51 }, { fx + 2, 56 }, { fx + 5, 51 } }, 8) -- belly fur tufts
  end
  -- Cracked mossy mountain-stone shoulder armor plate with glowing rune fissures!
  K.fill_poly(c, { { 21, 25 }, { 39, 23 }, { 44, 42 }, { 23, 45 } }, 10)
  K.line(c, 21, 25, 39, 23, 15); K.line(c, 25, 34, 40, 32, 8)
  K.line(c, 31, 26, 33, 35, 29, true); K.line(c, 33, 35, 39, 38, 29, true) -- glowing earth rune crack

  -- Multi-faceted glowing amber-gold spirit crystals sprouting from lush emerald moss
  for _, cr in ipairs({ { 31, 21, 29, 7 }, { 39, 17, 29, 10 }, { 47, 19, 28, 8 }, { 54, 25, 29, 6 } }) do
    K.fill_poly(c, { { cr[1] - 3.5, cr[2] + 5 }, { cr[1] - 1, cr[2] - cr[4] }, { cr[1] + 2, cr[2] - cr[4] + 2 }, { cr[1] + 4, cr[2] + 4 } }, cr[3])
    K.line(c, cr[1] - 1, cr[2] - cr[4], cr[1] - 2, cr[2] + 3, 31, true)
    K.px(c, cr[1] - 1, cr[2] - cr[4], 31, true)
  end
  for _, mc in ipairs({ { 25, 25 }, { 35, 23 }, { 44, 22 }, { 52, 28 } }) do
    K.dither_ellipse(c, mc[1], mc[2], 4.8, 3.0, 22, 19, 16)
  end

  -- Snarling wrinkled head, fierce eye under heavy brow & battle-notched ivory tusks
  K.dither_ellipse(c, 19, 41, 10.8, 9.6, 11, 9, 8)
  K.ellipse(c, 9, 44, 4.6, 4.2, 24); K.px(c, 8, 43, 25); K.px(c, 10, 43, 25)
  K.line(c, 16, 34, 23, 36, 1)
  K.rect(c, 17, 36, 5, 3, 26, true); K.px(c, 19, 37, 31, true)
  K.bezier_ribbon(c, { 12, 46 }, { 3, 43 }, { 8, 28 }, 2.8, 0.8, 31, 29, 28, 18)
  K.erase(c, 6, 38) -- battle notch in tusk!
  K.bezier_ribbon(c, { 16, 48 }, { 9, 47 }, { 13, 34 }, 2.3, 0.7, 31, 29, 28, 16)
  K.bezier_ribbon(c, { 60, 36 }, { 68, 33 }, { 65, 45 }, 1.8, 1.0, 11, 9, 8, 12)
  save_boss(c, "elder_spirit_boar")
end

-- ============================================================================
-- 8. ASTRAL FIEND (72x72)
-- Sinuous shackled 4 arms, sculpted ribcage over void vortex, billowing rune streamers
-- ============================================================================
do
  local c = K.new(72, 72)
  -- Ragged billowing indigo & crimson celestial streamers
  K.fill_poly(c, { { 21, 39 }, { 51, 39 }, { 60, 62 }, { 47, 56 }, { 42, 67 }, { 35, 58 }, { 28, 66 }, { 21, 56 }, { 12, 62 } }, 2)
  K.fill_poly(c, { { 21, 39 }, { 29, 39 }, { 18, 61 }, { 12, 62 } }, 4)
  K.bezier_ribbon(c, { 25, 44 }, { 11, 52 }, { 9, 64 }, 2.2, 0.8, 27, 25, 24, 20)
  K.bezier_ribbon(c, { 47, 44 }, { 61, 52 }, { 63, 64 }, 2.2, 0.8, 26, 25, 24, 20)
  -- Four sinuous clawed shadow arms with glowing cyan wrist shackles!
  local arms = {
    { { 24, 28 }, { 12, 21 }, { 9, 12 }, 3.8, 2.2, 5, 3, 1 },
    { { 24, 34 }, { 12, 36 }, { 7, 43 }, 3.5, 2.0, 5, 3, 1 },
    { { 48, 28 }, { 60, 21 }, { 63, 12 }, 3.8, 2.2, 4, 3, 1 },
    { { 48, 34 }, { 60, 36 }, { 65, 43 }, 3.5, 2.0, 4, 3, 1 },
  }
  for _, a in ipairs(arms) do
    K.bezier_ribbon(c, a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], 18)
    local sx = (a[2][1] + a[3][1]) * 0.5
    local sy = (a[2][2] + a[3][2]) * 0.5
    K.ellipse(c, sx, sy, 2.4, 2.0, 14)
    K.px(c, sx, sy, 30, true) -- cyan shackle rune
    local cx, cy = a[3][1], a[3][2]
    K.ellipse(c, cx, cy, 3.0, 2.8, 5)
    K.line(c, cx - 2, cy - 1, cx - 4, cy - 4, 15)
    K.line(c, cx + 2, cy - 1, cx + 4, cy - 4, 15)
  end

  -- Sculpted dark-obsidian ribcage framing swirling cyan-ivory stellar void vortex
  K.dither_ellipse(c, 36, 33, 14.0, 12.0, 6, 3, 1)
  K.ellipse(c, 36, 33, 7.6, 7.6, 0)
  K.ellipse(c, 36, 33, 4.8, 4.8, 30, true)
  K.ellipse(c, 36, 33, 2.3, 2.3, 31, true)
  -- Rib prongs clutching over vortex edges
  for _, ry in ipairs({ 29, 33, 37 }) do
    K.line(c, 25, ry, 30, ry + 1, 14); K.line(c, 47, ry, 42, ry + 1, 13)
  end
  -- Horned obsidian demon mask + glowing cyan eyes + third-eye star sigil
  K.dither_ellipse(c, 36, 17, 8.6, 8.0, 6, 3, 1)
  K.bezier_ribbon(c, { 30, 12 }, { 22, 8 }, { 25, 2 }, 2.3, 0.7, 15, 5, 1, 14)
  K.bezier_ribbon(c, { 42, 12 }, { 50, 8 }, { 47, 2 }, 2.3, 0.7, 15, 4, 1, 14)
  K.rect(c, 30, 16, 4, 2, 30, true); K.px(c, 31, 16, 31, true)
  K.rect(c, 38, 16, 4, 2, 30, true); K.px(c, 39, 16, 31, true)
  K.px(c, 36, 12, 26, true); K.px(c, 36, 11, 31, true)
  K.star_mote(c, 16, 56, false, 31, 30)
  K.star_mote(c, 56, 56, false, 31, 30)
  save_boss(c, "astral_fiend")
end

-- ============================================================================
-- 9. FALLEN STAR MONARCH (72x72)
-- Dynamic planted battle stance, layered lamellar armor, winged pauldrons, runed greatsword
-- ============================================================================
do
  local c = K.new(72, 72)
  -- Sweeping tattered crimson-and-gold royal war cloak
  K.fill_poly(c, { { 22, 24 }, { 49, 24 }, { 65, 56 }, { 54, 63 }, { 40, 56 }, { 28, 63 }, { 14, 59 }, { 5, 50 } }, 25)
  K.fill_poly(c, { { 22, 24 }, { 31, 24 }, { 17, 58 }, { 5, 50 } }, 26)
  K.fill_poly(c, { { 43, 24 }, { 49, 24 }, { 65, 56 }, { 54, 63 } }, 24)
  K.line(c, 7, 50, 15, 57, 29); K.line(c, 54, 61, 63, 55, 28)

  -- Dynamic wide-stance armored legs, sculpted greaves & sabatons
  K.fill_poly(c, { { 26, 46 }, { 35, 46 }, { 29, 64 }, { 19, 64 } }, 4)
  K.rivet_plate(c, 22, 51, 10, 6, 14, 5, 2, 29)
  K.fill_poly(c, { { 16, 62 }, { 30, 62 }, { 31, 67 }, { 15, 67 } }, 5)
  K.line(c, 16, 62, 30, 62, 29)

  K.fill_poly(c, { { 37, 46 }, { 46, 46 }, { 52, 64 }, { 42, 64 } }, 3)
  K.rivet_plate(c, 40, 51, 10, 6, 6, 4, 2, 28)
  K.fill_poly(c, { { 41, 62 }, { 55, 62 }, { 56, 67 }, { 40, 67 } }, 4)
  K.line(c, 41, 62, 55, 62, 28)

  -- Layered dark-iron lamellar breastplate with glowing cyan chest star-scar
  K.fill_poly(c, { { 22, 24 }, { 50, 24 }, { 46, 47 }, { 26, 47 } }, 4)
  K.fill_poly(c, { { 22, 24 }, { 36, 24 }, { 34, 47 }, { 26, 47 } }, 5)
  for ry = 29, 41, 4 do
    K.line(c, 25, ry, 47, ry, 2)
    K.line(c, 26, ry - 1, 46, ry - 1, 28)
  end
  -- Glowing cyan star-scar across sternum
  K.star_mote(c, 36, 33, true, 31, 30)
  K.rivet_plate(c, 31, 41, 10, 12, 27, 25, 24, 29) -- waist tabard

  -- Winged golden pauldrons
  for _, side in ipairs({ -1, 1 }) do
    local px = 36 + side * 16
    K.dither_ellipse(c, px, 26, 7.6, 5.8, 31, 29, 24)
    K.fill_poly(c, { { px + side * 3, 22 }, { px + side * 11, 16 }, { px + side * 8, 25 } }, 29)
    K.line(c, px + side * 3, 22, px + side * 11, 16, 31)
  end

  -- Massive diagonal runed star-iron greatsword trailing starlight sparks!
  K.fill_poly(c, { { 37, 45 }, { 64, 11 }, { 69, 8 }, { 67, 15 }, { 41, 49 } }, 5)
  K.line(c, 64, 11, 69, 8, 31, true)
  K.line(c, 39, 45, 66, 12, 30, true)
  for _, rp in ipairs({ { 47, 36 }, { 53, 28 }, { 59, 20 } }) do
    K.px(c, rp[1], rp[2], 31, true)
  end
  K.line(c, 33, 41, 45, 51, 29); K.line(c, 34, 40, 46, 50, 31)
  K.line(c, 38, 47, 32, 53, 25); K.px(c, 31, 54, 29)

  -- Stern masked face + shattered jagged golden starlight crown
  K.dither_ellipse(c, 36, 18, 7.0, 6.8, 6, 4, 2)
  K.rect(c, 30, 17, 4, 2, 30, true); K.px(c, 31, 17, 31, true)
  K.rect(c, 38, 17, 4, 2, 30, true); K.px(c, 39, 17, 31, true)
  K.fill_poly(c, { { 27, 14 }, { 26, 6 }, { 31, 11 }, { 36, 2 }, { 40, 10 }, { 45, 5 }, { 45, 14 } }, 29)
  K.line(c, 27, 14, 45, 14, 28)
  K.px(c, 36, 3, 31, true)
  K.star_mote(c, 60, 8, false, 31, 30)
  K.star_mote(c, 66, 22, false, 31, 30)
  save_boss(c, "fallen_star_monarch")
end

print("BUILT ALL 9 ENHANCED HANDCRAFTED BOSS SPRITES.")
