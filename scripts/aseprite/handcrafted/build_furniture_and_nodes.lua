-- Generates ALL 61 handcrafted furniture & harvest node sprites (48x48, ZERO AI generation).
-- Preserves `mat_ramp` slots 12..=15 on crafted wood/stone/cloth furniture bodies so
-- `crates/frontend/src/sprites.rs` material tinting works natively!

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

-- Material-ramp shorthand (slots 12..15 are dynamically tinted by mat_ramp_*)
local M_HI, M_MID, M_SHD, M_DK = 15, 14, 13, 12

-- Grounded V2 polish wrapper: preserves mat_ramp slots 12..15, adds subtle specular & rim contrast.
local orig_save_sprite = K.save_sprite
K.save_sprite = function(c, name, opts)
  local protected = {
    [K.C(12)] = true, [K.C(13)] = true, [K.C(14)] = true, [K.C(15)] = true,
    [K.C(0)] = true, [K.C(1)] = true, [K.C(30)] = true, [K.C(31)] = true,
  }
  local glints = 0
  for y = 1, c.h - 2 do
    for x = 1, c.w - 2 do
      local col = c.img:getPixel(x, y)
      if K.pc.rgbaA(col) > 0 and not protected[col] then
        local up = K.pc.rgbaA(c.img:getPixel(x, y - 1))
        local lf = K.pc.rgbaA(c.img:getPixel(x - 1, y))
        local dn = K.pc.rgbaA(c.img:getPixel(x, y + 1))
        if up == 0 and lf == 0 and glints < 5 and (x + y) % 3 == 0 then
          c.img:drawPixel(x, y, K.C(31))
          glints = glints + 1
        elseif dn == 0 and y >= 24 then
          c.img:drawPixel(x, y, K.C(1))
        end
      end
    end
  end
  orig_save_sprite(c, name, opts)
end

-- Helper: cast-shadow ellipse on ground under furniture
local function shadow_base(c, cy, rx, ry)
  K.ellipse(c, 24, cy or 41, rx or 16, ry or 4, 1)
end

-- 1. furn_alarm_gong (spirit-jade law bell on crimson-gold frame)
do
  local c = K.new(48, 48)
  shadow_base(c, 42, 16, 3)
  K.rect_bevel(c, 8, 9, 4, 33, 26, 25, 24)
  K.rect_bevel(c, 36, 9, 4, 33, 26, 25, 24)
  K.rect_bevel(c, 5, 7, 38, 5, 31, 29, 24)
  K.line(c, 24, 12, 24, 17, 29)
  K.dither_ellipse(c, 24, 27, 10.5, 10.5, 23, 20, 17)
  K.ellipse(c, 24, 27, 4.5, 4.5, 29)
  K.px(c, 23, 26, 31, true)
  K.save_sprite(c, "furn_alarm_gong")
end

-- 2. furn_alchemy_tripod (Bronze Pill Tripod with glowing fire underneath)
do
  local c = K.new(48, 48)
  shadow_base(c, 42, 14, 3)
  K.line(c, 15, 33, 12, 42, 24); K.line(c, 16, 33, 13, 42, 28)
  K.line(c, 33, 33, 36, 42, 24); K.line(c, 32, 33, 35, 42, 28)
  K.line(c, 24, 35, 24, 43, 24)
  K.flame_tuft(c, 24, 37, 10, 8, 25, 27, 29, true)
  K.dither_ellipse(c, 24, 27, 13.0, 10.0, 29, 28, 24)
  K.ellipse(c, 24, 19, 10.0, 3.8, 29); K.ellipse(c, 24, 19, 7.5, 2.5, 1)
  K.rect_bevel(c, 9, 17, 4, 8, 31, 29, 24)
  K.rect_bevel(c, 35, 17, 4, 8, 31, 29, 24)
  K.flame_tuft(c, 24, 14, 8, 9, 26, 29, 31, true)
  K.save_sprite(c, "furn_alchemy_tripod", { outline_glow = false })
end

-- 3. furn_altar (Ancestral Incense Altar - mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 6, 22, 36, 18, M_HI, M_MID, M_DK)
  K.rect_bevel(c, 4, 18, 40, 6, M_HI, M_SHD, M_DK)
  K.rect_bevel(c, 12, 26, 24, 10, 26, 25, 24) -- red altar cloth
  K.line(c, 12, 35, 35, 35, 29)
  -- Bronze censer + flanking candles
  K.dither_ellipse(c, 24, 15, 5.2, 3.8, 29, 28, 24)
  K.line(c, 22, 12, 22, 8, 10); K.px(c, 22, 7, 26, true)
  K.line(c, 26, 12, 26, 8, 10); K.px(c, 26, 7, 26, true)
  K.rect(c, 10, 12, 3, 6, 31); K.px(c, 11, 10, 29, true)
  K.rect(c, 35, 12, 3, 6, 31); K.px(c, 36, 10, 29, true)
  K.save_sprite(c, "furn_altar", { outline_glow = false })
end

