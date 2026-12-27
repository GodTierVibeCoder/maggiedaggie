-- Generates ALL 92 remaining handcrafted gear item sprites (48x48, ZERO AI generation).
-- Archetypes: jian, dao, staffs/spears/halberds, fans/needles/claws/prosthetics,
--             headgear/masks, armor/robes, bracers/greaves/boots, belts/sashes/pendants/rings.

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

-- V2 specular rim & shadow grounding pass across all gear icons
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
        if up == 0 and lf == 0 and glints < 4 and (x + y) % 3 == 0 then
          c.img:drawPixel(x, y, K.C(31))
          glints = glints + 1
        elseif dn == 0 and y >= 26 then
          c.img:drawPixel(x, y, K.C(1))
        end
      end
    end
  end
  orig_save_sprite(c, name, opts)
end

-- Diagonal double-edged jian sword (top-right tip -> bottom-left hilt)
local function draw_jian(id, blade_hi, blade_mid, blade_shd, guard, hilt, tassel, glow_col, extra)
  local c = K.new(48, 48)
  -- Blade polygon (angled 45 deg)
  K.fill_poly(c, { { 17, 29 }, { 37, 9 }, { 40, 8 }, { 39, 11 }, { 19, 31 } }, blade_mid)
  K.line(c, 17, 29, 37, 9, blade_hi)
  K.line(c, 19, 31, 39, 11, blade_shd)
  K.line(c, 18, 30, 38, 10, extra and extra.fuller or blade_hi)
  K.px(c, 40, 8, glow_col or 31, glow_col ~= nil)
  if extra and extra.rust then
    K.px(c, 25, 22, 24); K.px(c, 31, 16, 9); K.px(c, 28, 19, 8)
    K.erase(c, 34, 14)
  end
  if extra and extra.runes then
    for _, rp in ipairs({ { 23, 25 }, { 28, 20 }, { 33, 15 } }) do
      K.px(c, rp[1], rp[2], extra.runes, true)
    end
  end
  -- Crossguard
  K.fill_poly(c, { { 12, 26 }, { 22, 36 }, { 20, 38 }, { 10, 28 } }, guard[2])
  K.line(c, 12, 26, 22, 36, guard[1])
  if guard[3] then K.px(c, 16, 32, guard[3], glow_col ~= nil) end
  -- Hilt & pommel
  K.thick_line(c, 15, 33, 9, 39, 1.3, hilt[2])
  K.line(c, 14, 32, 8, 38, hilt[1])
  K.ellipse(c, 8, 40, 2.2, 2.2, guard[2]); K.px(c, 7, 39, guard[1])
  -- Silk tassel
  if tassel then
    K.bezier_ribbon(c, { 8, 41 }, { 13, 44 }, { 18, 41 }, 1.1, 0.7, tassel[1], tassel[2], tassel[3], 12)
  end
  if glow_col then
    K.line(c, 20, 28, 39, 9, glow_col, true)
    K.star_mote(c, 38, 10, extra and extra.big_star, 31, glow_col)
    if extra and extra.aura_motes then
      K.star_mote(c, 26, 14, false, 31, glow_col)
      K.star_mote(c, 34, 24, false, 31, glow_col)
    end
  end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Curved broad Chinese dao saber
local function draw_dao(id, b_hi, b_mid, b_shd, spine, guard, hilt, tassel, glow_col, notched)
  local c = K.new(48, 48)
  -- Wide sweeping belly blade
  K.fill_poly(c, {
    { 17, 29 }, { 29, 14 }, { 38, 8 }, { 40, 14 }, { 32, 24 }, { 20, 32 },
  }, b_mid)
  K.line(c, 17, 29, 29, 14, spine)
  K.line(c, 29, 14, 38, 8, spine)
  K.line(c, 20, 32, 32, 24, b_hi)
  K.line(c, 32, 24, 40, 14, b_hi)
  K.line(c, 21, 28, 34, 15, b_shd)
  if notched then
    K.erase(c, 33, 22); K.erase(c, 37, 17)
  end
  -- Ringed brass/iron disc guard
  K.ellipse(c, 17, 31, 4.2, 3.0, guard[2])
  K.line(c, 14, 29, 20, 33, guard[1])
  -- Grip + ring pommel
  K.thick_line(c, 16, 33, 9, 40, 1.5, hilt[2])
  K.line(c, 15, 32, 8, 39, hilt[1])
  K.ellipse(c, 8, 41, 2.4, 2.4, guard[2]); K.px(c, 8, 41, 0)
  if tassel then
    K.bezier_ribbon(c, { 9, 42 }, { 16, 44 }, { 22, 39 }, 1.2, 0.7, tassel[1], tassel[2], tassel[3], 12)
  end
  if glow_col then
    K.line(c, 21, 31, 39, 14, glow_col, true)
    K.star_mote(c, 38, 12, false, 31, glow_col)
  end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Long polearm: staff, spear, or halberd
