-- Generates ALL 114 remaining handcrafted consumable, manual, talisman, material & relic sprites.
-- 113 sprites at 48x48 + 1 tall sprite `ancestral_spirit_tablet` at EXACT 48x72.
-- ZERO AI image generation.

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

-- V2 specular rim & grounding pass across all consumable/manual/relic icons
local orig_save_sprite = K.save_sprite
K.save_sprite = function(c, name, opts)
  local skip = { [K.C(0)] = true, [K.C(1)] = true, [K.C(30)] = true, [K.C(31)] = true }
  local glints = 0
  for y = 1, c.h - 2 do
    for x = 1, c.w - 2 do
      local col = c.img:getPixel(x, y)
      if K.pc.rgbaA(col) > 0 and not skip[col] then
        local up = K.pc.rgbaA(c.img:getPixel(x, y - 1))
        local lf = K.pc.rgbaA(c.img:getPixel(x - 1, y))
        local dn = K.pc.rgbaA(c.img:getPixel(x, y + 1))
        if up == 0 and lf == 0 and glints < 3 and (x + y) % 4 == 0 then
          c.img:drawPixel(x, y, K.C(31))
          glints = glints + 1
        elseif dn == 0 and y >= 28 then
          c.img:drawPixel(x, y, K.C(1))
        end
      end
    end
  end
  orig_save_sprite(c, name, opts)
end

-- Glossy round pill/elixir with optional halo rings or face
local function draw_pill(id, p_hi, p_mid, p_shd, rings, glow_col, face)
  local c = K.new(48, 48)
  if rings then
    K.ellipse(c, 24, 24, 16, 6, rings, true)
    for y = 19, 29 do
      for x = 10, 38 do
        local nx = (x - 24) / 14; local ny = (y - 24) / 4.2
        if nx * nx + ny * ny <= 1.0 then K.erase(c, x, y, true) end
      end
    end
  end
  K.dither_ellipse(c, 24, 25, 10.5, 10.5, p_hi, p_mid, p_shd)
  K.ellipse(c, 20, 21, 3.0, 2.2, 31, glow_col ~= nil)
  if face then
    K.px(c, 20, 24, 1); K.px(c, 27, 24, 1)
    K.line(c, 22, 28, 26, 28, 24)
  end
  if glow_col then
    K.star_mote(c, 35, 14, false, 31, glow_col)
    K.star_mote(c, 13, 35, false, 31, glow_col)
  end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Porcelain salve jar
local function draw_salve(id, jar, balm, lid)
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 29, 11.5, 9.5, jar[1], jar[2], jar[3])
  K.ellipse(c, 24, 20, 10.0, 3.5, balm[1])
  K.ellipse(c, 24, 19, 8.0, 2.4, balm[2])
  K.rect_bevel(c, 16, 12, 16, 5, lid[1], lid[2], lid[3])
  K.px(c, 24, 10, lid[1])
  K.save_sprite(c, id)
end

-- Herbs / Ginseng / Lingzhi / Lotus
local function draw_herb(id, kind, main, accent, glow_col)
  local c = K.new(48, 48)
  if kind == "sprig" then
    K.bezier_ribbon(c, { 24, 41 }, { 22, 26 }, { 25, 10 }, 1.6, 1.0, main[1], main[2], main[3], 18)
    for _, lf in ipairs({ { 16, 30, -1 }, { 32, 27, 1 }, { 17, 20, -1 }, { 31, 17, 1 } }) do
      K.fill_poly(c, { { 24, lf[2] + 3 }, { lf[1], lf[2] - 2 }, { lf[1] + lf[3] * 3, lf[2] - 7 }, { 24 + lf[3] * 3, lf[2] - 1 } }, main[2])
      K.line(c, 24, lf[2] + 3, lf[1], lf[2] - 2, main[1])
    end
    K.ellipse(c, 25, 9, 3.6, 3.6, accent[1], glow_col ~= nil)
  elseif kind == "ginseng" then
    K.dither_ellipse(c, 24, 24, 7.0, 10.0, main[1], main[2], main[3])
    K.bezier_ribbon(c, { 21, 32 }, { 15, 36 }, { 13, 42 }, 2.2, 0.8, main[1], main[2], main[3], 12)
    K.bezier_ribbon(c, { 27, 32 }, { 33, 36 }, { 35, 42 }, 2.2, 0.8, main[1], main[2], main[3], 12)
    K.bezier_ribbon(c, { 18, 22 }, { 11, 20 }, { 9, 27 }, 1.8, 0.7, main[1], main[2], main[3], 10)
    K.bezier_ribbon(c, { 30, 22 }, { 37, 20 }, { 39, 27 }, 1.8, 0.7, main[1], main[2], main[3], 10)
    K.line(c, 24, 15, 24, 9, 18)
    K.ellipse(c, 20, 9, 3.2, 1.8, 20); K.ellipse(c, 28, 9, 3.2, 1.8, 18)
    K.px(c, 24, 7, accent[1], glow_col ~= nil)
  elseif kind == "lingzhi" then
    K.bezier_ribbon(c, { 23, 41 }, { 25, 31 }, { 23, 21 }, 2.8, 2.2, main[1], main[2], main[3], 14)
    K.dither_ellipse(c, 24, 19, 14.5, 7.2, accent[1], accent[2], main[3])
    K.bezier_ribbon(c, { 11, 20 }, { 24, 13 }, { 37, 20 }, 1.4, 1.2, 29, 28, main[3], 18)
  elseif kind == "lotus" then
    for _, ang in ipairs({ -60, -35, -15, 0, 15, 35, 60 }) do
      local rad = math.rad(ang - 90)
      local tx = 24 + math.cos(rad) * 16
      local ty = 30 + math.sin(rad) * 18
      K.fill_poly(c, { { 24, 33 }, { tx - 4, ty + 7 }, { tx, ty }, { tx + 4, ty + 7 } }, (ang < 0) and main[1] or main[2])
      K.line(c, 24, 33, tx, ty, main[1])
    end
    K.ellipse(c, 24, 29, 5.2, 3.0, accent[1], glow_col ~= nil)
    K.fill_poly(c, { { 12, 34 }, { 36, 34 }, { 30, 41 }, { 18, 41 } }, 18)
  elseif kind == "seed" then
    K.dither_ellipse(c, 20, 29, 5.0, 6.2, main[1], main[2], main[3])
    K.dither_ellipse(c, 29, 27, 4.5, 5.8, accent[1], main[2], main[3])
    K.line(c, 20, 23, 22, 16, 20); K.px(c, 22, 15, 22)
  end
  if glow_col then K.star_mote(c, 24, 11, false, 31, glow_col) end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Bound manual book / scroll / jade slip / deed