-- 4. furn_anvil (Hundred-Forging Anvil)
do
  local c = K.new(48, 48)
  shadow_base(c, 41, 15, 3)
  K.rect_bevel(c, 14, 31, 20, 10, 11, 9, 8) -- oak stump base
  K.fill_poly(c, { { 6, 19 }, { 38, 19 }, { 34, 26 }, { 28, 32 }, { 19, 32 }, { 14, 25 } }, 4)
  K.fill_poly(c, { { 6, 19 }, { 40, 19 }, { 38, 23 }, { 14, 23 } }, 14)
  K.line(c, 7, 19, 39, 19, 31)
  K.save_sprite(c, "furn_anvil")
end

-- 5. furn_armor_stand (mat_ramp stand + lacquered armor)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 14, 37, 20, 5, M_HI, M_MID, M_DK)
  K.rect_bevel(c, 22, 10, 4, 28, M_HI, M_SHD, M_DK)
  K.rect_bevel(c, 10, 15, 28, 3, M_HI, M_SHD, M_DK)
  K.rivet_plate(c, 15, 17, 18, 16, 27, 25, 24, 29)
  K.ellipse(c, 24, 11, 5.5, 4.5, 29)
  K.save_sprite(c, "furn_armor_stand")
end

-- 6. furn_ascension_pool (Immortal Ascension Pool)
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 26, 20, 16, 23, 20, 17)
  K.dither_ellipse(c, 24, 26, 15, 11, 31, 30, 14, true)
  K.ellipse(c, 24, 25, 8, 5, 31, true)
  K.star_mote(c, 17, 18, false, 31, 30)
  K.star_mote(c, 32, 29, false, 31, 30)
  K.save_sprite(c, "furn_ascension_pool", { outline_glow = false })
end

-- 7. furn_bagua_pill_furnace (Laozi Eight-Trigram Pill Furnace)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 10, 35, 28, 7, 14, 4, 2)
  K.fill_poly(c, { { 12, 16 }, { 24, 8 }, { 36, 16 }, { 38, 34 }, { 10, 34 } }, 28)
  K.rivet_plate(c, 13, 18, 22, 15, 31, 29, 24, 28)
  K.ellipse(c, 24, 25, 5.5, 5.5, 1)
  K.ellipse(c, 24, 25, 3.0, 3.0, 30, true)
  K.line(c, 24, 19, 24, 31, 31, true)
  K.flame_tuft(c, 24, 10, 10, 8, 26, 29, 31, true)
  K.save_sprite(c, "furn_bagua_pill_furnace", { outline_glow = false })
end

-- 8. furn_bath_tub (Cedar Medicinal Soaking Tub - mat_ramp)
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 30, 17, 11, M_HI, M_MID, M_DK)
  K.ellipse(c, 24, 22, 17, 8, M_HI)
  K.ellipse(c, 24, 22, 14, 6, 30, true)
  K.line(c, 9, 28, 39, 28, 28); K.line(c, 11, 35, 37, 35, 28) -- brass hoops
  K.bezier_ribbon(c, { 18, 18 }, { 16, 11 }, { 20, 8 }, 1.0, 0.5, 31, 30, 15, 10)
  K.bezier_ribbon(c, { 29, 19 }, { 31, 12 }, { 27, 8 }, 1.0, 0.5, 31, 30, 15, 10)
  K.save_sprite(c, "furn_bath_tub", { outline_glow = false })
end

-- 9. furn_bed (Canopy Carved Bed - mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 6, 8, 36, 34, M_HI, M_MID, M_DK)
  K.rect_bevel(c, 10, 14, 28, 24, 31, 15, 13) -- sheet
  K.rect_bevel(c, 10, 22, 28, 16, 27, 25, 24) -- crimson quilt
  K.rect_bevel(c, 14, 13, 20, 6, 31, 29, 15) -- pillow
  K.rect(c, 6, 8, 4, 34, M_HI); K.rect(c, 38, 8, 4, 34, M_SHD)
  K.rect_bevel(c, 5, 6, 38, 4, 29, 28, 24) -- canopy rail
  K.save_sprite(c, "furn_bed")
end

-- 10. furn_biaoju_desk (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 5, 18, 38, 14, M_HI, M_MID, M_DK)
  K.rect_bevel(c, 7, 32, 6, 10, M_MID, M_SHD, M_DK)
  K.rect_bevel(c, 35, 32, 6, 10, M_MID, M_SHD, M_DK)
  K.rect_bevel(c, 10, 20, 12, 8, 31, 29, 15) -- ledger scroll
  K.rect_bevel(c, 28, 21, 9, 6, 27, 25, 24) -- seal box
  K.px(c, 32, 24, 29)
  K.save_sprite(c, "furn_biaoju_desk")
end

-- 11. furn_bonsai
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 12, 31, 24, 11, 23, 20, 17)
  K.rect_bevel(c, 10, 29, 28, 4, 23, 21, 18)
  K.bezier_ribbon(c, { 22, 30 }, { 16, 20 }, { 30, 14 }, 3.2, 1.8, 11, 9, 8, 18)
  K.dither_ellipse(c, 18, 16, 7.5, 4.5, 22, 19, 16)
  K.dither_ellipse(c, 30, 13, 8.0, 4.8, 22, 18, 16)
  K.dither_ellipse(c, 24, 22, 5.5, 3.2, 20, 18, 16)
  K.save_sprite(c, "furn_bonsai")
