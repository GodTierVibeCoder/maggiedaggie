"""Generate V5.30 Gear Overhaul 48x48 pixel-art sprites for all 65 new weapons,
helmets, robes/armors, bracers, greaves, boots, waist pendants/sashes, rings, and uniques.

Uses `SlotCanvas` from `generate_v3_1_art.py` and the exact 32-color `reference` palette
from `mods/core/palettes.toml`. Run:
    python scripts/generate_gear_overhaul_art.py
    cargo run -p sprite_tool
"""

from __future__ import annotations

from pathlib import Path
from generate_v3_1_art import SPRITES_DIR, SlotCanvas


def save_sprite(key: str, canvas: SlotCanvas) -> None:
    canvas.outline(0)
    out = SPRITES_DIR / f"{key}.txt"
    out.write_text(canvas.to_txt(f"v5.30 gear {key}"), encoding="utf-8")


# --- Builders (48x48, crisp slot-0 ink outline, rich 32-color palette ramps) ---

def draw_jian(b_dark: int, b_mid: int, b_hi: int, guard: int, grip: int, tassel: int, aura: int | None = None, wide: bool = False) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    # Pommel + grip bottom-left
    c.disc(9, 39, 2.5, 2.5, guard)
    c.set(9, 38, 31)
    # Flowing tassel
    c.line(8, 41, 13, 44, tassel)
    c.line(10, 42, 15, 44, tassel)
    # Wrapped hilt
    for i in range(6):
        c.disc(11 + i, 37 - i, 1.4, 1.4, grip if i % 2 == 0 else 2)
    # Ornate crossguard
    c.line(12, 27, 21, 36, guard)
    c.line(13, 27, 22, 36, guard)
    c.set(17, 31, 31)
    # Double-edged straight blade to top-right
    w = 2.6 if wide else 2.0
    for i in range(25):
        x = 17 + i
        y = 31 - i
        if x > 42 or y < 6:
            break
        c.disc(x, y, w, w, b_dark)
        c.disc(x, y, w - 0.7, w - 0.7, b_mid)
        c.set(x - 1, y - 1, b_hi)
        if i % 4 == 0 and aura is not None:
            c.set(x + 2, y + 2, aura)
            c.set(x - 2, y - 2, aura)
    # Keen tip
    c.line(39, 9, 43, 5, b_hi)
    c.set(43, 5, 31)
    return c


def draw_dao(b_dark: int, b_mid: int, b_hi: int, guard: int, grip: int, tassel: int, notches: bool = False, glow: int | None = None) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    # Heavy pommel ring
    c.disc(9, 39, 2.5, 2.5, guard)
    c.set(9, 39, 0)
    c.line(6, 40, 4, 44, tassel)
    # Hilt
    for i in range(6):
        c.disc(11 + i, 37 - i, 1.6, 1.6, grip)
    # Round handguard
    c.disc(17, 31, 3.2, 2.2, guard)
    c.set(17, 30, 31)
    # Broad curved single-edged saber blade
    for i in range(24):
        x = 17 + i
        y = 30 - i
        thick = 2.0 + (i / 10.0)
        if i > 18:
            thick = max(1.0, thick - (i - 18) * 0.7)
        c.disc(x + (1 if i > 10 else 0), y - (1 if i > 14 else 0), thick, thick * 0.85, b_dark)
        c.disc(x + (1 if i > 10 else 0), y - (1 if i > 14 else 0), max(0.8, thick - 0.9), max(0.8, thick - 1.1), b_mid)
        c.set(x - 1, y - 1, b_hi)
        if glow is not None and i in (7, 13, 18):
            c.set(x + 2, y + 1, glow)
    if notches:
        c.set(27, 19, None)
        c.set(34, 12, None)
    return c