local function draw_polearm(id, kind, shaft, head, accent, glow_col)
  local c = K.new(48, 48)
  -- Diagonal shaft
  K.thick_line(c, 9, 40, 35, 13, 1.5, shaft[2])
  K.line(c, 8, 39, 34, 12, shaft[1])
  K.line(c, 10, 41, 36, 14, shaft[3])
  if kind == "bamboo" then
    for i = 0, 5 do
      local bx = 11 + i * 4.5
      local by = 38 - i * 4.5
      K.line(c, bx - 1.5, by - 1.5, bx + 1.5, by + 1.5, shaft[3])
      K.px(c, bx, by - 1, 22)
    end
    K.ellipse(c, 36, 12, 2.2, 2.2, accent[1])
    K.line(c, 36, 10, 40, 8, 20)
  elseif kind == "zen" then
    -- Khakkhara monk pewter rings
    K.ellipse(c, 36, 12, 6.2, 6.2, head[2])
    K.ellipse(c, 36, 12, 4.0, 4.0, 0)
    K.erase(c, 36, 12)
    K.line(c, 33, 8, 39, 16, head[1])
    for _, rp in ipairs({ { 31, 9 }, { 40, 8 }, { 41, 15 }, { 32, 16 } }) do
      K.ellipse(c, rp[1], rp[2], 1.7, 1.7, accent[1])
      K.px(c, rp[1], rp[2], 0)
    end
  elseif kind == "spear" then
    K.fill_poly(c, { { 31, 15 }, { 42, 6 }, { 36, 19 } }, head[2])
    K.line(c, 31, 15, 42, 6, head[1])
    K.line(c, 36, 19, 42, 6, head[3])
    K.bezier_ribbon(c, { 31, 17 }, { 29, 25 }, { 34, 28 }, 1.6, 0.7, accent[1], accent[2], accent[3], 12)
  elseif kind == "halberd" then
    -- Spear tip + crescent moon axe blade
    K.fill_poly(c, { { 32, 14 }, { 42, 6 }, { 36, 18 } }, head[2])
    K.line(c, 32, 14, 42, 6, head[1])
    K.fill_poly(c, { { 28, 17 }, { 35, 22 }, { 38, 29 }, { 29, 27 }, { 25, 21 } }, head[2])
    K.line(c, 35, 22, 38, 29, head[1])
    K.line(c, 29, 27, 38, 29, head[3])
    K.rect_bevel(c, 29, 15, 5, 5, accent[1], accent[2], accent[3])
    K.bezier_ribbon(c, { 28, 19 }, { 21, 24 }, { 22, 31 }, 1.4, 0.6, accent[1], accent[2], accent[3], 10)
  elseif kind == "rod" then
    K.bezier_ribbon(c, { 9, 40 }, { 24, 18 }, { 40, 10 }, 1.2, 0.5, shaft[1], shaft[2], shaft[3], 16)
    K.line(c, 40, 10, 40, 32, 15) -- fishing line
    K.px(c, 39, 32, 26); K.px(c, 40, 33, 29) -- float & hook
  end
  if glow_col then
    K.star_mote(c, 40, 8, false, 31, glow_col)
  end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Folding scholar / phoenix fan
local function draw_fan(id, rib, leaf_hi, leaf_mid, leaf_shd, trim, glow_col)
  local c = K.new(48, 48)
  K.fill_poly(c, { { 24, 34 }, { 6, 20 }, { 12, 12 }, { 24, 8 }, { 36, 12 }, { 42, 20 } }, leaf_mid)
  K.fill_poly(c, { { 24, 34 }, { 6, 20 }, { 12, 12 }, { 24, 8 } }, leaf_hi)
  K.fill_poly(c, { { 24, 34 }, { 36, 12 }, { 42, 20 } }, leaf_shd)
  K.bezier_ribbon(c, { 6, 20 }, { 24, 6 }, { 42, 20 }, 1.2, 1.2, trim[1], trim[2], trim[2], 18)
  for a = -58, 58, 19 do
    local rad = math.rad(a - 90)
    K.line(c, 24, 36, 24 + math.cos(rad) * 20, 34 + math.sin(rad) * 20, rib)
  end
  K.ellipse(c, 24, 36, 2.5, 2.5, trim[1]); K.px(c, 24, 36, 0)
  K.bezier_ribbon(c, { 24, 39 }, { 20, 42 }, { 26, 44 }, 1.0, 0.7, trim[1], trim[2], trim[2], 10)
  if glow_col then
    K.star_mote(c, 24, 15, false, 31, glow_col)
    K.star_mote(c, 13, 19, false, 31, glow_col)
  end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Throwing needle fan bundle
local function draw_needles(id, col_hi, col_mid, col_shd, cord, glow_col, count)
  local c = K.new(48, 48)
  local n = count or 3
  for i = 1, n do
    local off = (i - (n + 1) * 0.5) * 6.0
    local tx = 34 + off * 0.7
    local ty = 11 - math.abs(off) * 0.2
    local bx = 14 + off * 0.9
    local by = 37 + math.abs(off) * 0.2
    K.line(c, bx, by, tx, ty, col_mid)
    K.line(c, bx - 1, by - 1, tx - 1, ty - 1, col_hi)
    K.px(c, tx, ty, glow_col or 31, glow_col ~= nil)
    K.ellipse(c, bx, by, 1.8, 1.8, cord[1]); K.px(c, bx, by, cord[2])
  end
  if glow_col then
    K.star_mote(c, 34, 11, false, 31, glow_col)
  end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Headgear / crown / helm / hat
