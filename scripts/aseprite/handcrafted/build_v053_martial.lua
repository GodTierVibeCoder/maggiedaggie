-- Phase 1 (v0.5.30): 4 handcrafted 48x48 orbiting Natal Flying Sword sprites (Jian)
-- using Xianlu's 32-color indexed reference palette.
-- Diagonal hovering blade pointing up-right with ornate crossguard, pommel, flowing silk
-- tassel, and subtle glowing qi edge accents.

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

local function draw_flying_sword(name, cfg)
  local c = K.new(48, 48)

  -- Diagonal qi aura mist behind blade (glow layer for crisp luminous halo)
  for i = 0, 14 do
    local bx = 17 + i * 1.45
    local by = 31 - i * 1.45
    K.px(c, bx - 1, by - 1, cfg.glow_dim, true)
    K.px(c, bx + 1, by + 1, cfg.glow_dim, true)
  end

  -- Flowing silk tassel curving down-left from pommel
  local tassel_pts = {
    { 11, 37 }, { 9, 38 }, { 8, 40 }, { 9, 42 }, { 11, 43 },
  }
  for idx, pt in ipairs(tassel_pts) do
    local col = (idx <= 2) and cfg.tassel_hi or cfg.tassel_lo
    K.px(c, pt[1], pt[2], col)
    K.px(c, pt[1] + 1, pt[2], cfg.tassel_lo)
  end
  K.px(c, 12, 43, cfg.tassel_lo)
  K.px(c, 10, 44, cfg.tassel_lo)
  K.px(c, 8, 41, cfg.tassel_hi)

  -- Handle / grip wrapped in dark cord with pale wrap ticks
  K.thick_line(c, 12, 36, 17, 31, 1.35, cfg.grip_dark)
  for i = 0, 2 do
    local gx = 13 + i * 1.7
    local gy = 35 - i * 1.7
    K.px(c, gx, gy, cfg.grip_hi)
  end

  -- Ornate pommel jewel
  K.ellipse(c, 11, 37, 2.0, 2.0, cfg.guard_mid)
  K.px(c, 10, 36, cfg.guard_hi)
  K.px(c, 11, 37, cfg.gem, true)

  -- Double-winged Jian crossguard (perpendicular to blade diagonal)
  K.thick_line(c, 14, 27, 21, 34, 1.25, cfg.guard_dark)
  K.line(c, 14, 27, 20, 33, cfg.guard_mid)
  K.line(c, 15, 28, 19, 32, cfg.guard_hi)
  K.px(c, 13, 26, cfg.guard_hi)
  K.px(c, 22, 35, cfg.guard_mid)
  -- Central guard jewel
  K.px(c, 17, 30, cfg.gem, true)
  K.px(c, 18, 30, cfg.guard_hi)

  -- Tapered double-edged Jian blade pointing up-right from (18, 30) to (39, 9)
  local steps = 48
  for s = 0, steps do
    local t = s / steps
    local cx = 18.5 + t * 20.5
    local cy = 29.5 - t * 20.5
    local half_w
    if t < 0.72 then
      half_w = 2.6 - t * 0.55
    else
      half_w = 2.2 * (1.0 - (t - 0.72) / 0.28)
    end
    local iw = math.ceil(half_w)
    for o = -iw, iw do
      local px = cx + o * 0.707
      local py = cy + o * 0.707
      local abs_o = math.abs(o)
      if abs_o <= half_w then
        local col
        if abs_o < 0.6 then
          col = cfg.blade_ridge
        elseif o < 0 then
          col = (abs_o > half_w - 0.9) and cfg.blade_edge_hi or cfg.blade_light
        else
          col = (abs_o > half_w - 0.9) and cfg.blade_dark or cfg.blade_mid
        end
        K.px(c, px, py, col)
      end
    end
    -- Luminous tip sparkle on glow layer
    if t > 0.86 then
      K.px(c, cx, cy, 31, true)
    end
  end

  -- Crisp blade glint ticks & tip cross-sparkle
  K.px(c, 25, 22, 31, true)
  K.px(c, 26, 21, cfg.blade_edge_hi, true)
  K.px(c, 33, 14, 31, true)
  K.px(c, 39, 9, 31, true)
  K.px(c, 39, 7, cfg.gem, true)
  K.px(c, 41, 9, cfg.gem, true)
  K.px(c, 38, 9, 31, true)
  K.px(c, 39, 10, 31, true)

  -- Subtle drifting qi motes around the hovering sword
  K.px(c, 21, 18, cfg.gem, true)
  K.px(c, 33, 25, cfg.glow_dim, true)
  K.px(c, 28, 12, cfg.glow_dim, true)

  K.save_sprite(c, name, { no_outline = false })
end

-- 1. Jade (default righteous/bamboo/jade flying sword)
draw_flying_sword("orbit_sword_jade", {
  blade_dark = 16,
  blade_mid = 18,
  blade_light = 20,
  blade_ridge = 23,
  blade_edge_hi = 22,
  guard_dark = 10,
  guard_mid = 28,
  guard_hi = 29,
  grip_dark = 2,
  grip_hi = 14,
  tassel_hi = 27,
  tassel_lo = 25,
  gem = 30,
  glow_dim = 20,
})

-- 2. Gold (heaven/immortal/thunder flying sword)
draw_flying_sword("orbit_sword_gold", {
  blade_dark = 10,
  blade_mid = 28,
  blade_light = 29,
  blade_ridge = 31,
  blade_edge_hi = 31,
  guard_dark = 8,
  guard_mid = 28,
  guard_hi = 29,
  grip_dark = 1,
  grip_hi = 15,
  tassel_hi = 26,
  tassel_lo = 24,
  gem = 31,
  glow_dim = 29,
})

-- 3. Crimson (fire/blood/demonic flying sword)
draw_flying_sword("orbit_sword_crimson", {
  blade_dark = 24,
  blade_mid = 25,
  blade_light = 26,
  blade_ridge = 28,
  blade_edge_hi = 27,
  guard_dark = 2,
  guard_mid = 10,
  guard_hi = 28,
  grip_dark = 1,
  grip_hi = 24,
  tassel_hi = 28,
  tassel_lo = 25,
  gem = 29,
  glow_dim = 26,
})

-- 4. Azure (frost/water/cloud/azure flying sword)
draw_flying_sword("orbit_sword_azure", {
  blade_dark = 4,
  blade_mid = 6,
  blade_light = 15,
  blade_ridge = 31,
  blade_edge_hi = 30,
  guard_dark = 3,
  guard_mid = 14,
  guard_hi = 30,
  grip_dark = 1,
  grip_hi = 13,
  tassel_hi = 30,
  tassel_lo = 14,
  gem = 30,
  glow_dim = 30,
})