def draw_spear(head_d: int, head_m: int, head_h: int, shaft: int, collar: int, tassel: int, halberd: bool = False) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    # Long diagonal shaft
    c.line(7, 41, 34, 14, shaft)
    c.line(8, 41, 35, 14, shaft)
    # Buttcap
    c.disc(7, 41, 2.0, 2.0, collar)
    # Collar & tassel
    c.disc(32, 16, 2.4, 2.4, collar)
    c.line(30, 18, 28, 24, tassel)
    c.line(31, 18, 26, 23, tassel)
    # Spear tip
    for i in range(12):
        x = 32 + i
        y = 16 - i
        rad = 2.6 - i * 0.18
        c.disc(x, y, max(0.7, rad), max(0.7, rad), head_d)
        c.set(x, y, head_m)
        c.set(x - 1, y - 1, head_h)
    c.set(43, 5, 31)
    if halberd:
        # Crescent side blade
        c.disc(37, 19, 3.8, 2.2, head_d)
        c.disc(37, 19, 2.8, 1.3, head_m)
        c.line(34, 19, 41, 18, head_h)
    return c


def draw_gauntlet(dark: int, mid: int, hi: int, trim: int, wraps: bool = False, claws: bool = False) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    # Forearm cuff
    c.rect(14, 27, 20, 11, dark)
    c.rect(16, 28, 16, 9, mid)
    c.rect(14, 34, 20, 3, trim)
    # Fist / knuckle block
    c.disc(24, 20, 11, 8, dark)
    c.disc(24, 19, 9.5, 6.5, mid)
    # Knuckle ridge plates
    for kx in (17, 22, 27, 31):
        c.disc(kx, 15, 2.2, 2.0, trim if not wraps else hi)
        c.set(kx, 14, hi)
    if wraps:
        for wy in range(18, 36, 4):
            c.line(15, wy, 32, wy + 2, hi)
    if claws:
        for kx in (16, 22, 28, 33):
            c.line(kx, 13, kx + (1 if kx > 24 else -1), 7, 31)
            c.line(kx, 13, kx, 8, hi)
    c.set(24, 22, hi)
    return c


def draw_staff(s_dark: int, s_mid: int, s_hi: int, cap: int, gem: int | None = None, rings: bool = False) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    # Tall slightly diagonal shaft
    c.line(10, 41, 35, 11, s_dark)
    c.line(11, 41, 36, 11, s_mid)
    c.line(12, 40, 37, 10, s_dark)
    c.disc(10, 41, 2.2, 2.2, cap)
    # Nodes / bands along shaft
    for t in (16, 23, 30):
        c.disc(t, 44 - t, 2.2, 1.5, cap)
    # Finial
    c.disc(37, 10, 4.0, 4.0, cap)
    if gem is not None:
        c.disc(37, 10, 2.2, 2.2, gem)
        c.set(36, 9, 31)
    if rings:
        for ox, oy in ((-4, 3), (4, 3), (-3, -3)):
            c.disc(37 + ox, 10 + oy, 2.2, 2.2, cap)
            c.set(37 + ox, 10 + oy, 0)
    c.set(35, 8, s_hi)
    return c


def draw_fan(rib: int, cloth_d: int, cloth_m: int, cloth_h: int, accent: int) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    pivot_x, pivot_y = 24, 37
    # Semicircular fan canopy
    for y in range(10, 35):
        for x in range(6, 43):
            dx = x - pivot_x
            dy = y - pivot_y
            dist2 = dx * dx + dy * dy
            if 100 <= dist2 <= 650 and dy <= -abs(dx) * 0.42:
                tone = cloth_h if dist2 > 500 else (cloth_m if dist2 > 260 else cloth_d)
                c.set(x, y, tone)
    # Ribs radiating from pivot
    for tx in (9, 15, 21, 27, 33, 39):
        c.line(pivot_x, pivot_y, tx, 14 if tx in (21, 27) else (18 if tx in (15, 33) else 25), rib)
    # Accent emblem arc
    c.disc(24, 21, 5.0, 3.0, accent)
    c.set(24, 20, 31)
    c.disc(pivot_x, pivot_y, 2.5, 2.5, rib)
    return c