local function draw_manual(id, cover, trim, emblem, kind, glow_col)
  local c = K.new(48, 48)
  if kind == "book" then
    K.fill_poly(c, { { 11, 8 }, { 37, 8 }, { 39, 10 }, { 39, 41 }, { 13, 41 }, { 11, 39 } }, cover[3])
    K.rect_bevel(c, 11, 8, 26, 31, cover[1], cover[2], cover[3])
    -- Classic Chinese thread-bound spine holes
    for _, sy in ipairs({ 14, 21, 28, 35 }) do
      K.px(c, 14, sy, 31); K.line(c, 11, sy, 14, sy, 31)
    end
    -- Title strip label
    K.rect_bevel(c, 22, 12, 8, 20, trim[1], trim[2], trim[2])
    K.line(c, 26, 15, 26, 29, emblem or cover[3])
    K.px(c, 25, 19, emblem or cover[3]); K.px(c, 27, 25, emblem or cover[3])
    -- Bottom white page block edge
    K.line(c, 13, 39, 37, 39, 31); K.line(c, 14, 40, 38, 40, 15)
  elseif kind == "scroll" then
    K.rect_bevel(c, 10, 13, 28, 22, cover[1], cover[2], cover[3])
    K.rect_bevel(c, 7, 10, 5, 28, trim[1], trim[2], trim[2])
    K.rect_bevel(c, 36, 10, 5, 28, trim[1], trim[2], trim[2])
    K.line(c, 15, 18, 33, 18, emblem or 24)
    K.line(c, 15, 24, 30, 24, emblem or 24)
    K.line(c, 15, 30, 26, 30, emblem or 24)
    K.bezier_ribbon(c, { 24, 35 }, { 21, 41 }, { 26, 43 }, 1.1, 0.7, 27, 25, 24, 10)
  elseif kind == "slip" then
    K.fill_poly(c, { { 17, 7 }, { 31, 7 }, { 33, 9 }, { 33, 39 }, { 31, 41 }, { 17, 41 }, { 15, 39 }, { 15, 9 } }, cover[2])
    K.rect_bevel(c, 16, 8, 16, 32, cover[1], cover[2], cover[3])
    for _, sy in ipairs({ 14, 19, 24, 29, 34 }) do
      K.line(c, 20, sy, 28, sy, emblem or 31)
    end
  end
  if glow_col then K.star_mote(c, 35, 10, false, 31, glow_col) end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Paper talisman
local function draw_talisman(id, paper, ink, accent, glow_col)
  local c = K.new(48, 48)
  K.fill_poly(c, { { 15, 8 }, { 33, 6 }, { 35, 40 }, { 14, 42 } }, paper[2])
  K.line(c, 15, 8, 33, 6, paper[1]); K.line(c, 15, 8, 14, 42, paper[1])
  K.line(c, 33, 6, 35, 40, paper[3]); K.line(c, 14, 42, 35, 40, paper[3])
  -- Calligraphic sigil strokes
  K.line(c, 19, 13, 29, 12, ink)
  K.line(c, 24, 10, 24, 35, ink)
  K.ellipse(c, 24, 20, 4.5, 4.0, ink); K.ellipse(c, 24, 20, 2.5, 2.2, paper[2])
  K.line(c, 19, 28, 29, 27, accent or ink)
  K.line(c, 20, 34, 28, 33, ink)
  if glow_col then K.star_mote(c, 24, 20, false, 31, glow_col) end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Array flag / war banner