end

-- 12. furn_bookshelf (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 7, 6, 34, 37, M_HI, M_MID, M_DK)
  for _, sy in ipairs({ 14, 25, 36 }) do
    K.rect(c, 10, sy - 6, 28, 7, 1)
    K.line(c, 9, sy + 1, 38, sy + 1, M_HI)
    for bx = 11, 33, 4 do
      local bc = ((bx + sy) % 3 == 0) and 29 or (((bx + sy) % 3 == 1) and 25 or 19)
      K.rect(c, bx, sy - 5, 3, 6, bc)
    end
  end
  K.save_sprite(c, "furn_bookshelf")
end

-- 13. furn_brazier
do
  local c = K.new(48, 48)
  shadow_base(c, 42, 12, 3)
  K.line(c, 16, 32, 13, 42, 4); K.line(c, 32, 32, 35, 42, 4)
  K.line(c, 24, 34, 24, 42, 2)
  K.dither_ellipse(c, 24, 28, 12.5, 6.8, 14, 4, 2)
  K.ellipse(c, 24, 24, 10, 3.2, 24)
  K.flame_tuft(c, 24, 17, 14, 15, 25, 27, 29, true)
  K.save_sprite(c, "furn_brazier", { outline_glow = false })
end

-- 14. furn_bulletin_board (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 8, 10, 5, 33, M_HI, M_SHD, M_DK)
  K.rect_bevel(c, 35, 10, 5, 33, M_HI, M_SHD, M_DK)
  K.rect_bevel(c, 5, 8, 38, 26, M_HI, M_MID, M_DK)
  K.rect_bevel(c, 4, 6, 40, 4, 26, 25, 24) -- tiled roof cap
  -- Pinned notices
  K.rect(c, 9, 13, 8, 10, 31); K.line(c, 11, 16, 15, 16, 1); K.px(c, 13, 13, 26)
  K.rect(c, 20, 14, 8, 11, 29); K.line(c, 22, 18, 26, 18, 24); K.px(c, 24, 14, 26)
  K.rect(c, 31, 13, 7, 9, 23); K.line(c, 32, 16, 36, 16, 16); K.px(c, 34, 13, 26)
  K.save_sprite(c, "furn_bulletin_board")
end

-- 15. furn_cage
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 8, 36, 32, 6, 14, 4, 2)
  K.rect_bevel(c, 8, 8, 32, 5, 14, 4, 2)
  for bx = 10, 38, 5 do
    K.line(c, bx, 12, bx, 36, 15); K.line(c, bx + 1, 12, bx + 1, 36, 4)
  end
  K.rect_bevel(c, 20, 21, 8, 7, 31, 29, 28) -- spirit lock seal
  K.px(c, 24, 24, 30, true)
  K.save_sprite(c, "furn_cage", { outline_glow = false })
end

-- 16. furn_carpentry (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 5, 20, 38, 10, M_HI, M_MID, M_DK)
  K.rect_bevel(c, 7, 30, 6, 12, M_MID, M_SHD, M_DK)
  K.rect_bevel(c, 35, 30, 6, 12, M_MID, M_SHD, M_DK)
  K.rect_bevel(c, 10, 15, 20, 5, 29, 28, 10) -- planed plank
  K.line(c, 32, 14, 38, 22, 14); K.line(c, 33, 14, 39, 22, 31) -- hand saw
  K.save_sprite(c, "furn_carpentry")
end

-- 17. furn_celestial_gate (Golden Celestial Ascension Gate)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 4, 38, 40, 5, 31, 29, 24)
  K.rect_bevel(c, 8, 12, 6, 26, 31, 29, 24)
  K.rect_bevel(c, 34, 12, 6, 26, 31, 29, 24)
  K.fill_poly(c, { { 2, 12 }, { 24, 4 }, { 46, 12 }, { 42, 16 }, { 6, 16 } }, 29)
  K.line(c, 2, 12, 24, 4, 31); K.line(c, 24, 4, 46, 12, 31)
  K.ellipse(c, 24, 26, 10, 11, 30, true)
  K.ellipse(c, 24, 26, 5, 7, 31, true)
  K.save_sprite(c, "furn_celestial_gate", { outline_glow = false })
end

-- 18. furn_chest (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 8, 18, 32, 22, M_HI, M_MID, M_DK)
  K.line(c, 8, 25, 39, 25, 1)
  K.line(c, 13, 18, 13, 39, 28); K.line(c, 34, 18, 34, 39, 28)
  K.rect_bevel(c, 20, 22, 8, 7, 31, 29, 24)
  K.px(c, 24, 25, 1)
  K.save_sprite(c, "furn_chest")
end