def draw_needles(dark: int, mid: int, hi: int, pouch: int, trim: int) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    # Sleeve wrap pouch
    c.rect(10, 26, 20, 14, pouch)
    c.rect(10, 26, 20, 3, trim)
    c.rect(10, 37, 20, 3, trim)
    # Fanned cluster of gleaming needles
    for i, (x0, y0, x1, y1) in enumerate([
        (18, 28, 34, 8),
        (22, 30, 40, 11),
        (25, 33, 43, 18),
        (14, 27, 27, 7),
        (20, 32, 38, 15),
    ]):
        c.line(x0, y0, x1, y1, dark)
        c.line(x0, y0 - 1, x1, y1 - 1, mid if i % 2 == 0 else hi)
        c.set(x1, y1, 31)
    return c


def draw_helm(dark: int, mid: int, hi: int, trim: int, gem: int, crown: bool = False, horns: bool = False) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    if horns:
        c.line(13, 17, 6, 7, trim)
        c.line(14, 17, 8, 8, hi)
        c.line(35, 17, 42, 7, trim)
        c.line(34, 17, 40, 8, hi)
    if crown:
        c.disc(24, 26, 13, 7, dark)
        c.rect(12, 23, 24, 8, mid)
        for px in (15, 24, 33):
            ph = 11 if px == 24 else 15
            c.line(px, 24, px, ph, trim)
            c.line(px - 2, 24, px, ph, hi)
            c.line(px + 2, 24, px, ph, trim)
        c.rect(11, 29, 26, 4, trim)
        c.disc(24, 23, 3.0, 3.0, gem)
        c.set(23, 22, 31)
    else:
        c.disc(24, 24, 13, 11, dark)
        c.disc(24, 22, 11, 9, mid)
        c.rect(11, 26, 26, 5, trim)
        c.line(24, 12, 24, 27, trim)
        c.disc(24, 20, 2.5, 2.5, gem)
        c.set(23, 19, 31)
        # Cheek/neck guards
        c.rect(10, 29, 5, 9, dark)
        c.rect(33, 29, 5, 9, dark)
        c.rect(12, 29, 2, 8, mid)
        c.rect(34, 29, 2, 8, mid)
        c.set(18, 17, hi)
    return c


def draw_robe(dark: int, mid: int, hi: int, trim: int, belt: int, buckle: int, armor_plates: bool = False) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    # Sleeves & torso silhouette matching `padded_robe.png`
    c.rect(12, 12, 24, 28, dark)
    c.rect(6, 15, 8, 12, dark)
    c.rect(34, 15, 8, 12, dark)
    c.rect(14, 14, 20, 24, mid)
    c.rect(8, 17, 6, 8, mid)
    c.rect(34, 17, 6, 8, mid)
    # Collar lapel V
    c.line(17, 12, 24, 24, trim)
    c.line(31, 12, 24, 24, trim)
    c.line(18, 12, 24, 22, hi)
    c.line(30, 12, 24, 22, hi)
    if armor_plates:
        for py in (17, 22, 31, 35):
            c.rect(14, py, 20, 2, dark)
            c.rect(15, py - 1, 18, 1, hi)
        # Pauldrons
        c.disc(11, 16, 4.5, 3.5, trim)
        c.disc(37, 16, 4.5, 3.5, trim)
        c.set(10, 15, 31)
        c.set(36, 15, 31)
    # Waist sash & buckle
    c.rect(12, 26, 24, 4, belt)
    c.rect(21, 25, 6, 6, buckle)
    c.set(22, 26, 31)
    # Hem trim
    c.rect(12, 38, 24, 2, trim)
    return c