local function draw_flag(id, cloth, trim, pole, emblem, banner_wide, glow_col)
  local c = K.new(48, 48)
  K.line(c, 13, 7, 13, 42, pole[2]); K.line(c, 12, 7, 12, 42, pole[1])
  K.ellipse(c, 12.5, 6, 2.5, 2.5, trim[1])
  if banner_wide then
    K.fill_poly(c, { { 14, 10 }, { 39, 10 }, { 39, 32 }, { 33, 29 }, { 27, 34 }, { 20, 29 }, { 14, 33 } }, cloth[2])
    K.line(c, 14, 10, 39, 10, trim[1]); K.line(c, 14, 10, 14, 33, cloth[1])
  else
    K.fill_poly(c, { { 14, 9 }, { 40, 18 }, { 14, 28 } }, cloth[2])
    K.fill_poly(c, { { 14, 9 }, { 40, 18 }, { 14, 17 } }, cloth[1])
    K.line(c, 14, 28, 40, 18, trim[1])
  end
  if emblem then K.ellipse(c, 23, 19, 3.4, 3.4, emblem, glow_col ~= nil) end
  if glow_col then K.star_mote(c, 36, 14, false, 31, glow_col) end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Gourd / flask / jug
local function draw_gourd(id, body, belt, glow_col)
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 30, 10.5, 10.8, body[1], body[2], body[3])
  K.dither_ellipse(c, 24, 16, 6.2, 6.2, body[1], body[2], body[3])
  K.rect_bevel(c, 21, 7, 6, 5, 26, 25, 24) -- cork stopper
  K.rect_bevel(c, 19, 20, 10, 3, belt[1], belt[2], belt[2])
  K.bezier_ribbon(c, { 29, 21 }, { 36, 25 }, { 35, 33 }, 1.2, 0.8, belt[1], belt[2], belt[2], 12)
  if glow_col then K.star_mote(c, 15, 14, false, 31, glow_col) end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Fish
local function draw_fish(id, body, fin, whisker)
  local c = K.new(48, 48)
  K.fill_poly(c, { { 12, 24 }, { 5, 14 }, { 8, 24 }, { 5, 34 } }, fin[2])
  K.fill_poly(c, { { 18, 17 }, { 26, 9 }, { 32, 16 } }, fin[1])
  K.fill_poly(c, { { 22, 31 }, { 28, 38 }, { 31, 31 } }, fin[2])
  K.dither_ellipse(c, 26, 24, 14.5, 8.2, body[1], body[2], body[3])
  for sx = 19, 30, 5 do K.scale_arc(c, sx, 24, 2.8, body[1], body[2], body[3]) end
  K.ellipse(c, 35, 22, 1.8, 1.8, 1); K.px(c, 34, 21, 31)
  if whisker then
    K.bezier_ribbon(c, { 39, 25 }, { 43, 30 }, { 40, 36 }, 1.0, 0.5, 29, 28, 28, 10)
  end
  K.save_sprite(c, id)
end

-- Crystal / Spirit Stone / Ore
local function draw_crystal(id, body, glow_col, multi)
  local c = K.new(48, 48)
  if multi then
    K.fill_poly(c, { { 12, 36 }, { 8, 19 }, { 16, 15 }, { 21, 36 } }, body[3])
    K.fill_poly(c, { { 27, 36 }, { 32, 16 }, { 40, 21 }, { 35, 36 } }, body[2])
  end
  K.fill_poly(c, { { 24, 6 }, { 34, 19 }, { 30, 39 }, { 18, 39 }, { 14, 19 } }, body[2])
  K.fill_poly(c, { { 24, 6 }, { 24, 39 }, { 18, 39 }, { 14, 19 } }, body[1])
  K.line(c, 24, 6, 34, 19, 31, glow_col ~= nil)
  K.line(c, 18, 39, 30, 39, body[3])
  if glow_col then
    K.star_mote(c, 24, 13, false, 31, glow_col)
    K.star_mote(c, 34, 10, false, 31, glow_col)
  end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Raw material / Ore chunk / Timber / Cloth / Plank