-- 19. furn_cooking_hearth
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 6, 20, 36, 22, 11, 9, 8)
  K.ellipse(c, 24, 20, 14, 6, 15); K.ellipse(c, 24, 19, 12, 4.5, 4) -- iron wok
  K.ellipse(c, 24, 18, 9, 3, 27) -- simmering broth
  K.rect(c, 18, 30, 12, 10, 1)
  K.flame_tuft(c, 24, 36, 10, 7, 25, 27, 29, true)
  K.bezier_ribbon(c, { 21, 14 }, { 19, 8 }, { 23, 5 }, 1.0, 0.5, 31, 30, 15, 10)
  K.save_sprite(c, "furn_cooking_hearth", { outline_glow = false })
end

-- 20 & 21. furn_door & furn_door_open (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 8, 4, 32, 40, M_HI, M_SHD, M_DK)
  K.rect_bevel(c, 11, 7, 26, 35, M_HI, M_MID, M_DK)
  K.line(c, 24, 7, 24, 41, 1)
  K.ellipse(c, 19, 25, 2.2, 2.2, 29); K.ellipse(c, 29, 25, 2.2, 2.2, 29)
  K.save_sprite(c, "furn_door")
end
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 8, 4, 32, 40, M_HI, M_SHD, M_DK)
  K.rect(c, 11, 7, 26, 35, 1)
  K.fill_poly(c, { { 11, 7 }, { 19, 11 }, { 19, 41 }, { 11, 41 } }, M_MID)
  K.line(c, 19, 11, 19, 41, M_HI)
  K.save_sprite(c, "furn_door_open")
end

-- 22. furn_drying_rack (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 9, 10, 4, 32, M_HI, M_SHD, M_DK)
  K.rect_bevel(c, 35, 10, 4, 32, M_HI, M_SHD, M_DK)
  for _, ry in ipairs({ 14, 26 }) do
    K.line(c, 7, ry, 41, ry, M_HI)
    for hx = 14, 33, 6 do
      K.line(c, hx, ry, hx, ry + 7, 18)
      K.ellipse(c, hx, ry + 6, 2.2, 3.0, 20)
    end
  end
  K.save_sprite(c, "furn_drying_rack")
end

-- 23. furn_heart_mirror (Jasper Heart-Mirror Stele)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 11, 36, 26, 6, 23, 20, 17)
  K.dither_ellipse(c, 24, 21, 13.5, 16.0, 23, 20, 17)
  K.dither_ellipse(c, 24, 21, 9.5, 12.0, 31, 30, 14, true)
  K.line(c, 19, 15, 29, 25, 31, true)
  K.save_sprite(c, "furn_heart_mirror", { outline_glow = false })
end

-- 24. furn_incense_brazier (Dongfu Earth-Fire Lava Crucible)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 9, 34, 30, 8, 4, 2, 1)
  K.dither_ellipse(c, 24, 26, 15, 10, 5, 3, 1)
  K.ellipse(c, 24, 20, 12, 4.5, 26, true)
  K.flame_tuft(c, 24, 15, 14, 14, 25, 27, 29, true)
  K.save_sprite(c, "furn_incense_brazier", { outline_glow = false })
end

-- 25. furn_inscription_desk (Book of Life & Death Jade Pedestal)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 12, 36, 24, 6, 23, 20, 17)
  K.rect_bevel(c, 17, 20, 14, 16, 22, 18, 16)
  K.fill_poly(c, { { 8, 14 }, { 24, 17 }, { 40, 14 }, { 37, 23 }, { 24, 25 }, { 11, 23 } }, 31)
  K.line(c, 24, 17, 24, 25, 24)
  K.line(c, 14, 18, 21, 19, 26); K.line(c, 27, 19, 34, 18, 26)
  K.star_mote(c, 24, 10, false, 31, 30)
  K.save_sprite(c, "furn_inscription_desk", { outline_glow = false })
end

-- 26. furn_jade_bed (Nine-Dragon Spirit-Jade Bed)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 6, 10, 36, 31, 23, 20, 17)
  K.rect_bevel(c, 9, 13, 30, 25, 31, 30, 19)
  K.rect_bevel(c, 13, 14, 22, 6, 31, 29, 28) -- gold dragon pillow
  K.line(c, 6, 10, 41, 10, 29); K.line(c, 6, 40, 41, 40, 28)
  K.star_mote(c, 24, 28, false, 31, 30)
  K.save_sprite(c, "furn_jade_bed", { outline_glow = false })
end

-- 27. furn_kang_bed (Heated Brick Kang Bed - mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 5, 16, 38, 24, M_HI, M_MID, M_DK)
  K.rect_bevel(c, 8, 19, 32, 14, 29, 28, 10) -- woven straw mat
  K.rect_bevel(c, 10, 21, 14, 10, 26, 25, 24) -- folded quilt
  K.rect(c, 18, 35, 12, 5, 1); K.px(c, 24, 37, 26, true) -- firebox ember
  K.save_sprite(c, "furn_kang_bed", { outline_glow = false })
end