local function draw_crown(id, body, trim, gem, style, glow_col)
  local c = K.new(48, 48)
  if style == "douli" then
    K.fill_poly(c, { { 24, 10 }, { 5, 29 }, { 24, 34 }, { 43, 29 } }, body[2])
    K.fill_poly(c, { { 24, 10 }, { 5, 29 }, { 20, 32 } }, body[1])
    K.fill_poly(c, { { 24, 10 }, { 28, 32 }, { 43, 29 } }, body[3])
    for i = -3, 3 do K.line(c, 24, 10, 24 + i * 5.2, 30, body[3]) end
    K.bezier_ribbon(c, { 5, 29 }, { 24, 35 }, { 43, 29 }, 1.2, 1.2, trim[1], trim[2], trim[2], 18)
  elseif style == "coronet" then
    K.rivet_plate(c, 13, 26, 22, 9, body[1], body[2], body[3], trim[1])
    K.fill_poly(c, { { 15, 26 }, { 19, 13 }, { 24, 21 }, { 29, 12 }, { 33, 26 } }, trim[2])
    K.line(c, 19, 13, 24, 21, trim[1]); K.line(c, 29, 12, 29, 26, trim[1])
    K.line(c, 7, 17, 41, 15, trim[1]) -- hairpin
    K.px(c, 7, 17, 31)
    if gem then K.ellipse(c, 24, 28, 2.5, 2.5, gem, glow_col ~= nil); K.px(c, 23, 27, 31, true) end
  elseif style == "helm" then
    K.dither_ellipse(c, 24, 22, 12.5, 11.5, body[1], body[2], body[3])
    K.fill_poly(c, { { 10, 24 }, { 15, 34 }, { 18, 26 } }, body[3])
    K.fill_poly(c, { { 38, 24 }, { 33, 34 }, { 30, 26 } }, body[3])
    K.rect_bevel(c, 12, 24, 24, 4, trim[1], trim[2], trim[2])
    K.rect(c, 22, 26, 4, 8, trim[1]) -- nose guard
    K.flame_tuft(c, 24, 10, 10, 10, 24, 26, 27, false)
  elseif style == "dragon_crown" or style == "yama_crown" then
    K.rivet_plate(c, 10, 27, 28, 9, body[1], body[2], body[3], trim[1])
    K.fill_poly(c, { { 10, 27 }, { 8, 12 }, { 16, 21 }, { 24, 7 }, { 32, 21 }, { 40, 12 }, { 38, 27 } }, body[2])
    K.line(c, 24, 7, 24, 27, trim[1]); K.line(c, 8, 12, 16, 21, trim[1]); K.line(c, 40, 12, 32, 21, body[3])
    if style == "yama_crown" then
      for _, bx in ipairs({ 13, 18, 30, 35 }) do
        K.px(c, bx, 36, 31); K.px(c, bx, 39, 29); K.px(c, bx, 42, 31)
      end
    end
    if gem then K.ellipse(c, 24, 29, 3.0, 3.0, gem, glow_col ~= nil); K.px(c, 23, 28, 31, true) end
  elseif style == "monk" then
    K.fill_poly(c, { { 12, 26 }, { 16, 14 }, { 24, 10 }, { 32, 14 }, { 36, 26 } }, body[2])
    for _, px in ipairs({ 15, 20, 25, 30 }) do
      K.rect_bevel(c, px, 22, 4, 12, body[1], body[2], body[3])
      K.px(c, px + 1.5, 26, gem or 26)
    end
    K.bezier_ribbon(c, { 12, 24 }, { 24, 21 }, { 36, 24 }, 1.2, 1.0, trim[1], trim[2], trim[2], 14)
  end
  if glow_col then K.star_mote(c, 24, 9, false, 31, glow_col) end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Masks & Veils
local function draw_mask(id, style)
  local c = K.new(48, 48)
  if style == "fox" then
    K.fill_poly(c, { { 12, 18 }, { 14, 6 }, { 21, 14 } }, 31)
    K.fill_poly(c, { { 36, 18 }, { 34, 6 }, { 27, 14 } }, 31)
    K.px(c, 15, 11, 26); K.px(c, 33, 11, 26)
    K.fill_poly(c, { { 11, 18 }, { 24, 14 }, { 37, 18 }, { 33, 33 }, { 24, 41 }, { 15, 33 } }, 31)
    K.fill_poly(c, { { 24, 14 }, { 37, 18 }, { 33, 33 }, { 24, 41 } }, 15)
    K.line(c, 15, 22, 21, 24, 1); K.line(c, 33, 22, 27, 24, 1)
    K.line(c, 16, 27, 20, 30, 26); K.line(c, 32, 27, 28, 30, 26)
    K.ellipse(c, 24, 19, 1.8, 1.8, 26)
    K.ellipse(c, 24, 34, 1.8, 1.4, 25)
  elseif style == "veil" then
    K.fill_poly(c, { { 10, 16 }, { 38, 16 }, { 35, 35 }, { 24, 40 }, { 13, 35 } }, 14)
    K.fill_poly(c, { { 10, 16 }, { 24, 16 }, { 24, 40 }, { 13, 35 } }, 15)
    K.line(c, 10, 16, 38, 16, 30, true)
    K.line(c, 15, 22, 33, 22, 30); K.line(c, 17, 29, 31, 29, 13)
    K.px(c, 24, 25, 31, true)
  elseif style == "thousand" then
    -- Shifting multi-faced jade/gold/crimson sovereign mask
    K.fill_poly(c, { { 11, 16 }, { 24, 9 }, { 37, 16 }, { 35, 34 }, { 24, 42 }, { 13, 34 } }, 19)
    K.fill_poly(c, { { 24, 9 }, { 37, 16 }, { 35, 34 }, { 24, 42 } }, 14)
    K.line(c, 24, 10, 24, 41, 29)
    K.rect(c, 15, 21, 5, 3, 1); K.px(c, 17, 22, 30, true)
    K.rect(c, 28, 21, 5, 3, 1); K.px(c, 30, 22, 26, true)
    K.line(c, 18, 30, 24, 34, 28); K.line(c, 30, 30, 24, 34, 29)
    K.bezier_ribbon(c, { 12, 16 }, { 24, 10 }, { 36, 16 }, 1.2, 1.2, 31, 29, 28, 14)
    K.star_mote(c, 24, 15, false, 31, 30)
  end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Robes & Armor