local function draw_raw(id, kind, col)
  local c = K.new(48, 48)
  if kind == "ore" then
    K.fill_poly(c, { { 10, 34 }, { 14, 14 }, { 28, 10 }, { 39, 21 }, { 36, 37 }, { 16, 40 } }, col[2])
    K.fill_poly(c, { { 14, 14 }, { 28, 10 }, { 24, 24 }, { 10, 34 } }, col[1])
    K.px(c, 20, 20, col[3], true); K.px(c, 30, 26, col[3], true); K.px(c, 25, 31, col[3], true)
  elseif kind == "bamboo" then
    K.rect_bevel(c, 17, 7, 14, 34, col[1], col[2], col[3])
    for _, gy in ipairs({ 16, 26, 35 }) do K.line(c, 16, gy, 31, gy, col[3]); K.line(c, 17, gy + 1, 30, gy + 1, 22) end
  elseif kind == "log" then
    K.rect_bevel(c, 8, 16, 30, 17, col[1], col[2], col[3])
    K.dither_ellipse(c, 37, 24.5, 4.8, 8.5, 29, 28, col[3])
    K.ellipse(c, 37, 24.5, 2.0, 3.6, col[2])
  elseif kind == "plank" then
    K.fill_poly(c, { { 6, 26 }, { 26, 12 }, { 42, 18 }, { 22, 34 } }, col[2])
    K.line(c, 6, 26, 26, 12, col[1]); K.line(c, 6, 26, 22, 34, col[3])
    K.fill_poly(c, { { 6, 26 }, { 22, 34 }, { 22, 39 }, { 6, 31 } }, col[3])
    K.fill_poly(c, { { 22, 34 }, { 42, 18 }, { 42, 23 }, { 22, 39 } }, col[2])
  elseif kind == "block" then
    K.fill_poly(c, { { 10, 18 }, { 24, 10 }, { 38, 18 }, { 24, 26 } }, col[1])
    K.fill_poly(c, { { 10, 18 }, { 24, 26 }, { 24, 40 }, { 10, 32 } }, col[2])
    K.fill_poly(c, { { 24, 26 }, { 38, 18 }, { 38, 32 }, { 24, 40 } }, col[3])
  elseif kind == "ingot" then
    -- Classic Chinese sycee yuanbao gold/iron ingot!
    K.fill_poly(c, { { 6, 22 }, { 14, 34 }, { 34, 34 }, { 42, 22 }, { 31, 24 }, { 17, 24 } }, col[2])
    K.line(c, 6, 22, 17, 24, col[1]); K.line(c, 31, 24, 42, 22, col[1])
    K.dither_ellipse(c, 24, 21, 9.0, 5.0, col[1], col[2], col[3])
  elseif kind == "cloth" then
    K.rect_bevel(c, 10, 17, 26, 15, col[1], col[2], col[3])
    K.dither_ellipse(c, 36, 24.5, 4.5, 7.5, col[1], col[3], 1)
    K.line(c, 18, 17, 18, 31, 29); K.line(c, 26, 17, 26, 31, 29)
  end
  K.save_sprite(c, id)
end

-- Pouch / Satchel / Bag
local function draw_pouch(id, body, cord, badge, glow_col)
  local c = K.new(48, 48)
  K.fill_poly(c, { { 17, 9 }, { 24, 15 }, { 31, 9 }, { 28, 18 }, { 20, 18 } }, body[1])
  K.dither_ellipse(c, 24, 29, 12.2, 11.2, body[1], body[2], body[3])
  K.rect_bevel(c, 17, 16, 14, 4, cord[1], cord[2], cord[2])
  if badge then K.ellipse(c, 24, 29, 3.6, 3.6, badge, glow_col ~= nil); K.px(c, 24, 29, 31, glow_col ~= nil) end
  if glow_col then K.star_mote(c, 36, 15, false, 31, glow_col) end
  K.save_sprite(c, id, { outline_glow = false })
end

-- 1. PILLS & SALVES (15)
draw_pill("minor_healing_pill", 27, 25, 24, nil, nil)
draw_pill("qi_gathering_pill", 23, 20, 17, nil, 22)
draw_pill("marrow_pill", 31, 29, 28, nil, 29)
draw_pill("blood_tempering_pill", 27, 26, 24, nil, 26)
draw_pill("meridian_mending_pill", 31, 30, 14, 30, 30)
draw_pill("huaxing_veil_pill", 15, 13, 12, nil, 14)
draw_pill("crimson_core_elixir", 29, 26, 24, 29, 26)
draw_pill("crimson_dantian_usurper_pill", 26, 24, 1, 26, 26)
draw_pill("jade_lotus_rebirth_pill", 23, 20, 17, 30, 30)
draw_pill("heaven_opening_pill", 31, 29, 28, 30, 30)
draw_pill("nine_turn_nirvana_pill", 31, 29, 24, 29, 29)
draw_pill("hallucinogenic_pill_slag", 14, 12, 2, nil, nil)
draw_pill("captured_sentient_pill", 31, 29, 28, 30, 30, true)
draw_salve("bone_knitting_salve", { 15, 13, 4 }, { 23, 20 }, { 26, 25, 24 })
draw_salve("jade_bone_sculpting_salve", { 23, 20, 17 }, { 31, 30 }, { 29, 28, 24 })

-- 2. HERBS, FOOD, FISH & GOURDS (17)
draw_herb("dried_spirit_herb", "sprig", { 20, 18, 16 }, { 29, 28 })
draw_herb("golden_mutant_spirit_herb", "sprig", { 29, 28, 18 }, { 31, 29 }, 29)
draw_herb("spirit_herb_seed", "seed", { 21, 18, 16 }, { 29, 28 })
draw_herb("blood_ginseng", "ginseng", { 27, 25, 24 }, { 29, 28 }, 26)
draw_herb("lingzhi", "lingzhi", { 11, 9, 8 }, { 27, 25 })
draw_herb("frost_lotus", "lotus", { 31, 30, 14 }, { 31, 30 }, 30)
draw_herb("thousand_year_lotus", "lotus", { 31, 27, 25 }, { 31, 29 }, 29)