-- 28. furn_lantern (Crimson Paper Street Lantern)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 22, 4, 4, 38, 10, 9, 8)
  K.line(c, 24, 8, 34, 8, 28)
  K.dither_ellipse(c, 34, 20, 7.5, 9.0, 27, 26, 24, true)
  K.line(c, 27, 17, 41, 17, 29); K.line(c, 27, 23, 41, 23, 29)
  K.rect_bevel(c, 30, 10, 8, 3, 31, 29, 24)
  K.rect_bevel(c, 30, 28, 8, 3, 31, 29, 24)
  K.line(c, 34, 31, 34, 38, 29)
  K.save_sprite(c, "furn_lantern", { outline_glow = false })
end

-- 29. furn_lattice_door (Silk-Screen Lattice Door - mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 8, 4, 32, 40, M_HI, M_SHD, M_DK)
  K.rect(c, 12, 8, 24, 32, 31) -- translucent silk paper
  for lx = 12, 36, 6 do K.line(c, lx, 8, lx, 40, M_SHD) end
  for ly = 8, 40, 8 do K.line(c, 12, ly, 36, ly, M_SHD) end
  K.line(c, 24, 4, 24, 43, M_DK)
  K.save_sprite(c, "furn_lattice_door")
end

-- 30. furn_lion (Carved Guardian Stone Foo-Dog Lion - mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 8, 35, 32, 8, M_HI, M_SHD, M_DK)
  -- Crouched muscular legs & paws
  K.rect_bevel(c, 13, 27, 6, 9, M_HI, M_MID, M_DK)
  K.rect_bevel(c, 29, 27, 6, 9, M_HI, M_MID, M_DK)
  K.dither_ellipse(c, 24, 26, 9.5, 8.5, M_HI, M_MID, M_DK)
  -- Curled mane halo + lion ears
  K.dither_ellipse(c, 24, 16, 10.5, 8.2, M_HI, M_SHD, M_DK)
  K.ellipse(c, 15, 10, 3.0, 2.8, M_HI); K.ellipse(c, 33, 10, 3.0, 2.8, M_MID)
  -- Sculpted snarling snout & crimson guardian eyes
  K.rect_bevel(c, 18, 16, 12, 6, M_HI, M_MID, M_DK)
  K.px(c, 20, 14, 26); K.px(c, 28, 14, 26)
  K.line(c, 20, 19, 28, 19, 1); K.px(c, 21, 19, 31); K.px(c, 27, 19, 31)
  K.dither_ellipse(c, 16, 33, 3.4, 3.4, 31, 29, 24) -- brocade ball under paw
  K.save_sprite(c, "furn_lion")
end

-- 31. furn_loom (Cloud-Silk Weaver's Loom - mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 8, 14, 32, 26, M_HI, M_SHD, M_DK)
  K.rect(c, 12, 18, 24, 16, 31) -- woven silk
  for lx = 14, 34, 3 do K.line(c, lx, 18, lx, 33, 30) end
  K.rect_bevel(c, 6, 24, 36, 4, 29, 28, 24) -- shuttle bar
  K.save_sprite(c, "furn_loom")
end

-- 32. furn_lotus_basin (Dongfu Glacial Yin Crucible)
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 26, 17, 12, 31, 30, 14)
  K.ellipse(c, 24, 23, 13, 8, 14)
  K.ellipse(c, 24, 23, 10, 6, 30, true)
  K.ellipse(c, 24, 22, 4, 3, 31, true)
  K.star_mote(c, 24, 14, false, 31, 30)
  K.save_sprite(c, "furn_lotus_basin", { outline_glow = false })
end

-- 33. furn_market_stall (Bazaar Merchant Stall - mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 6, 24, 36, 16, M_HI, M_MID, M_DK)
  K.rect(c, 8, 14, 4, 10, M_SHD); K.rect(c, 36, 14, 4, 10, M_SHD)
  K.fill_poly(c, { { 4, 15 }, { 10, 6 }, { 38, 6 }, { 44, 15 } }, 25)
  for sx = 8, 40, 8 do K.line(c, sx, 6, sx, 15, 29) end
  K.ellipse(c, 16, 23, 3.0, 2.5, 29); K.ellipse(c, 24, 23, 3.0, 2.5, 20); K.ellipse(c, 32, 23, 3.0, 2.5, 26)
  K.save_sprite(c, "furn_market_stall")
end

-- 34. furn_medicine_cabinet (Hundred-Drawer Apothecary Chest - mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 6, 6, 36, 37, M_HI, M_MID, M_DK)
  for r = 0, 4 do
    for col = 0, 3 do
      local dx = 9 + col * 8
      local dy = 10 + r * 6
      K.rect_bevel(c, dx, dy, 7, 5, M_HI, M_SHD, M_DK)
      K.px(c, dx + 3, dy + 2, 29)
    end
  end
  K.save_sprite(c, "furn_medicine_cabinet")
end

-- 35. furn_pedestal (Jade Relic Display Pedestal - mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 10, 35, 28, 7, M_HI, M_SHD, M_DK)
  K.rect_bevel(c, 14, 19, 20, 16, M_HI, M_MID, M_DK)
  K.rect_bevel(c, 11, 15, 26, 6, 23, 20, 17)
  K.star_mote(c, 24, 11, false, 31, 30)
  K.save_sprite(c, "furn_pedestal", { outline_glow = false })
end