local function draw_robe(id, body, trim, sash, style, glow_col)
  local c = K.new(48, 48)
  -- Wide sleeves + flared lower skirt
  K.fill_poly(c, { { 14, 10 }, { 34, 10 }, { 42, 23 }, { 35, 26 }, { 32, 19 }, { 36, 41 }, { 12, 41 }, { 16, 19 }, { 13, 26 }, { 6, 23 } }, body[2])
  K.fill_poly(c, { { 14, 10 }, { 24, 10 }, { 24, 41 }, { 12, 41 }, { 16, 19 }, { 13, 26 }, { 6, 23 } }, body[1])
  K.fill_poly(c, { { 29, 10 }, { 34, 10 }, { 42, 23 }, { 35, 26 }, { 32, 19 }, { 36, 41 }, { 29, 41 } }, body[3])
  -- Trim cuffs & hem
  K.line(c, 6, 23, 13, 26, trim[1]); K.line(c, 35, 26, 42, 23, trim[2])
  K.line(c, 12, 40, 36, 40, trim[2])
  if style == "kasaya" then
    K.fill_poly(c, { { 14, 10 }, { 22, 10 }, { 35, 36 }, { 13, 36 } }, 25)
    for gy = 16, 32, 6 do K.line(c, 15, gy, 33, gy, 29) end
    K.line(c, 22, 10, 35, 36, 29)
  elseif style == "armor" or style == "brigandine" then
    K.rivet_plate(c, 16, 12, 16, 15, body[1], body[2], body[3], trim[1])
    for ry = 28, 36, 4 do K.line(c, 14, ry, 34, ry, trim[2]) end
    K.dither_ellipse(c, 12, 15, 5.2, 4.2, trim[1], trim[2], body[3])
    K.dither_ellipse(c, 36, 15, 5.2, 4.2, trim[1], trim[2], body[3])
  elseif style == "scales" then
    for row = 0, 3 do
      for col = 0, 2 do
        K.scale_arc(c, 18 + col * 6 + (row % 2) * 2, 15 + row * 6, 3.0, body[1], body[2], body[3])
      end
    end
  elseif style == "patched" then
    K.rect_bevel(c, 15, 29, 6, 6, 11, 10, 8)
    K.rect_bevel(c, 26, 18, 6, 5, 20, 18, 16)
  else
    -- Crossed hanfu collar
    K.line(c, 18, 10, 26, 22, trim[1]); K.line(c, 30, 10, 24, 19, trim[2])
  end
  -- Waist sash
  K.rect_bevel(c, 15, 24, 18, 4, sash[1], sash[2], sash[3])
  K.px(c, 24, 26, trim[1])
  if glow_col then
    K.star_mote(c, 24, 17, false, 31, glow_col)
    K.star_mote(c, 12, 34, false, 31, glow_col)
  end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Paired bracers / gauntlets
local function draw_bracers(id, body, trim, style, glow_col)
  local c = K.new(48, 48)
  for _, ox in ipairs({ 9, 27 }) do
    K.fill_poly(c, { { ox + 1, 14 }, { ox + 11, 14 }, { ox + 10, 35 }, { ox + 2, 35 } }, body[2])
    K.fill_poly(c, { { ox + 1, 14 }, { ox + 5, 14 }, { ox + 5, 35 }, { ox + 2, 35 } }, body[1])
    K.line(c, ox + 10, 14, ox + 9, 35, body[3])
    K.line(c, ox + 1, 15, ox + 11, 15, trim[1])
    K.line(c, ox + 2, 33, ox + 10, 33, trim[2])
    if style == "wrap" then
      for wy = 19, 29, 4 do K.line(c, ox + 1, wy, ox + 10, wy + 2, trim[1]) end
    elseif style == "spiked" then
      K.fill_poly(c, { { ox + 6, 19 }, { ox + 14, 16 }, { ox + 11, 23 } }, trim[1])
      K.fill_poly(c, { { ox + 6, 26 }, { ox + 14, 24 }, { ox + 11, 30 } }, trim[1])
    elseif style == "claw" then
      K.line(c, ox + 3, 14, ox + 1, 8, 31); K.line(c, ox + 6, 14, ox + 6, 7, 31); K.line(c, ox + 9, 14, ox + 11, 8, 29)
    elseif style == "gauntlet" then
      K.rivet_plate(c, ox + 1, 12, 10, 12, body[1], body[2], body[3], trim[1])
    end
  end
  if glow_col then
    K.star_mote(c, 15, 22, false, 31, glow_col)
    K.star_mote(c, 33, 22, false, 31, glow_col)
  end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Paired greaves / shinwraps / leggings
