-- Phase 4 (v0.5.30): 3 handcrafted 48x48 sprites for En-Chou, Face & Weijunzi.
-- Exports directly to mods/core/sprites/ via draw_kit K.save_sprite:
--   1. token_life_debt.png   (Celadon-jade octagonal gratitude tally w/ golden En emblem & crimson tassel)
--   2. token_blood_feud.png  (Cracked obsidian-iron vengeance plaque w/ cinnabar blood-oath slash)
--   3. mask_weijunzi.png     (Split gentleman-hypocrite mask: ivory-jade serene left / obsidian-crimson fanged right)

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

-- 1. token_life_debt (48x48 celadon-jade octagonal En gratitude tally)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 10, 2.2, 1)

  -- Top crimson silk hanging cord loop
  K.line(c, 21, 9, 24, 4, 25)
  K.line(c, 27, 9, 24, 4, 25)
  K.px(c, 24, 4, 26)
  K.px(c, 23, 5, 26)
  K.px(c, 25, 5, 26)
  -- Gold suspension bead above plaque
  K.rect(c, 22, 8, 5, 3, 28)
  K.rect(c, 23, 8, 3, 1, 29, true)

  -- Octagonal celadon-jade body (y = 11..33, x = 14..34)
  for y = 11, 33 do
    local inset = 0
    if y <= 14 then inset = 15 - y
    elseif y >= 30 then inset = y - 29 end
    for x = 14 + inset, 34 - inset do
      local is_edge = (x == 14 + inset or x == 34 - inset or y == 11 or y == 33)
      local is_inner = (x == 16 + inset or x == 32 - inset or y == 13 or y == 31)
      local col = 20
      if is_edge then
        col = 18
      elseif y < 18 and x < 23 then
        col = 30
      elseif x < 24 then
        col = 21
      else
        col = 19
      end
      if is_inner and not is_edge then
        col = 28
      end
      K.px(c, x, y, col)
    end
  end

  -- Carved inner recess shadow & stylized golden "En" gratitude seal strokes
  for y = 16, 28 do
    K.px(c, 19, y, 17)
    K.px(c, 29, y, 17)
  end
  -- Top bar & center strokes of stylized crest
  K.rect(c, 21, 17, 7, 2, 29)
  K.rect(c, 23, 19, 3, 3, 28)
  K.line(c, 21, 22, 27, 22, 29)
  -- Heart crescent below crest
  K.px(c, 20, 26, 28)
  K.rect(c, 21, 27, 7, 1, 29)
  K.px(c, 24, 26, 29, true)
  K.px(c, 28, 26, 28)
  -- Crisp corner glint pixels only (never a solid glow blob over body)
  K.px(c, 17, 14, 31, true)
  K.px(c, 31, 14, 30, true)

  -- Lower knotted gold bead & flowing crimson silk tassel
  K.rect(c, 22, 34, 5, 2, 28)
  K.px(c, 24, 34, 29, true)
  for _, dx in ipairs({ -3, -2, -1, 0, 1, 2, 3 }) do
    local tx = 24 + dx
    local sway = (dx < 0) and -1 or ((dx > 0) and 1 or 0)
    local tlen = 42 - math.abs(dx)
    for y = 36, tlen do
      local sx = tx + ((y >= 40) and sway or 0)
      local col = (dx % 2 == 0) and 25 or 26
      if y == 36 then col = 27 end
      K.px(c, sx, y, col)
    end
  end

  K.save_sprite(c, "token_life_debt", { no_outline = false })
end