do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 28, 14, 10, 31, 15, 13)
  K.ellipse(c, 24, 18, 5, 3.2, 31); K.px(c, 24, 17, 13)
  K.line(c, 16, 22, 22, 18, 14); K.line(c, 32, 22, 26, 18, 14)
  K.save_sprite(c, "meat_bun")
end
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 30, 17, 8, 31); K.ellipse(c, 24, 30, 13, 5.5, 15)
  K.dither_ellipse(c, 24, 26, 11, 5.8, 29, 26, 24)
  K.line(c, 16, 25, 12, 21, 25); K.line(c, 32, 25, 36, 21, 25)
  K.px(c, 22, 23, 20); K.px(c, 26, 24, 20)
  K.save_sprite(c, "braised_spirit_carp")
end
draw_fish("spirit_carp", { 31, 29, 26 }, { 27, 25 }, false)
draw_fish("golden_whisker_catfish", { 29, 28, 10 }, { 28, 24 }, true)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 25, 14, 6, 29); K.ellipse(c, 24, 25, 11, 4.2, 27)
  K.fill_poly(c, { { 10, 25 }, { 38, 25 }, { 32, 38 }, { 16, 38 } }, 23)
  K.line(c, 16, 38, 32, 38, 18)
  K.line(c, 20, 19, 19, 11, 31, true); K.line(c, 27, 18, 28, 10, 31, true)
  K.save_sprite(c, "ginseng_beast_broth", { outline_glow = false })
end
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 29, 12, 11, 11, 9, 8)
  K.rect_bevel(c, 17, 14, 14, 5, 27, 25, 24) -- red wax seal cloth
  K.rect_bevel(c, 20, 24, 8, 9, 29, 28, 24) -- label
  K.px(c, 24, 28, 25)
  K.save_sprite(c, "aged_spirit_wine")
end
draw_gourd("water_gourd", { 29, 28, 10 }, { 26, 25 })
draw_gourd("jade_pill_gourd", { 23, 20, 17 }, { 29, 28 }, 30)
draw_gourd("knotted_beggar_gourd", { 11, 9, 8 }, { 15, 10 })
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 28, 11, 11, 27, 25, 24)
  K.rect_bevel(c, 19, 12, 10, 7, 29, 28, 24)
  K.star_mote(c, 24, 28, false, 31, 26)
  K.save_sprite(c, "yao_blood_tub_essence", { outline_glow = false })
end

-- 3. MANUALS, SCROLLS, JADE SLIPS & DEEDS (22)
draw_manual("rustic_breathing_manual", { 11, 10, 8 }, { 31, 15 }, 1, "book")
draw_manual("azure_cloud_manual", { 30, 14, 5 }, { 31, 29 }, 5, "book", 30)
draw_manual("blood_furnace_manual", { 27, 25, 24 }, { 29, 28 }, 1, "book", 26)
draw_manual("blood_roar_manual", { 26, 24, 1 }, { 29, 28 }, 26, "book")
draw_manual("crimson_slaughter_manual", { 25, 24, 1 }, { 27, 25 }, 29, "book", 26)
draw_manual("dragon_elephant_manual", { 29, 28, 24 }, { 31, 29 }, 24, "book", 29)
draw_manual("eight_extremities_manual", { 11, 9, 8 }, { 29, 28 }, 25, "book")
draw_manual("empyrean_canon_manual", { 31, 29, 28 }, { 30, 14 }, 26, "book", 30)
draw_manual("star_plucking_manual", { 6, 4, 2 }, { 31, 30 }, 30, "book", 30)
draw_manual("vajra_bell_manual", { 29, 28, 10 }, { 31, 29 }, 25, "book", 29)
draw_manual("vajra_step_manual", { 28, 10, 9 }, { 31, 29 }, 24, "book")
draw_manual("weeping_jade_sutra", { 23, 20, 17 }, { 31, 29 }, 16, "book", 22)

draw_manual("cloud_step_scroll", { 31, 30, 14 }, { 29, 28 }, 5, "scroll", 30)
draw_manual("frost_needle_scroll", { 31, 23, 18 }, { 14, 5 }, 30, "scroll", 30)
draw_manual("renewal_scroll", { 23, 21, 18 }, { 29, 28 }, 16, "scroll", 22)
draw_manual("sword_qi_scroll", { 31, 15, 13 }, { 29, 28 }, 30, "scroll", 30)
draw_manual("thunder_palm_scroll", { 31, 29, 28 }, { 6, 4 }, 30, "scroll", 30)
draw_manual("tianji_jade_scroll", { 23, 20, 17 }, { 31, 29 }, 30, "scroll", 30)
draw_manual("inscribed_jade_slip", { 23, 20, 17 }, { 29, 28 }, 31, "slip", 22)
draw_manual("jade_slip_manual", { 21, 18, 16 }, { 29, 28 }, 30, "slip", 30)
draw_manual("land_deed", { 31, 29, 28 }, { 25, 24 }, 25, "scroll")
draw_manual("item_ticket", { 29, 28, 10 }, { 25, 24 }, 24, "slip")