local function draw_greaves(id, body, trim, style, glow_col)
  local c = K.new(48, 48)
  for _, ox in ipairs({ 10, 26 }) do
    K.fill_poly(c, { { ox + 1, 10 }, { ox + 11, 10 }, { ox + 10, 38 }, { ox + 2, 38 } }, body[2])
    K.fill_poly(c, { { ox + 1, 10 }, { ox + 5, 10 }, { ox + 5, 38 }, { ox + 2, 38 } }, body[1])
    K.line(c, ox + 10, 10, ox + 9, 38, body[3])
    K.rivet_plate(c, ox, 9, 12, 8, trim[1], body[2], body[3], trim[2])
    if style == "wrap" then
      for wy = 19, 35, 4 do K.line(c, ox + 1, wy, ox + 10, wy + 2, trim[1]) end
    elseif style == "scale" then
      for ry = 20, 32, 6 do K.scale_arc(c, ox + 6, ry, 3.0, trim[1], body[2], body[3]) end
    end
  end
  if glow_col then K.star_mote(c, 24, 15, false, 31, glow_col) end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Paired boots / sandals
local function draw_boots(id, body, trim, style, glow_col)
  local c = K.new(48, 48)
  for _, ox in ipairs({ 7, 25 }) do
    if style == "sandal" then
      K.fill_poly(c, { { ox + 1, 31 }, { ox + 15, 31 }, { ox + 14, 37 }, { ox, 37 } }, body[2])
      K.line(c, ox + 1, 31, ox + 15, 31, body[1])
      K.line(c, ox + 4, 31, ox + 8, 25, trim[1]); K.line(c, ox + 11, 31, ox + 8, 25, trim[2])
      K.line(c, ox + 5, 25, ox + 11, 25, trim[1])
    else
      K.fill_poly(c, { { ox + 2, 16 }, { ox + 10, 16 }, { ox + 11, 30 }, { ox + 16, 33 }, { ox + 16, 37 }, { ox + 1, 37 } }, body[2])
      K.fill_poly(c, { { ox + 2, 16 }, { ox + 6, 16 }, { ox + 6, 37 }, { ox + 1, 37 } }, body[1])
      K.line(c, ox + 2, 17, ox + 10, 17, trim[1])
      K.line(c, ox + 1, 36, ox + 16, 36, body[3])
      if style == "feather" then
        K.fill_poly(c, { { ox + 2, 19 }, { ox - 4, 12 }, { ox + 1, 24 } }, trim[1])
        K.line(c, ox - 4, 12, ox + 2, 19, glow_col or 31)
      end
    end
  end
  if glow_col then K.star_mote(c, 24, 24, false, 31, glow_col) end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Belts & sashes
local function draw_belt(id, band, buckle, emblem, glow_col)
  local c = K.new(48, 48)
  K.bezier_ribbon(c, { 6, 20 }, { 24, 14 }, { 42, 20 }, 3.4, 3.4, band[1], band[2], band[3], 22)
  K.bezier_ribbon(c, { 6, 20 }, { 24, 31 }, { 42, 20 }, 3.8, 3.8, band[1], band[2], band[3], 22)
  K.rivet_plate(c, 18, 22, 12, 10, buckle[1], buckle[2], buckle[3], emblem)
  if emblem then K.ellipse(c, 24, 27, 2.2, 2.2, emblem, glow_col ~= nil) end
  K.bezier_ribbon(c, { 21, 32 }, { 18, 39 }, { 14, 42 }, 1.8, 1.0, band[1], band[2], band[3], 12)
  K.bezier_ribbon(c, { 27, 32 }, { 30, 39 }, { 34, 42 }, 1.8, 1.0, band[1], band[2], band[3], 12)
  if glow_col then K.star_mote(c, 24, 27, false, 31, glow_col) end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Jade pendant / prayer beads
local function draw_pendant(id, body, cord, style, glow_col)
  local c = K.new(48, 48)
  if style == "beads" then
    for a = 0, 359, 30 do
      local rad = math.rad(a)
      local bx = 24 + math.cos(rad) * 12
      local by = 24 + math.sin(rad) * 12
      K.dither_ellipse(c, bx, by, 2.6, 2.6, body[1], body[2], body[3])
    end
    K.ellipse(c, 24, 37, 3.2, 3.2, cord[1])
  else
    K.bezier_ribbon(c, { 18, 8 }, { 24, 4 }, { 30, 8 }, 1.1, 1.1, cord[1], cord[2], cord[2], 12)
    K.line(c, 18, 8, 24, 16, cord[2]); K.line(c, 30, 8, 24, 16, cord[1])
    K.dither_ellipse(c, 24, 25, 9.2, 9.2, body[1], body[2], body[3])
    K.ellipse(c, 24, 25, 3.0, 3.0, 0)
    K.erase(c, 24, 25)
    K.bezier_ribbon(c, { 24, 34 }, { 22, 40 }, { 24, 44 }, 1.8, 1.2, cord[1], cord[2], cord[2], 10)
    K.px(c, 22, 42, cord[1]); K.px(c, 26, 42, cord[2])
  end
  if glow_col then K.star_mote(c, 24, 19, false, 31, glow_col) end
  K.save_sprite(c, id, { outline_glow = false })