-- 36. furn_sawhorse (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 8, 19, 32, 5, M_HI, M_MID, M_DK)
  K.thick_line(c, 12, 24, 8, 41, 1.5, M_SHD)
  K.thick_line(c, 36, 24, 40, 41, 1.5, M_SHD)
  K.line(c, 14, 24, 18, 39, M_DK); K.line(c, 34, 24, 30, 39, M_DK)
  K.save_sprite(c, "furn_sawhorse")
end

-- 37. furn_screen (Painted Landscape Screen - mat_ramp)
do
  local c = K.new(48, 48)
  for i = 0, 2 do
    local sx = 5 + i * 13
    local oy = (i == 1) and -2 or 0
    K.rect_bevel(c, sx, 9 + oy, 12, 32, M_HI, M_SHD, M_DK)
    K.rect(c, sx + 2, 12 + oy, 8, 26, 31)
    K.fill_poly(c, { { sx + 2, 33 + oy }, { sx + 6, 22 + oy }, { sx + 10, 33 + oy } }, 19)
  end
  K.save_sprite(c, "furn_screen")
end

-- 38. furn_sect_task_stele (Fengshen Investiture Jade Stele)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 10, 36, 28, 7, 29, 28, 24)
  K.fill_poly(c, { { 13, 36 }, { 13, 12 }, { 24, 5 }, { 35, 12 }, { 35, 36 } }, 19)
  K.rect_bevel(c, 15, 14, 18, 22, 23, 20, 17)
  for _, iy in ipairs({ 18, 23, 28, 32 }) do K.line(c, 19, iy, 29, iy, 29) end
  K.star_mote(c, 24, 9, false, 31, 29)
  K.save_sprite(c, "furn_sect_task_stele", { outline_glow = false })
end

-- 39. furn_shop_sign (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 22, 6, 4, 38, M_HI, M_SHD, M_DK)
  K.line(c, 14, 10, 38, 10, M_HI)
  K.rect_bevel(c, 14, 13, 22, 16, 26, 25, 24)
  K.line(c, 14, 13, 35, 13, 29); K.line(c, 14, 28, 35, 28, 29)
  K.ellipse(c, 25, 21, 3.8, 3.8, 29)
  K.save_sprite(c, "furn_shop_sign")
end

-- 40. furn_smelter
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 10, 41 }, { 14, 14 }, { 20, 8 }, { 28, 8 }, { 34, 14 }, { 38, 41 } }, 9)
  K.fill_poly(c, { { 10, 41 }, { 14, 14 }, { 20, 8 }, { 22, 41 } }, 11)
  K.rect(c, 18, 27, 12, 14, 1)
  K.flame_tuft(c, 24, 35, 10, 10, 25, 27, 29, true)
  K.ellipse(c, 24, 9, 5, 2, 1)
  K.save_sprite(c, "furn_smelter", { outline_glow = false })
end

-- 41. furn_spirit_pillar (Five-Phase Resonance Pillar)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 11, 36, 26, 7, 14, 4, 2)
  K.rect_bevel(c, 16, 10, 16, 26, 23, 20, 17)
  K.line(c, 24, 13, 24, 33, 30, true)
  K.rect_bevel(c, 12, 6, 24, 5, 31, 29, 28)
  K.star_mote(c, 24, 22, false, 31, 30)
  K.save_sprite(c, "furn_spirit_pillar", { outline_glow = false })
end

-- 42. furn_step_debris
do
  local c = K.new(48, 48)
  for _, lf in ipairs({ { 14, 28, 28 }, { 24, 32, 26 }, { 33, 24, 29 }, { 18, 19, 18 }, { 29, 36, 10 }, { 12, 37, 11 } }) do
    K.ellipse(c, lf[1], lf[2], 3.4, 2.0, lf[3])
    K.px(c, lf[1] - 1, lf[2] - 1, 31)
  end
  K.save_sprite(c, "furn_step_debris")
end

-- 43. furn_stone_lock (Dongfu Gravity Array Stele)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 10, 35, 28, 7, 14, 4, 2)
  K.fill_poly(c, { { 12, 35 }, { 14, 12 }, { 24, 7 }, { 34, 12 }, { 36, 35 } }, 4)
  K.ellipse(c, 24, 22, 8.0, 8.0, 1)
  K.ellipse(c, 24, 22, 4.5, 4.5, 30, true)
  K.save_sprite(c, "furn_stone_lock", { outline_glow = false })
end

-- 44. furn_stonecutter (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 6, 22, 36, 18, M_HI, M_MID, M_DK)
  K.rect_bevel(c, 11, 14, 16, 10, 23, 20, 17) -- jade slab being carved
  K.line(c, 30, 12, 36, 24, 14); K.rect(c, 35, 10, 4, 5, 28) -- mallet/chisel
  K.save_sprite(c, "furn_stonecutter")
end

-- 45. furn_straw_bed
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 6, 16 }, { 42, 16 }, { 44, 38 }, { 4, 38 } }, 28)
  K.fill_poly(c, { { 6, 16 }, { 42, 16 }, { 42, 24 }, { 6, 24 } }, 29)
  for sx = 9, 39, 5 do K.line(c, sx, 17, sx - 2, 37, 10) end
  K.rect_bevel(c, 12, 15, 12, 7, 15, 13, 12) -- rolled blanket
  K.save_sprite(c, "furn_straw_bed")