def draw_bracers(dark: int, mid: int, hi: int, trim: int, spikes: bool = False) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    for ox in (10, 27):
        c.rect(ox, 13, 11, 22, dark)
        c.rect(ox + 2, 15, 7, 18, mid)
        c.rect(ox, 14, 11, 3, trim)
        c.rect(ox, 31, 11, 3, trim)
        c.rect(ox + 2, 22, 7, 2, hi)
        if spikes:
            side = ox - 3 if ox < 20 else ox + 11
            c.line(side, 18, side + (-2 if ox < 20 else 2), 16, 31)
            c.line(side, 26, side + (-2 if ox < 20 else 2), 24, 31)
    return c


def draw_greaves(dark: int, mid: int, hi: int, trim: int) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    for ox in (11, 26):
        c.rect(ox, 9, 11, 28, dark)
        c.rect(ox + 2, 11, 7, 24, mid)
        c.disc(ox + 5.5, 16, 5.2, 4.0, trim)
        c.set(ox + 4, 15, 31)
        c.rect(ox, 27, 11, 3, trim)
        c.line(ox + 3, 20, ox + 3, 34, hi)
    return c


def draw_boots(dark: int, mid: int, hi: int, trim: int, wings: bool = False) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    for ox, toe in ((9, 0), (25, 1)):
        # Boot shaft
        c.rect(ox + 1, 15, 10, 18, dark)
        c.rect(ox + 3, 17, 6, 15, mid)
        c.rect(ox + 1, 15, 10, 3, trim)
        # Toe foot
        tx = ox + (3 if toe == 1 else -2)
        c.rect(tx, 31, 13, 6, dark)
        c.rect(tx + 2, 32, 9, 4, mid)
        c.rect(tx, 36, 13, 2, trim)
        c.set(ox + 4, 20, hi)
        if wings:
            wx = ox - 3 if toe == 0 else ox + 12
            c.line(wx, 18, wx + (-4 if toe == 0 else 4), 12, 31)
            c.line(wx, 21, wx + (-3 if toe == 0 else 3), 17, hi)
    return c


def draw_waist_pendant(dark: int, mid: int, hi: int, cord: int, tassel: int, seal: bool = False) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    # Waist sash band top
    c.rect(7, 10, 34, 6, cord)
    c.rect(7, 10, 34, 2, hi)
    # Hanging knot & cord
    c.disc(24, 17, 3.0, 2.5, cord)
    c.line(24, 19, 24, 23, cord)
    if seal:
        # Imperial square/octagon seal plate
        c.rect(15, 22, 18, 13, dark)
        c.rect(17, 24, 14, 9, mid)
        c.rect(20, 26, 8, 5, hi)
        c.set(24, 28, 31)
    else:
        # Carved jade Bi disc pendant
        c.disc(24, 29, 9.0, 9.0, dark)
        c.disc(24, 29, 7.2, 7.2, mid)
        c.disc(24, 29, 2.6, 2.6, 0)
        c.set(20, 24, hi)
        c.set(21, 23, 31)
    # Hanging tassel
    c.line(24, 38, 24, 44, tassel)
    c.line(22, 39, 21, 44, tassel)
    c.line(26, 39, 27, 44, tassel)
    return c


def draw_ring(dark: int, mid: int, hi: int, gem: int, glow: int | None = None) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    # Circular band matching jade_storage_ring silhouette, jeweled crown
    c.disc(24, 27, 12.0, 10.5, dark)
    c.disc(24, 26, 10.5, 9.0, mid)
    c.disc(24, 27, 6.5, 5.5, 0)
    c.line(15, 24, 18, 19, hi)
    c.line(33, 24, 30, 19, hi)
    # Mounted gemstone setting
    c.disc(24, 16, 5.0, 4.5, dark)
    c.disc(24, 15, 3.8, 3.4, gem)
    c.set(23, 14, 31)
    if glow is not None:
        c.set(17, 14, glow)
        c.set(31, 14, glow)
        c.set(24, 8, glow)
    return c