end

-- Jeweled Ring
local function draw_ring(id, band, gem, glow_col)
  local c = K.new(48, 48)
  -- Thick isometric golden/jade ring band
  K.dither_ellipse(c, 24, 27, 11.5, 9.2, band[1], band[2], band[3])
  K.ellipse(c, 24, 27, 6.8, 5.0, 0)
  K.erase(c, 24, 27)
  -- Re-clear inner ellipse cleanly
  for y = 21, 33 do
    for x = 16, 32 do
      local nx = (x - 24) / 6.8; local ny = (y - 27) / 5.0
      if nx * nx + ny * ny <= 1.0 then K.erase(c, x, y) end
    end
  end
  -- Top setting + jewel
  K.rivet_plate(c, 19, 13, 10, 7, band[1], band[2], band[3], gem[1])
  K.dither_ellipse(c, 24, 15, 4.4, 4.0, gem[1], gem[2], gem[3], glow_col ~= nil)
  K.px(c, 22, 13, 31, true)
  if glow_col then K.star_mote(c, 24, 11, false, 31, glow_col) end
  K.save_sprite(c, id, { outline_glow = false })
end

-- SWORDS (jian)
draw_jian("rusted_jian", 10, 8, 2, { 11, 9 }, { 9, 8 }, nil, nil, { rust = true })
draw_jian("ironwood_jian", 11, 9, 8, { 29, 28 }, { 10, 8 }, { 26, 25, 24 }, nil)
draw_jian("spirit_iron_jian", 31, 14, 5, { 29, 28, 30 }, { 5, 3 }, { 30, 14, 5 }, 30)
draw_jian("azure_cloud_jian", 31, 30, 14, { 31, 29, 22 }, { 6, 4 }, { 31, 30, 14 }, 30, { runes = 31 })
draw_jian("frost_jade_jian", 23, 21, 18, { 22, 18, 30 }, { 19, 16 }, { 23, 20, 17 }, 30, { runes = 31 })
draw_jian("haotian_celestial_jian", 31, 29, 28, { 31, 29, 30 }, { 26, 24 }, { 31, 29, 28 }, 29, { runes = 31, big_star = true })
draw_jian("nine_heavens_immortal_jian", 31, 30, 15, { 31, 29, 30 }, { 29, 24 }, { 31, 30, 14 }, 30, { runes = 29, big_star = true, aura_motes = true })

-- SABERS (dao)
draw_dao("notched_dao", 14, 13, 4, 2, { 10, 8 }, { 9, 8 }, nil, nil, true)
draw_dao("crimson_tiger_dao", 27, 25, 24, 28, { 29, 28 }, { 24, 1 }, { 27, 25, 24 }, 26)
draw_dao("black_wind_blood_dao", 26, 24, 2, 1, { 28, 24 }, { 4, 1 }, { 26, 24, 1 }, 26, true)
draw_dao("asura_cleaver_dao", 27, 25, 24, 3, { 29, 28 }, { 25, 24 }, { 27, 25, 24 }, 26)
draw_dao("demon_sovereign_dao", 15, 5, 2, 1, { 27, 25 }, { 3, 1 }, { 26, 24, 2 }, 26)
draw_dao("nether_shatter_dao", 30, 14, 3, 1, { 30, 14 }, { 2, 1 }, { 30, 14, 4 }, 30)

-- STAFFS, SPEARS, HALBERDS & ROD
draw_polearm("bamboo_beating_staff", "bamboo", { 21, 19, 16 }, { 20, 18, 16 }, { 22, 19 })
draw_polearm("green_jade_dog_staff", "bamboo", { 23, 21, 17 }, { 23, 20, 16 }, { 31, 29 }, 22)
draw_polearm("arhat_zen_staff", "zen", { 11, 9, 8 }, { 31, 29, 28 }, { 29, 28 }, 29)
draw_polearm("constable_iron_spear", "spear", { 11, 9, 8 }, { 31, 14, 4 }, { 27, 25, 24 })
draw_polearm("imperial_dragon_spear", "spear", { 29, 28, 24 }, { 31, 30, 14 }, { 27, 25, 24 }, 29)
draw_polearm("heavy_iron_halberd", "halberd", { 10, 8, 1 }, { 15, 13, 4 }, { 26, 25, 24 })
draw_polearm("marshal_heaven_halberd", "halberd", { 25, 24, 1 }, { 31, 29, 28 }, { 27, 25, 24 }, 29)
draw_polearm("tianbing_star_halberd", "halberd", { 29, 28, 10 }, { 31, 30, 14 }, { 31, 29, 28 }, 30)
draw_polearm("bamboo_fishing_rod", "rod", { 20, 18, 16 }, { 18, 16, 16 }, { 28, 24 })