-- 4. TALISMANS, FLAGS & BANNERS (18)
draw_talisman("beast_contract_talisman", { 29, 28, 10 }, 25, 18)
draw_talisman("cloud_step_talisman", { 31, 30, 14 }, 5, 30, 30)
draw_talisman("corpse_refining_talisman", { 29, 28, 10 }, 1, 26, 26)
draw_talisman("lifespan_blood_curse_talisman", { 27, 25, 24 }, 1, 29, 26)
draw_talisman("thunder_talisman", { 31, 29, 28 }, 5, 30, 30)
draw_talisman("veil_cloak_talisman", { 15, 13, 12 }, 30, 14, 30)

draw_flag("fire_array_flag", { 27, 25, 24 }, { 31, 29 }, { 11, 9 }, 29, false, 26)
draw_flag("water_array_flag", { 30, 14, 5 }, { 31, 29 }, { 11, 9 }, 31, false, 30)
draw_flag("ward_array_flag", { 29, 28, 10 }, { 31, 29 }, { 11, 9 }, 22, false, 29)
draw_flag("spirit_array_flag", { 23, 20, 17 }, { 31, 29 }, { 11, 9 }, 30, false, 30)
draw_flag("sealing_array_flag", { 14, 13, 12 }, { 29, 28 }, { 11, 9 }, 26, false)
draw_flag("sealing_cage_flag", { 5, 3, 1 }, { 29, 28 }, { 14, 4 }, 30, false, 30)
draw_flag("teleport_array_flag", { 15, 6, 4 }, { 31, 30 }, { 11, 9 }, 30, false, 30)
draw_flag("trap_array_flag", { 11, 9, 8 }, { 27, 25 }, { 10, 8 }, 26, false)
draw_flag("lightning_rod_flag", { 30, 14, 4 }, { 31, 29 }, { 15, 4 }, 31, false, 30)
draw_flag("illusion_banner", { 14, 13, 12 }, { 30, 29 }, { 11, 9 }, 30, true, 30)
draw_flag("nine_chain_seal_banner", { 26, 25, 24 }, { 31, 29 }, { 15, 4 }, 29, true, 29)
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 24, 16, 16, 29, 28, 24)
  K.ellipse(c, 24, 24, 11, 11, 1)
  K.ellipse(c, 24, 24, 7, 7, 26, true)
  K.star_mote(c, 24, 24, true, 31, 30)
  K.save_sprite(c, "god_slaying_array_plate", { outline_glow = false })
end

-- 5. MATERIALS, STONES, CORES, RELICS & TOOLS (41)
do
  local c = K.new(48, 48)
  for _, cp in ipairs({ { 18, 29 }, { 29, 28 }, { 23, 21 } }) do
    K.dither_ellipse(c, cp[1], cp[2], 7.5, 7.5, 31, 29, 28)
    K.rect(c, cp[1] - 2, cp[2] - 2, 4, 4, 1)
    K.erase(c, cp[1] - 1, cp[2] - 1); K.erase(c, cp[1], cp[2] - 1)
  end
  K.save_sprite(c, "copper_cash")
end
draw_crystal("spirit_stone", { 31, 30, 14 }, nil, false)
draw_crystal("mid_spirit_stone", { 31, 30, 14 }, 30, true)
draw_crystal("high_spirit_stone", { 23, 20, 17 }, 30, true)
draw_crystal("immortal_spirit_jade", { 31, 29, 22 }, 30, true)

draw_raw("spirit_iron_ore", "ore", { 14, 4, 30 })
draw_raw("heavenfall_star_iron", "ore", { 15, 5, 30 })
draw_raw("raw_bamboo_culm", "bamboo", { 21, 18, 16 })
draw_raw("raw_jade_boulder", "ore", { 22, 19, 31 })
draw_raw("raw_spirit_silk", "cloth", { 31, 30, 14 })
draw_raw("raw_stone_chunk", "ore", { 15, 13, 14 })
draw_raw("raw_timber_log", "log", { 11, 9, 8 })
draw_raw("polished_jade_slab", "block", { 23, 20, 17 })
draw_raw("item_cloth_bolt", "cloth", { 15, 13, 12 })
draw_raw("item_ingot", "ingot", { 31, 29, 28 })
draw_raw("item_plank", "plank", { 11, 10, 8 })
draw_raw("item_stone_block", "block", { 15, 13, 4 })
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 8, 16, 32, 22, 11, 10, 8)
  K.line(c, 8, 22, 39, 22, 28); K.rect_bevel(c, 21, 20, 6, 6, 31, 29, 28)
  K.line(c, 16, 16, 16, 11, 28); K.line(c, 32, 16, 32, 11, 28); K.line(c, 16, 11, 32, 11, 29)
  K.save_sprite(c, "item_furniture_kit")