end

-- 46. furn_tea_table (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 6, 19, 36, 11, M_HI, M_MID, M_DK)
  K.rect_bevel(c, 9, 30, 5, 11, M_MID, M_SHD, M_DK)
  K.rect_bevel(c, 34, 30, 5, 11, M_MID, M_SHD, M_DK)
  K.dither_ellipse(c, 22, 18, 5.2, 4.2, 23, 20, 17) -- jade teapot
  K.line(c, 17, 18, 13, 16, 20)
  K.ellipse(c, 32, 20, 2.2, 2.0, 31); K.ellipse(c, 13, 21, 2.2, 2.0, 31)
  K.save_sprite(c, "furn_tea_table")
end

-- 47. furn_town_signpost (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 22, 8, 4, 35, M_HI, M_SHD, M_DK)
  K.fill_poly(c, { { 10, 12 }, { 36, 12 }, { 42, 16 }, { 36, 20 }, { 10, 20 } }, M_HI)
  K.fill_poly(c, { { 38, 22 }, { 12, 22 }, { 6, 26 }, { 12, 30 }, { 38, 30 } }, M_MID)
  K.line(c, 14, 16, 33, 16, 24); K.line(c, 15, 26, 34, 26, 24)
  K.save_sprite(c, "furn_town_signpost")
end

-- 48. furn_trapdoor (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 8, 10, 32, 28, M_HI, M_MID, M_DK)
  for lx = 14, 34, 6 do K.line(c, lx, 12, lx, 36, M_DK) end
  K.ellipse(c, 24, 30, 3.5, 3.5, 29); K.px(c, 24, 30, 1)
  K.save_sprite(c, "furn_trapdoor")
end

-- 49. furn_vanity_mirror
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 12, 33, 24, 8, 25, 24, 1)
  K.dither_ellipse(c, 24, 19, 11.5, 13.5, 31, 29, 24)
  K.dither_ellipse(c, 24, 19, 8.2, 10.2, 31, 30, 14, true)
  K.line(c, 19, 13, 28, 23, 31, true)
  K.save_sprite(c, "furn_vanity_mirror", { outline_glow = false })
end

-- 50. furn_vault_chest (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 6, 15, 36, 26, M_HI, M_SHD, M_DK)
  K.rivet_plate(c, 8, 17, 32, 22, 14, 4, 2, 29)
  K.rect_bevel(c, 20, 23, 8, 9, 31, 29, 24)
  K.px(c, 24, 27, 1)
  K.save_sprite(c, "furn_vault_chest")
end

-- 51. furn_weapon_rack (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 7, 36, 34, 5, M_HI, M_SHD, M_DK)
  K.rect_bevel(c, 10, 12, 4, 25, M_HI, M_SHD, M_DK)
  K.rect_bevel(c, 34, 12, 4, 25, M_HI, M_SHD, M_DK)
  for _, wx in ipairs({ 17, 24, 31 }) do
    K.line(c, wx, 6, wx, 34, (wx == 24) and 30 or 15, wx == 24)
    K.line(c, wx - 2, 28, wx + 2, 28, 29)
  end
  K.save_sprite(c, "furn_weapon_rack", { outline_glow = false })
end

-- 52. furn_wine_rack (mat_ramp)
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 7, 8, 34, 34, M_HI, M_MID, M_DK)
  for _, ry in ipairs({ 18, 30 }) do
    K.rect(c, 10, ry - 7, 28, 8, 1)
    for _, rx in ipairs({ 15, 24, 33 }) do
      K.dither_ellipse(c, rx, ry - 3, 3.5, 4.0, 27, 25, 24)
      K.px(c, rx, ry - 6, 29)
    end
  end
  K.save_sprite(c, "furn_wine_rack")
end

-- 53. furn_wine_vat
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 29, 14.5, 11.5, 11, 9, 8)
  K.ellipse(c, 24, 19, 11, 4, 26)
  K.line(c, 24, 16, 24, 19, 29)
  K.rect_bevel(c, 19, 25, 10, 9, 29, 28, 24)
  K.px(c, 24, 29, 25)
  K.save_sprite(c, "furn_wine_vat")
end

-- 54. furn_yaochi_peach_tree
do
  local c = K.new(48, 48)
  shadow_base(c, 42, 12, 3)
  K.bezier_ribbon(c, { 24, 42 }, { 22, 30 }, { 25, 21 }, 4.0, 2.8, 11, 9, 8, 16)
  K.dither_ellipse(c, 24, 16, 15.5, 10.5, 22, 19, 16)
  K.dither_ellipse(c, 16, 19, 8.0, 6.0, 22, 18, 16)
  K.dither_ellipse(c, 32, 18, 8.0, 6.0, 20, 18, 16)
  for _, p in ipairs({ { 16, 14 }, { 25, 11 }, { 33, 17 }, { 22, 21 } }) do
    K.dither_ellipse(c, p[1], p[2], 3.0, 2.8, 31, 27, 25)
  end
  K.save_sprite(c, "furn_yaochi_peach_tree")