-- FANS, NEEDLES, THROWING, CLAWS, PROSTHETICS, SWORD BOX
draw_fan("iron_rib_scholar_fan", 2, 31, 15, 13, { 14, 4 })
draw_fan("phoenix_plume_fan", 28, 29, 26, 24, { 31, 29 }, 27)
draw_needles("flying_needle", 31, 14, 5, { 26, 24 }, nil, 3)
draw_needles("starlight_flying_needles", 31, 30, 14, { 29, 28 }, 30, 5)
draw_needles("immortal_sword_pin_needles", 31, 29, 28, { 30, 14 }, 29, 5)
do
  local c = K.new(48, 48)
  K.dither_ellipse(c, 24, 25, 10, 8.5, 15, 13, 8)
  K.line(c, 19, 22, 23, 27, 4); K.px(c, 20, 20, 31)
  K.save_sprite(c, "throwing_stone")
end
do
  local c = K.new(48, 48)
  K.rivet_plate(c, 14, 22, 20, 16, 14, 5, 2, 28)
  for _, cx in ipairs({ 16, 21, 26, 31 }) do
    K.fill_poly(c, { { cx - 1, 22 }, { cx + 1, 9 }, { cx + 3, 22 } }, 15)
    K.px(c, cx + 1, 9, 31)
  end
  K.save_sprite(c, "iron_palm_bracer_claws")
end
do
  local c = K.new(48, 48)
  K.rivet_plate(c, 10, 16, 28, 22, 14, 5, 2, 29)
  K.ellipse(c, 24, 27, 4.5, 4.5, 0)
  K.ellipse(c, 24, 27, 2.8, 2.8, 30, true)
  K.line(c, 12, 18, 17, 11, 29); K.line(c, 36, 18, 31, 11, 28)
  K.star_mote(c, 24, 27, false, 31, 30)
  K.save_sprite(c, "void_behemoth_gauntlets", { outline_glow = false })
end
for _, pr in ipairs({
  { "bronze_auxiliary_arm", { 29, 28, 24 }, 30 },
  { "prosthetic_limb", { 15, 13, 4 }, 28 },
}) do
  local c = K.new(48, 48)
  K.bezier_ribbon(c, { 12, 12 }, { 24, 24 }, { 34, 32 }, 4.2, 3.4, pr[2][1], pr[2][2], pr[2][3], 18)
  K.ellipse(c, 23, 23, 3.6, 3.6, pr[3], pr[3] == 30)
  K.line(c, 34, 32, 40, 29, pr[2][1]); K.line(c, 35, 34, 41, 35, pr[2][2])
  K.save_sprite(c, pr[1], { outline_glow = false })
end
do
  local c = K.new(48, 48)
  K.fill_poly(c, { { 17, 8 }, { 30, 8 }, { 27, 36 }, { 20, 36 } }, 10)
  K.line(c, 18, 9, 21, 35, 11); K.line(c, 17, 16, 29, 16, 18); K.line(c, 18, 24, 28, 24, 28)
  K.ellipse(c, 23.5, 38, 4.0, 2.5, 9)
  K.px(c, 23, 18, 22, true)
  K.save_sprite(c, "spirit_wood_leg")
end
do
  local c = K.new(48, 48)
  K.rect_bevel(c, 13, 10, 22, 30, 11, 10, 8)
  K.rivet_plate(c, 15, 12, 18, 26, 28, 24, 8, 29)
  K.line(c, 21, 6, 21, 12, 30, true); K.line(c, 27, 5, 27, 12, 29, true)
  K.px(c, 21, 5, 31, true); K.px(c, 27, 4, 31, true)
  K.save_sprite(c, "sword_box")
end

-- HEADGEAR & MASKS
draw_crown("bamboo_hat", { 29, 28, 10 }, { 28, 8 }, nil, "douli")
draw_crown("azure_cloud_coronet", { 30, 14, 5 }, { 31, 29 }, 30, "coronet", 30)
draw_crown("celestial_jade_diadem", { 23, 20, 17 }, { 31, 29 }, 30, "coronet", 30)
draw_crown("imperial_black_iron_helm", { 14, 4, 2 }, { 29, 28 }, 26, "helm")
draw_crown("primordial_dragon_crown", { 29, 28, 24 }, { 31, 29 }, 22, "dragon_crown", 29)
draw_crown("vajra_monk_crown", { 29, 28, 24 }, { 31, 28 }, 26, "monk", 29)
draw_crown("yama_nether_crown", { 6, 3, 1 }, { 31, 28 }, 26, "yama_crown", 26)
draw_mask("porcelain_fox_mask", "fox")
draw_mask("silk_face_veil", "veil")
draw_mask("thousand_faces_mask", "thousand")

-- ARMOR & ROBES
draw_robe("padded_robe", { 11, 10, 8 }, { 14, 9 }, { 26, 25, 24 }, "hanfu")
draw_robe("patched_beggar_coat", { 11, 9, 8 }, { 10, 8 }, { 11, 10, 8 }, "patched")
draw_robe("monastic_kasaya_robe", { 29, 28, 24 }, { 26, 24 }, { 29, 28, 24 }, "kasaya")
draw_robe("azure_cloud_dao_robe", { 31, 30, 14 }, { 29, 28 }, { 6, 5, 3 }, "hanfu", 30)
draw_robe("black_wind_scale_coat", { 5, 3, 1 }, { 26, 24 }, { 25, 24, 1 }, "scales")
draw_robe("imperial_brigandine", { 14, 4, 2 }, { 29, 28 }, { 26, 25, 24 }, "brigandine")
draw_robe("empyrean_cloud_armor", { 31, 29, 28 }, { 30, 14 }, { 26, 25, 24 }, "armor", 30)
draw_robe("nether_soul_shroud", { 6, 3, 1 }, { 30, 14 }, { 25, 24, 2 }, "hanfu", 30)