end
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 8, 26 }, { 32, 14 }, { 40, 22 }, { 16, 34 } }, 14)
  K.line(c, 8, 26, 32, 14, 31)
  K.fill_poly(c, { { 8, 26 }, { 16, 34 }, { 16, 38 }, { 8, 30 } }, 4)
  K.fill_poly(c, { { 16, 34 }, { 40, 22 }, { 40, 26 }, { 16, 38 } }, 13)
  K.save_sprite(c, "whetstone")
end

draw_pill("beast_core", 22, 19, 16, nil, 22)
draw_pill("golden_core", 31, 29, 28, 29, 29)
draw_pill("bloodline_essence", 27, 25, 24, 26, 26)
draw_pill("earth_fire_essence", 29, 26, 24, 27, 26)
do
  local c = K.new(48, 48)
  K.flame_tuft(c, 24, 26, 20, 28, 24, 26, 29, false)
  K.flame_tuft(c, 24, 27, 10, 14, 30, 31, nil, true)
  K.px(c, 21, 27, 1); K.px(c, 27, 27, 1)
  K.save_sprite(c, "sentient_beast_flame_seed", { outline_glow = false })
end
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 21, 7.5, 7.5, 31, 30, 14, true)
  K.fill_poly(c, { { 17, 28 }, { 31, 28 }, { 33, 40 }, { 15, 40 } }, 30, true)
  K.px(c, 21, 20, 1); K.px(c, 27, 20, 1)
  K.star_mote(c, 24, 10, false, 31, 30)
  K.save_sprite(c, "captive_nascent_soul", { outline_glow = false })
end
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 27, 10.5, 11.5, 27, 25, 24)
  K.bezier_ribbon(c, { 24, 17 }, { 21, 10 }, { 26, 8 }, 2.2, 1.4, 27, 25, 24, 10)
  K.line(c, 18, 24, 29, 29, 24)
  K.save_sprite(c, "harvested_organ")
end
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 24, 12.0, 12.0, 31, 29, 28)
  K.ellipse(c, 24, 24, 7.0, 7.0, 1)
  K.ellipse(c, 24, 24, 4.0, 4.0, 30, true)
  K.px(c, 24, 10, 29); K.px(c, 24, 38, 28); K.px(c, 10, 24, 29); K.px(c, 38, 24, 28)
  K.save_sprite(c, "bronze_puppet_core", { outline_glow = false })
end
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 21, 14, 5.5, 10); K.ellipse(c, 24, 21, 11, 3.5, 1)
  K.fill_poly(c, { { 10, 21 }, { 38, 21 }, { 32, 36 }, { 16, 36 } }, 9)
  K.line(c, 21, 24, 25, 31, 1); K.line(c, 25, 31, 22, 35, 1) -- crack
  K.save_sprite(c, "cracked_alms_bowl")
end

draw_pouch("herb_satchel", { 20, 18, 16 }, { 29, 28 }, 22)
draw_pouch("storage_pouch", { 14, 13, 12 }, { 29, 28 }, 29, 29)
draw_pouch("spirit_beast_bag", { 27, 25, 24 }, { 31, 29 }, 29, 29)
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 29, 12, 11, 6, 4, 2)
  K.rect_bevel(c, 17, 13, 14, 5, 26, 25, 24)
  K.line(c, 15, 25, 33, 25, 18)
  K.px(c, 20, 29, 22, true); K.px(c, 27, 27, 22, true); K.px(c, 25, 33, 30, true)
  K.save_sprite(c, "hundred_venom_gu_jar", { outline_glow = false })
end
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 7, 27 }, { 41, 15 }, { 43, 22 }, { 9, 34 } }, 20)
  K.line(c, 7, 27, 41, 15, 23); K.line(c, 9, 34, 43, 22, 16)
  for s = -2, 2 do K.line(c, 9, 28 + s, 41, 16 + s, 31) end
  K.save_sprite(c, "jade_guqin_zither")
end
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 26, 12, 10, 29, 28, 24)
  K.ellipse(c, 24, 17, 9, 3.5, 1)
  K.line(c, 17, 34, 14, 41, 24); K.line(c, 31, 34, 34, 41, 24); K.line(c, 24, 35, 24, 42, 24)
  K.flame_tuft(c, 24, 13, 8, 8, 26, 29, 31, true)
  K.save_sprite(c, "pill_furnace", { outline_glow = false })
end
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 6, 26 }, { 24, 18 }, { 42, 22 }, { 34, 34 }, { 12, 34 } }, 28)
  K.line(c, 6, 26, 42, 22, 31); K.line(c, 12, 34, 34, 34, 24)
  K.fill_poly(c, { { 17, 22 }, { 25, 10 }, { 32, 22 } }, 30, true)
  K.save_sprite(c, "folding_spirit_skiff", { outline_glow = false })