end

-- ============================================================================
-- 7 HARVEST NODES (48x48)
-- ============================================================================
-- node_bamboo
do
  local c = K.new(48, 48)
  shadow_base(c, 42, 15, 3)
  for _, bx in ipairs({ { 14, 12 }, { 23, 6 }, { 33, 10 } }) do
    K.rect_bevel(c, bx[1], bx[2], 5, 42 - bx[2], 22, 19, 16)
    for gy = bx[2] + 6, 38, 7 do K.line(c, bx[1] - 1, gy, bx[1] + 5, gy, 16); K.px(c, bx[1] + 1, gy - 1, 23) end
    K.fill_poly(c, { { bx[1] + 4, bx[2] + 6 }, { bx[1] + 12, bx[2] + 2 }, { bx[1] + 7, bx[2] + 9 } }, 20)
    K.px(c, bx[1] + 10, bx[2] + 3, 23)
  end
  K.save_sprite(c, "node_bamboo")
end

-- node_fishing_spot
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 27, 19, 12, 30, 14, 5)
  K.ellipse(c, 24, 27, 13, 7, 30, true)
  K.ellipse(c, 24, 27, 7, 3.5, 31, true)
  K.fill_poly(c, { { 17, 24 }, { 24, 19 }, { 29, 25 } }, 27) -- leaping spirit fish
  K.px(c, 26, 22, 31)
  K.save_sprite(c, "node_fishing_spot", { outline_glow = false })
end

-- node_herb_patch
do
  local c = K.new(48, 48)
  shadow_base(c, 37, 17, 4)
  K.ellipse(c, 24, 34, 17, 7, 9)
  for _, hx in ipairs({ 13, 21, 29, 35 }) do
    K.line(c, hx, 33, hx, 20, 18)
    K.ellipse(c, hx - 3, 25, 3.2, 2.0, 20); K.ellipse(c, hx + 3, 24, 3.2, 2.0, 19)
    K.ellipse(c, hx, 18, 2.8, 2.8, (hx == 21 or hx == 35) and 29 or 27)
    K.px(c, hx - 1, 17, 31)
  end
  K.save_sprite(c, "node_herb_patch")
end

-- node_jade
do
  local c = K.new(48, 48)
  shadow_base(c, 40, 17, 3)
  K.fill_poly(c, { { 8, 38 }, { 14, 18 }, { 28, 12 }, { 40, 22 }, { 38, 40 } }, 13)
  K.fill_poly(c, { { 18, 34 }, { 22, 12 }, { 30, 16 }, { 28, 34 } }, 20)
  K.line(c, 22, 12, 28, 34, 23)
  K.fill_poly(c, { { 26, 36 }, { 31, 19 }, { 38, 24 }, { 33, 36 } }, 22)
  K.star_mote(c, 24, 18, true, 31, 30)
  K.save_sprite(c, "node_jade", { outline_glow = false })
end

-- node_ore
do
  local c = K.new(48, 48)
  shadow_base(c, 40, 17, 3)
  K.fill_poly(c, { { 8, 39 }, { 12, 18 }, { 25, 11 }, { 38, 20 }, { 40, 39 } }, 13)
  K.fill_poly(c, { { 12, 18 }, { 25, 11 }, { 23, 39 }, { 8, 39 } }, 14)
  for _, v in ipairs({ { 16, 22 }, { 28, 25 }, { 21, 32 }, { 33, 33 } }) do
    K.rect(c, v[1], v[2], 4, 3, 29); K.px(c, v[1], v[2], 31)
  end
  K.save_sprite(c, "node_ore")
end

-- node_rock
do
  local c = K.new(48, 48)
  shadow_base(c, 40, 18, 3)
  K.fill_poly(c, { { 7, 38 }, { 11, 20 }, { 24, 12 }, { 37, 19 }, { 41, 38 } }, 13)
  K.fill_poly(c, { { 11, 20 }, { 24, 12 }, { 25, 38 }, { 7, 38 } }, 14)
  K.line(c, 19, 17, 25, 29, 4); K.line(c, 27, 22, 34, 31, 4)
  K.px(c, 15, 17, 31); K.px(c, 21, 14, 31)
  K.save_sprite(c, "node_rock")
end

-- node_tree
do
  local c = K.new(48, 48)
  shadow_base(c, 42, 14, 3)
  K.rect_bevel(c, 20, 26, 8, 16, 11, 9, 8)
  K.line(c, 22, 27, 22, 40, 10)
  K.dither_ellipse(c, 24, 17, 15, 11, 22, 19, 16)
  K.dither_ellipse(c, 14, 21, 8, 7, 20, 18, 16)
  K.dither_ellipse(c, 34, 20, 8, 7, 19, 17, 16)
  K.px(c, 19, 11, 23); K.px(c, 23, 9, 23); K.px(c, 13, 17, 22)
  K.save_sprite(c, "node_tree")
end

print("BUILT ALL 61 FURNITURE & HARVEST NODE SPRITES.")