-- BRACERS, GREAVES & BOOTS
draw_bracers("hemp_fist_wraps", { 15, 11, 9 }, { 28, 10 }, "wrap")
draw_bracers("leather_bracers", { 11, 9, 8 }, { 28, 24 }, "normal")
draw_bracers("azure_sword_bracers", { 30, 14, 5 }, { 31, 29 }, "normal", 30)
draw_bracers("black_wind_spike_vambraces", { 5, 3, 1 }, { 15, 24 }, "spiked")
draw_bracers("imperial_iron_vambraces", { 14, 5, 2 }, { 29, 28 }, "gauntlet")
draw_bracers("vajra_copper_gauntlets", { 29, 28, 24 }, { 31, 28 }, "gauntlet", 29)
draw_bracers("dragon_claw_armguards", { 21, 18, 16 }, { 29, 28 }, "claw", 22)
draw_bracers("celestial_gold_vambraces", { 31, 29, 28 }, { 30, 14 }, "gauntlet", 30)

draw_greaves("beggar_straw_shinwraps", { 29, 11, 9 }, { 10, 8 }, "wrap")
draw_greaves("cloth_travel_leggings", { 14, 13, 12 }, { 15, 4 }, "normal")
draw_greaves("imperial_steel_greaves", { 15, 5, 3 }, { 29, 28 }, "normal")
draw_greaves("vajra_bronze_greaves", { 29, 28, 24 }, { 31, 28 }, "normal", 29)
draw_greaves("qilin_scale_greaves", { 21, 18, 16 }, { 29, 28 }, "scale", 22)

draw_boots("straw_sandals", { 29, 11, 9 }, { 28, 8 }, "sandal")
draw_boots("beggar_wind_sandals", { 21, 18, 16 }, { 29, 10 }, "sandal", 22)
draw_boots("cloud_step_boots", { 31, 30, 14 }, { 29, 28 }, "normal", 30)
draw_boots("black_wind_raider_boots", { 5, 3, 1 }, { 26, 24 }, "normal")
draw_boots("astral_roc_feather_boots", { 6, 4, 2 }, { 30, 29 }, "feather", 30)
draw_boots("nine_heavens_tread_boots", { 31, 29, 28 }, { 30, 14 }, "feather", 30)

-- BELTS, SASHES, PENDANTS & RINGS
draw_belt("hemp_rope_sash", { 11, 10, 8 }, { 28, 9, 8 }, nil)
draw_belt("vajra_prayer_sash", { 27, 25, 24 }, { 31, 29, 28 }, 29, 29)
draw_belt("black_wind_skull_belt", { 5, 3, 1 }, { 31, 15, 13 }, 1)
draw_belt("imperial_tiger_tally_belt", { 26, 25, 24 }, { 31, 29, 28 }, 29)
draw_belt("haotian_jade_seal_sash", { 31, 30, 14 }, { 23, 20, 17 }, 31, 30)
draw_belt("yama_karma_mirror_belt", { 5, 3, 1 }, { 31, 29, 28 }, 26, 26)

draw_pendant("jade_clarity_pendant", { 23, 20, 17 }, { 27, 25 }, "jade", 22)
draw_pendant("dragon_pearl_waist_jade", { 31, 22, 18 }, { 29, 28 }, "jade", 30)
draw_pendant("tribulation_ward_jade", { 31, 30, 14 }, { 29, 28 }, "jade", 30)
draw_pendant("bodhi_prayer_beads", { 29, 28, 24 }, { 26, 24 }, "beads")

draw_ring("copper_ward_ring", { 29, 28, 24 }, { 20, 18, 16 })
draw_ring("jade_storage_ring", { 23, 20, 17 }, { 31, 30, 14 }, 30)
draw_ring("cosmos_storage_ring", { 14, 5, 3 }, { 31, 30, 5 }, 30)
draw_ring("blood_jade_signet", { 27, 25, 24 }, { 31, 26, 24 }, 26)
draw_ring("ancient_soul_ring", { 14, 5, 3 }, { 23, 30, 18 }, 30)
draw_ring("nether_bone_ring", { 31, 15, 13 }, { 27, 25, 1 }, 26)
draw_ring("sword_heart_jade_ring", { 23, 20, 17 }, { 31, 30, 14 }, 30)
draw_ring("thunder_marrow_ring", { 31, 29, 28 }, { 31, 30, 14 }, 30)
draw_ring("spirit_gathering_band", { 22, 19, 16 }, { 31, 29, 28 }, 22)
draw_ring("primordial_dragon_band", { 31, 29, 28 }, { 23, 20, 17 }, 29)
draw_ring("empyrean_dao_sovereign_ring", { 31, 29, 28 }, { 31, 30, 14 }, 30)

print("BUILT ALL GEAR ITEM SPRITES.")