end
do
  local c = K.new(48, 48)
  K.bezier_ribbon(c, { 12, 14 }, { 24, 6 }, { 36, 14 }, 1.6, 1.6, 27, 25, 24, 16)
  K.ellipse(c, 24, 26, 10, 10, 10)
  K.ellipse(c, 24, 26, 7, 7, 0)
  for y = 20, 32 do
    for x = 18, 30 do
      local dx = x - 24; local dy = y - 26
      if dx * dx + dy * dy <= 49 then K.erase(c, x, y) end
    end
  end
  K.ellipse(c, 14, 26, 2.8, 2.8, 29); K.ellipse(c, 34, 26, 2.8, 2.8, 29)
  K.save_sprite(c, "wind_steed_bridle")
end
for _, ch in ipairs({
  { "black_iron_shackles", { 14, 4, 2 } },
  { "sealing_chains", { 29, 28, 10 } },
}) do
  local c = K.new(48, 48)
  K.ellipse(c, 14, 26, 7, 7, ch[2][1]); K.ellipse(c, 14, 26, 4, 4, 0)
  K.ellipse(c, 34, 26, 7, 7, ch[2][1]); K.ellipse(c, 34, 26, 4, 4, 0)
  for y = 22, 30 do
    for x = 10, 18 do if (x-14)^2 + (y-26)^2 <= 16 then K.erase(c, x, y) end end
    for x = 30, 38 do if (x-34)^2 + (y-26)^2 <= 16 then K.erase(c, x, y) end end
  end
  K.line(c, 20, 26, 28, 26, ch[2][2])
  K.px(c, 24, 26, 30, true)
  K.save_sprite(c, ch[1], { outline_glow = false })
end
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 14, 12 }, { 34, 12 }, { 36, 34 }, { 24, 40 }, { 12, 34 } }, 25)
  K.line(c, 14, 12, 34, 12, 29); K.line(c, 24, 18, 24, 34, 29)
  K.ellipse(c, 24, 24, 4, 4, 26, true)
  K.save_sprite(c, "blood_pit_tally", { outline_glow = false })
end
do
  local c = K.new(48, 48)
  for _, ix in ipairs({ 19, 24, 29 }) do
    K.line(c, ix, 18, ix, 39, 28)
    K.px(c, ix, 17, 26, true)
    K.bezier_ribbon(c, { ix, 15 }, { ix - 3, 10 }, { ix + 2, 6 }, 0.9, 0.4, 31, 30, 15, 10)
  end
  K.save_sprite(c, "soul_cleansing_incense", { outline_glow = false })
end
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 14, 40 }, { 14, 14 }, { 24, 8 }, { 34, 14 }, { 34, 40 } }, 13)
  K.fill_poly(c, { { 14, 40 }, { 14, 14 }, { 24, 8 }, { 24, 40 } }, 15)
  K.line(c, 19, 14, 29, 34, 30, true); K.line(c, 28, 17, 18, 30, 30, true)
  K.rect_bevel(c, 11, 38, 26, 5, 14, 4, 2)
  K.save_sprite(c, "sword_scar_stele", { outline_glow = false })
end

-- 6. TALL RELIC: ancestral_spirit_tablet (EXACT 48x72!)
do
  local c = K.new(48, 72)
  -- Tiered lotus pedestal base
  K.rect_bevel(c, 7, 59, 34, 7, 29, 28, 24)
  K.rect_bevel(c, 11, 52, 26, 8, 23, 20, 17)
  -- Lotus petals wrapping base
  for _, px in ipairs({ 14, 20, 26, 32 }) do
    K.fill_poly(c, { { px - 3, 56 }, { px, 50 }, { px + 3, 56 } }, 27)
    K.px(c, px, 51, 31)
  end
  -- Carved upright spirit-jade memorial tablet with rounded dragon crest
  K.fill_poly(c, { { 14, 52 }, { 14, 16 }, { 24, 8 }, { 34, 16 }, { 34, 52 } }, 19)
  K.rect_bevel(c, 15, 17, 18, 35, 22, 19, 16)
  -- Gold carved inner border frame
  K.rect_bevel(c, 18, 21, 12, 27, 31, 29, 24)
  K.rect(c, 19, 22, 10, 25, 17)
  -- Golden calligraphic ancestor inscription strokes
  for _, iy in ipairs({ 25, 30, 35, 40, 44 }) do
    K.line(c, 22, iy, 26, iy, 29)
    K.px(c, 24, iy - 1, 31)
  end
  -- Dragon crest finial
  K.ellipse(c, 24, 12, 4.5, 3.8, 29)
  K.px(c, 24, 12, 30, true); K.px(c, 24, 7, 31, true)
  -- Flanking glowing incense sticks with wisps
  for _, ix in ipairs({ 8, 40 }) do
    K.line(c, ix, 43, ix, 59, 10)
    K.px(c, ix, 42, 26, true)
    K.bezier_ribbon(c, { ix, 39 }, { ix - 2, 33 }, { ix + 1, 28 }, 0.8, 0.4, 31, 30, 15, 10)
  end
  K.star_mote(c, 24, 16, false, 31, 30)
  K.save_sprite(c, "ancestral_spirit_tablet", { outline_glow = false })
end

print("BUILT ALL 114 CONSUMABLE, MANUAL & RELIC ITEM SPRITES.")