def main() -> None:
    specs: dict[str, SlotCanvas] = {
        # Jian (6)
        "ironwood_jian": draw_jian(8, 10, 11, 28, 9, 26),
        "azure_cloud_jian": draw_jian(17, 20, 30, 29, 4, 26, aura=30),
        "frost_jade_jian": draw_jian(16, 20, 23, 30, 2, 30, aura=23),
        "starfall_heaven_jian": draw_jian(5, 15, 31, 29, 3, 27, aura=31, wide=True),
        "nine_heavens_immortal_jian": draw_jian(19, 30, 31, 29, 24, 29, aura=30, wide=True),
        "haotian_celestial_jian": draw_jian(28, 29, 31, 29, 24, 27, aura=29, wide=True),
        # Dao (5)
        "black_wind_blood_dao": draw_dao(24, 26, 27, 28, 2, 26, notches=True, glow=27),
        "crimson_tiger_dao": draw_dao(24, 26, 28, 29, 3, 27, glow=29),
        "asura_cleaver_dao": draw_dao(24, 25, 27, 29, 1, 26, notches=True, glow=27),
        "nether_shatter_dao": draw_dao(3, 6, 30, 28, 1, 25, glow=30),
        "demon_sovereign_dao": draw_dao(24, 26, 27, 29, 0, 27, notches=True, glow=29),
        # Spears / Halberds (4)
        "constable_iron_spear": draw_spear(9, 11, 15, 10, 28, 26),
        "imperial_dragon_spear": draw_spear(12, 15, 31, 24, 29, 27),
        "tianbing_star_halberd": draw_spear(28, 29, 31, 4, 29, 27, halberd=True),
        "marshal_heaven_halberd": draw_spear(28, 29, 31, 24, 29, 30, halberd=True),
        # Fists (4)
        "hemp_fist_wraps": draw_gauntlet(9, 10, 14, 11, wraps=True),
        "vajra_copper_gauntlets": draw_gauntlet(24, 28, 29, 29),
        "iron_palm_bracer_claws": draw_gauntlet(3, 6, 15, 27, claws=True),
        "void_behemoth_gauntlets": draw_gauntlet(2, 5, 30, 29, claws=True),
        # Staves (4)
        "bamboo_beating_staff": draw_staff(16, 18, 21, 10),
        "arhat_zen_staff": draw_staff(9, 28, 29, 29, rings=True),
        "green_jade_dog_staff": draw_staff(16, 20, 23, 29, gem=22),
        "yama_soul_judge_staff": draw_staff(1, 3, 26, 29, gem=27, rings=True),
        # Fans & Needles (4)
        "iron_rib_scholar_fan": draw_fan(11, 14, 30, 31, 29),
        "phoenix_plume_fan": draw_fan(29, 24, 26, 28, 29),
        "starlight_flying_needles": draw_needles(5, 15, 31, 3, 29),
        "immortal_sword_pin_needles": draw_needles(18, 30, 31, 24, 29),
        # Head (6)
        "azure_cloud_coronet": draw_helm(16, 20, 30, 29, 30, crown=True),
        "vajra_monk_crown": draw_helm(24, 28, 29, 29, 27, crown=True),
        "imperial_black_iron_helm": draw_helm(2, 5, 15, 29, 26),
        "primordial_dragon_crown": draw_helm(16, 20, 23, 29, 22, crown=True, horns=True),
        "yama_nether_crown": draw_helm(1, 4, 25, 28, 27, crown=True),
        "celestial_jade_diadem": draw_helm(28, 29, 31, 30, 30, crown=True),
        # Body (8)
        "azure_cloud_dao_robe": draw_robe(16, 19, 30, 31, 29, 30),
        "monastic_kasaya_robe": draw_robe(24, 27, 28, 29, 24, 29),
        "black_wind_scale_coat": draw_robe(2, 4, 25, 26, 24, 28, armor_plates=True),
        "patched_beggar_coat": draw_robe(8, 10, 14, 18, 9, 11),
        "imperial_brigandine": draw_robe(3, 6, 15, 29, 25, 29, armor_plates=True),
        "dragon_scale_war_robe": draw_robe(16, 19, 22, 29, 28, 21, armor_plates=True),
        "nether_soul_shroud": draw_robe(1, 4, 13, 26, 24, 27),
        "empyrean_cloud_armor": draw_robe(28, 29, 31, 30, 24, 30, armor_plates=True),
        # Bracers (6)
        "leather_bracers": draw_bracers(8, 10, 14, 9),
        "azure_sword_bracers": draw_bracers(16, 20, 30, 29),
        "black_wind_spike_vambraces": draw_bracers(2, 4, 26, 28, spikes=True),
        "imperial_iron_vambraces": draw_bracers(3, 6, 15, 29),
        "dragon_claw_armguards": draw_bracers(16, 19, 22, 29, spikes=True),
        "celestial_gold_vambraces": draw_bracers(28, 29, 31, 30),
        # Greaves (5)
        "cloth_travel_leggings": draw_greaves(8, 10, 14, 11),
        "beggar_straw_shinwraps": draw_greaves(9, 18, 20, 10),
        "vajra_bronze_greaves": draw_greaves(24, 28, 29, 29),
        "imperial_steel_greaves": draw_greaves(3, 6, 15, 29),
        "qilin_scale_greaves": draw_greaves(16, 20, 23, 29),
        # Boots (6)
        "straw_sandals": draw_boots(9, 10, 14, 11),
        "cloud_step_boots": draw_boots(16, 20, 30, 31, wings=True),
        "beggar_wind_sandals": draw_boots(16, 19, 21, 10, wings=True),
        "black_wind_raider_boots": draw_boots(2, 4, 26, 28),
        "astral_roc_feather_boots": draw_boots(12, 15, 31, 29, wings=True),
        "nine_heavens_tread_boots": draw_boots(28, 29, 31, 30, wings=True),
        # Waist Pendants / Sashes (8)
        "hemp_rope_sash": draw_waist_pendant(8, 10, 14, 9, 11),
        "jade_clarity_pendant": draw_waist_pendant(16, 20, 23, 17, 30),
        "vajra_prayer_sash": draw_waist_pendant(24, 28, 29, 25, 29),
        "black_wind_skull_belt": draw_waist_pendant(2, 5, 26, 24, 27, seal=True),
        "imperial_tiger_tally_belt": draw_waist_pendant(28, 29, 31, 25, 29, seal=True),
        "dragon_pearl_waist_jade": draw_waist_pendant(16, 20, 23, 29, 21),
        "yama_karma_mirror_belt": draw_waist_pendant(1, 5, 26, 24, 27, seal=True),
        "haotian_jade_seal_sash": draw_waist_pendant(28, 29, 31, 24, 29, seal=True),
        # Rings (8)
        "copper_ward_ring": draw_ring(9, 28, 29, 14),
        "spirit_gathering_band": draw_ring(16, 20, 30, 30),
        "blood_jade_signet": draw_ring(24, 26, 27, 27, glow=26),
        "sword_heart_jade_ring": draw_ring(16, 20, 23, 22, glow=30),
        "thunder_marrow_ring": draw_ring(28, 29, 31, 30, glow=29),
        "nether_bone_ring": draw_ring(3, 14, 31, 26, glow=25),
        "primordial_dragon_band": draw_ring(16, 20, 23, 29, glow=22),
        "empyrean_dao_sovereign_ring": draw_ring(28, 29, 31, 30, glow=29),
    }
    for key, canvas in specs.items():
        save_sprite(key, canvas)
    print(f"Generated {len(specs)} gear overhaul sprites in {SPRITES_DIR}")


if __name__ == "__main__":
    main()