-- 2. token_blood_feud (48x48 cracked obsidian-iron Chou vengeance plaque)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 11, 2.3, 1)

  -- Dark iron suspension ring at top
  K.ellipse(c, 24, 7, 4, 3, 5)
  K.ellipse(c, 24, 7, 2, 1.5, 0)
  K.px(c, 22, 5, 16)

  -- Heavy iron notched rectangular plaque (y = 10..37, x = 13..35)
  for y = 10, 37 do
    for x = 13, 35 do
      -- Notched top-right corner battle chip
      if x >= 31 and y <= 14 and (x - y >= 18) then
        goto cont
      end
      -- Jagged bottom-left chip
      if x <= 16 and y >= 33 and (y - x >= 19) then
        goto cont
      end
      local border = (x == 13 or x == 35 or y == 10 or y == 37)
      local col = 3
      if border then
        col = 5
      elseif x < 20 and y < 22 then
        col = 4
      elseif x > 29 or y > 32 then
        col = 2
      end
      -- Rivets in corners
      if (x == 16 and y == 13) or (x == 16 and y == 31) or (x == 32 and y == 34) then
        col = 16
      end
      K.px(c, x, y, col)
      ::cont::
    end
  end

  -- Sharp forged iron rim highlight on left edge
  for y = 12, 31 do
    K.px(c, 14, y, 6)
  end

  -- Diagonal cinnabar blood-oath lacquer slash across the iron face
  for i = 0, 18 do
    local sx = 16 + i
    local sy = 15 + math.floor(i * 1.0)
    K.px(c, sx, sy, 25)
    K.px(c, sx + 1, sy, 26)
    K.px(c, sx, sy + 1, 24)
    if i == 5 or i == 11 or i == 16 then
      K.px(c, sx + 1, sy - 1, 27, true)
    end
  end
  -- Dark hairline crack branching from the slash
  K.line(c, 25, 24, 32, 18, 1)
  K.line(c, 21, 20, 16, 26, 1)
  -- Drip of crimson lacquer near bottom edge
  K.line(c, 32, 32, 32, 36, 25)
  K.px(c, 32, 36, 26)

  -- Dark iron chain stub dangling below
  K.ellipse(c, 24, 40, 2.5, 2.2, 5)
  K.px(c, 23, 39, 16)
  K.px(c, 24, 40, 0)

  K.save_sprite(c, "token_blood_feud", { no_outline = false })
end

-- 3. mask_weijunzi (48x48 split gentleman-hypocrite Jianghu opera mask)
do
  local c = K.new(48, 48)
  K.ellipse(c, 24, 43, 12, 2.4, 1)

  -- Oval opera mask silhouette split down x = 24
  for y = 7, 39 do
    local ny = (y - 23.0) / 16.0
    local half_w = 14.5 * math.sqrt(math.max(0.0, 1.0 - ny * ny))
    if y > 28 then
      half_w = half_w * (1.0 - (y - 28) * 0.018)
    end
    local x0 = math.floor(24 - half_w + 0.5)
    local x1 = math.floor(24 + half_w + 0.5)
    for x = x0, x1 do
      if x < 24 then
        -- Left half: serene polished ivory-jade gentleman mask
        local col = 31
        if x <= x0 + 1 or y >= 37 then
          col = 22
        elseif x < 17 and y < 22 then
          col = 31
        elseif x >= 22 then
          col = 29
        end
        K.px(c, x, y, col)
      elseif x > 24 then
        -- Right half: shadowed obsidian-crimson demon visage
        local col = 2
        if x >= x1 - 1 or y >= 37 then
          col = 1
        elseif x >= 27 and x <= 32 and y >= 15 and y <= 28 then
          col = 24
        elseif y < 14 and x < 31 then
          col = 4
        end
        K.px(c, x, y, col)
      end
    end
  end

  -- Left half features: golden serene curved eyebrow, calm slit eye, faint smile, rosy blush
  K.line(c, 13, 16, 20, 14, 28)
  K.line(c, 14, 19, 20, 19, 2)
  K.px(c, 16, 20, 1)
  K.px(c, 18, 20, 1)
  K.ellipse(c, 15, 25, 2.2, 1.2, 26)
  K.line(c, 17, 31, 22, 30, 2)
  K.px(c, 16, 30, 2)

  -- Right half features: arched jagged crimson brow, glowing ember slit eye, bared fangs
  K.line(c, 27, 13, 35, 16, 26)
  K.line(c, 27, 19, 34, 17, 1)
  K.rect(c, 29, 18, 3, 2, 26, true)
  K.px(c, 30, 18, 29, true)
  -- Snarling half-mouth with two ivory fangs
  K.line(c, 26, 30, 32, 33, 1)
  K.rect(c, 26, 31, 5, 2, 24)
  K.px(c, 27, 31, 31)
  K.px(c, 30, 32, 31)

  -- Sharp golden lightning-fissure dividing the two faces cleanly
  for y = 7, 39 do
    local j = ((y == 14 or y == 15 or y == 25 or y == 26) and 1 or ((y == 32) and -1 or 0))
    K.px(c, 24 + j, y, 28)
    if y == 11 or y == 22 or y == 34 then
      K.px(c, 24 + j, y, 29, true)
    end
  end

  -- Small golden forehead crown pin on the split crest
  K.rect(c, 21, 9, 6, 3, 28)
  K.px(c, 23, 10, 29, true)
  K.px(c, 24, 10, 26, true)

  K.save_sprite(c, "mask_weijunzi", { no_outline = false })
end
