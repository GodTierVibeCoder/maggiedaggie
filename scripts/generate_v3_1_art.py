"""Generate V3.1 native 48x48 map sprites, 96x96 (2x2) bosses, 48x72 tall structures,
48x48 paperdoll overlays, and 96x96 18-slot `mods/core/portraits.toml` (with L/R heterochromia).

Pure Python 3.13 stdlib: writes `art/sprites/*.txt` and `mods/core/portraits.toml`,
then `cargo run -p sprite_tool` compiles all PNGs and contact sheets deterministically.
"""

from __future__ import annotations

import hashlib
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SPRITES_DIR = ROOT / "art" / "sprites"
PORTRAITS_TOML = ROOT / "mods" / "core" / "portraits.toml"

SLOT_CHARS = "0123456789abcdefghijklmnopqrstuv"

# Exact 32-color `reference` palette from mods/core/palettes.toml:
# 0..7 dark slate/ink-violet, 8..11 warm earth/wood/bark, 12..15 jade-sage cloth ramp,
# 16..19 teal/emerald/bamboo, 20..23 crimson/vermilion/coral, 24..27 indigo/sky/jade-blue,
# 28..31 amber/gold/ice-cyan/ivory-skin.
# Wait let's use exact colors from REF_HEX in palettes.toml?
# Notice `sprite_tool` reads actual palette in `palettes.toml`! Below matches palettes.toml slot indices:
# 0-7: #0b0a12 .. #5a4d7a | 8-11: #2a2a1f .. #5e5c42 | 12-15: #6e5a7e .. #b9a8cf
# 16-19: #1f4d3a .. #57a878 | 20-23: #5c1f2e .. #e0645a | 24-27: #e89b4f .. #fdf6e3? Wait check REF_HEX order!
# In palettes.toml (`REF_HEX`):
# 0..7:  0:#0b0a12, 1:#14121f, 2:#1d1a2c, 3:#272238, 4:#332c47, 5:#3f3657, 6:#4c4168, 7:#5a4d7a
# 8..11: 8:#2a2a1f, 9:#3a3a2a, 10(a):#4b4a35, 11(b):#5e5c42
# 12..15: 12(c):#6e5a7e, 13(d):#84709a, 14(e):#9d8ab4, 15(f):#b9a8cf  (Garment cloth_ramp slots c/d/e/f!)
# 16..19: 16(g):#1f4d3a, 17(h):#2e6b4f, 18(i):#3f8a63, 19(j):#57a878  (Jade/bamboo/emerald)
# 20..23: 20(k):#7cc48f, 21(l):#a8dfa6, 22(m):#d6f2c4, 23(n):#f2ffe8  (Bright jade / ice / skin light!)
# 24..27: 24(o):#5c1f2e, 25(p):#8a2e3b, 26(q):#b8434a, 27(r):#e0645a  (Crimson / lacquer / fire!)
# 28..31: 28(s):#e89b4f, 29(t):#f2c85b, 30(u):#7fd8e8, 31(v):#fdf6e3  (Bronze/gold/cyan-sky/ivory!)


class SlotCanvas:
    def __init__(self, w: int, h: int):
        self.w = w
        self.h = h
        self.grid: list[list[int | None]] = [[None] * w for _ in range(h)]

    def set(self, x: int, y: int, slot: int | None) -> None:
        if 0 <= x < self.w and 0 <= y < self.h:
            self.grid[y][x] = slot

    def get(self, x: int, y: int) -> int | None:
        if 0 <= x < self.w and 0 <= y < self.h:
            return self.grid[y][x]
        return None

    def rect(self, x: int, y: int, w: int, h: int, slot: int | None) -> None:
        for yy in range(y, y + h):
            for xx in range(x, x + w):
                self.set(xx, yy, slot)

    def disc(self, cx: float, cy: float, rx: float, ry: float, slot: int | None) -> None:
        for y in range(int(math.floor(cy - ry - 1)), int(math.ceil(cy + ry + 2))):
            for x in range(int(math.floor(cx - rx - 1)), int(math.ceil(cx + rx + 2))):
                nx = (x - cx) / max(0.5, rx)
                ny = (y - cy) / max(0.5, ry)
                if nx * nx + ny * ny <= 1.0:
                    self.set(x, y, slot)

    def line(self, x0: int, y0: int, x1: int, y1: int, slot: int | None) -> None:
        steps = max(abs(x1 - x0), abs(y1 - y0), 1)
        for i in range(steps + 1):
            x = int(round(x0 + (x1 - x0) * (i / steps)))
            y = int(round(y0 + (y1 - y0) * (i / steps)))
            self.set(x, y, slot)

    def outline(self, ink_slot: int = 0) -> None:
        to_mark: list[tuple[int, int]] = []
        for y in range(self.h):
            for x in range(self.w):
                if self.grid[y][x] is not None:
                    continue
                for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    nx, ny = x + dx, y + dy
                    if 0 <= nx < self.w and 0 <= ny < self.h and self.grid[ny][nx] is not None:
                        to_mark.append((x, y))
                        break
        for x, y in to_mark:
            self.grid[y][x] = ink_slot

    def to_txt(self, header: str) -> str:
        lines = [f"# {header}"]
        for row in self.grid:
            lines.append("".join("." if v is None else SLOT_CHARS[v & 31] for v in row))
        return "\n".join(lines) + "\n"


def hval(seed: str, x: int, y: int) -> int:
    b = f"{seed}:{x}:{y}".encode()
    return hashlib.blake2b(b, digest_size=2).digest()[0]


def shade_band(y: int, h: int, x: int, w: int, ramp: tuple[int, int, int, int]) -> int:
    nx = x / max(1, w - 1)
    ny = y / max(1, h - 1)
    lit = (1.0 - nx) * 0.45 + (1.0 - ny) * 0.55
    if lit > 0.72:
        return ramp[3]
    if lit > 0.48:
        return ramp[2]
    if lit > 0.25:
        return ramp[1]
    return ramp[0]


# ---------------------------------------------------------------------------
# 1. Humanoid 48x48 builder (cloth painted with slots 12..15 for cloth_ramp_N)
# ---------------------------------------------------------------------------
def build_humanoid_48(
    variant: str,
    skin_ramp: tuple[int, int, int] = (28, 29, 31),
    hair_ramp: tuple[int, int, int] = (1, 3, 6),
    cloth_ramp: tuple[int, int, int, int] = (12, 13, 14, 15),
    accent: int = 29,
    hat: str | None = None,
    weapon: str | None = None,
    beard: bool = False,
    fox_tail: bool = False,
    halo: bool = False,
    aura_slot: int | None = None,
    broad: bool = False,
) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    cx = 24
    # Optional qi aura backdrop
    if aura_slot is not None:
        for deg in range(0, 360, 12):
            r = 17 + (deg % 24 == 0) * 2
            ax = int(round(cx + r * math.cos(math.radians(deg))))
            ay = int(round(25 + r * math.sin(math.radians(deg))))
            c.set(ax, ay, aura_slot)
    if halo:
        for deg in range(0, 360, 10):
            ax = int(round(cx + 11 * math.cos(math.radians(deg))))
            ay = int(round(12 + 11 * math.sin(math.radians(deg))))
            c.set(ax, ay, 29 if deg % 20 == 0 else 28)

    # Fox tail or back cape
    if fox_tail:
        for t in range(18):
            k = t / 17.0
            tx = int(round(cx + 6 + 9 * math.sin(k * 2.1)))
            ty = int(round(36 - 11 * k))
            c.disc(tx, ty, 3.0 - k, 2.5 - k, 27 if k < 0.7 else 31)

    # Long back hair
    if variant in ("wanderer", "jade_scholar", "sect_disciple", "player_yao_beast", "player_plant_spirit"):
        c.disc(cx, 17, 7.5, 6.0, hair_ramp[0])
        c.rect(cx - 6, 17, 13, 10, hair_ramp[0])

    # Robe / Armor torso & skirt (y=19..41)
    y_top, y_bot = 19, 41
    w_top = 8 if broad else 7
    w_bot = 12 if broad else 10
    for y in range(y_top, y_bot):
        t = (y - y_top) / max(1, y_bot - y_top - 1)
        hw = int(round(w_top + (w_bot - w_top) * t))
        for x in range(cx - hw, cx + hw + 1):
            dx = x - cx
            fold = ((dx + (y - y_top) // 3) % 5 == 0) and y > y_top + 4
            if abs(dx) >= hw - 1:
                col = cloth_ramp[0]
            elif dx < -hw // 3:
                col = cloth_ramp[2] if fold else cloth_ramp[3]
            elif dx > hw // 3:
                col = cloth_ramp[0] if fold else cloth_ramp[1]
            else:
                col = cloth_ramp[1] if fold else cloth_ramp[2]
            c.set(x, y, col)
            # Cross lapel collar
            if y < y_top + 7:
                lap = (y - y_top)
                if abs(dx - lap // 2) <= 1 or abs(dx + lap // 2) <= 1:
                    c.set(x, y, accent)
            elif y >= y_bot - 2:
                c.set(x, y, accent)
    # Flowing wide sleeves
    c.disc(cx - w_top - 2, 26, 3.8, 5.2, cloth_ramp[3])
    c.disc(cx + w_top + 2, 26, 3.8, 5.2, cloth_ramp[1])
    # Belt / jade sash (y=29..31)
    c.rect(cx - w_top, 29, w_top * 2 + 1, 2, 26)
    c.rect(cx - 1, 29, 3, 2, 29)
    # Hands
    c.disc(cx - w_top - 2, 31, 1.8, 1.8, skin_ramp[1])
    c.disc(cx + w_top + 2, 31, 1.8, 1.8, skin_ramp[0])
    # Boots (y=41..44)
    c.rect(cx - 6, 41, 4, 3, 2)
    c.rect(cx + 2, 41, 4, 3, 1)

    # Head (cx=24, cy=13)
    rx = 6 if broad else 5
    ry = 6
    cy = 13
    for y in range(cy - ry, cy + ry + 1):
        for x in range(cx - rx, cx + rx + 1):
            if ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1.0:
                if x >= cx + rx - 1 or y >= cy + ry - 1:
                    c.set(x, y, skin_ramp[0])
                elif x <= cx - rx + 2 and y <= cy:
                    c.set(x, y, skin_ramp[2])
                else:
                    c.set(x, y, skin_ramp[1])
    # Ears
    c.rect(cx - rx - 1, cy - 1, 1, 3, skin_ramp[1])
    c.rect(cx + rx + 1, cy - 1, 1, 3, skin_ramp[0])
    # Eyes (2x2 with sparkle)
    for ex in (cx - 3, cx + 2):
        c.rect(ex, cy - 1, 2, 2, 1 if variant != "heart_demon" else 27)
        c.set(ex, cy - 1, 31)
        c.rect(ex, cy - 3, 2, 1, hair_ramp[0])
    # Hair cap & topknot
    for y in range(cy - ry - 2, cy - 2):
        for x in range(cx - rx - 1, cx + rx + 2):
            if ((x - cx) / (rx + 1)) ** 2 + ((y - (cy - 2)) / (ry - 1)) ** 2 <= 1.0:
                if y < cy - 3 or abs(x - cx) >= rx - 1:
                    c.set(x, y, hair_ramp[2] if x < cx - 1 else (hair_ramp[0] if x > cx + 2 else hair_ramp[1]))
    c.disc(cx, cy - ry - 2, 2.8, 2.2, hair_ramp[1])
    c.rect(cx - 3, cy - ry - 3, 7, 1, accent)

    if beard:
        for y in range(cy + 3, cy + 10):
            w = max(1, 3 - (y - cy - 3) // 2)
            c.rect(cx - w, y, w * 2 + 1, 1, hair_ramp[1] if y < cy + 6 else hair_ramp[2])

    # Hats & Headgear
    if hat == "bamboo":
        for dy in range(5):
            hw = 3 + dy * 3
            c.rect(cx - hw, 2 + dy, hw * 2 + 1, 1, 29 if dy < 2 else (28 if dy < 4 else 10))
    elif hat == "fox_ears":
        for side in (-1, 1):
            bx = cx + side * 4
            for dy in range(5):
                c.rect(bx - (4 - dy) // 2, 2 + dy, max(1, 4 - dy), 1, 27 if dy < 3 else 31)
    elif hat == "talisman":
        c.rect(cx - 1, 7, 3, 7, 29)
        c.set(cx, 9, 26)
        c.set(cx, 11, 26)
        c.rect(cx - 6, 4, 13, 3, 2)
    elif hat == "court_crown":
        c.rect(cx - 6, 4, 13, 3, 29)
        c.rect(cx - 10, 5, 4, 2, 30)
        c.rect(cx + 7, 5, 4, 2, 30)
    elif hat == "bandana":
        c.rect(cx - 6, 6, 13, 2, 26)
        c.line(cx + 6, 7, cx + 10, 11, 26)
    elif hat == "hood":
        c.disc(cx, 11, 7.5, 7.0, 3)
        c.disc(cx, 13, 4.5, 4.5, 1)
        c.set(cx - 2, 13, 30)
        c.set(cx + 2, 13, 30)
    elif hat == "lotus":
        c.disc(cx - 3, 4, 2.2, 3.0, 22)
        c.disc(cx + 3, 4, 2.2, 3.0, 22)
        c.disc(cx, 3, 2.2, 3.2, 31)
    elif hat == "visor":
        c.rect(cx - 5, 7, 11, 9, 28)
        c.rect(cx - 4, 11, 9, 2, 1)
        c.set(cx - 2, 12, 30)
        c.set(cx + 2, 12, 30)

    # Weapons held right/left
    if weapon == "jian":
        c.line(10, 35, 17, 10, 30)
        c.line(11, 35, 18, 10, 31)
        c.rect(9, 32, 4, 2, 29)
    elif weapon == "sabre":
        c.line(9, 34, 16, 12, 15)
        c.line(10, 34, 17, 12, 31)
        c.line(8, 35, 10, 32, 26)
    elif weapon == "staff":
        c.line(37, 43, 37, 8, 10)
        c.disc(37, 7, 2.2, 2.2, 30)
    elif weapon == "hammer":
        c.line(9, 36, 14, 16, 10)
        c.rect(10, 12, 8, 5, 6)
    elif weapon == "basket":
        c.rect(32, 26, 7, 7, 28)
        c.disc(34, 25, 2.0, 2.0, 20)
        c.disc(37, 25, 2.0, 2.0, 27)
    elif weapon == "abacus":
        c.rect(9, 26, 6, 7, 29)
        c.rect(10, 28, 4, 1, 2)
        c.rect(10, 30, 4, 1, 2)

    c.outline(0)
    return c


# ---------------------------------------------------------------------------
# 2. 96x96 Bosses & 48x72 Tall Structures
# ---------------------------------------------------------------------------
def build_boss_96(kind: str) -> SlotCanvas:
    c = SlotCanvas(96, 96)
    cx = 48
    if kind == "corpse_king":
        # Crowned undead sovereign rising out of tattered cloak & ribcage halo
        for deg in range(0, 360, 20):
            ax = int(cx + 34 * math.cos(math.radians(deg)))
            ay = int(46 + 34 * math.sin(math.radians(deg)))
            c.disc(ax, ay, 3.0, 2.0, 30 if deg % 40 == 0 else 23)
        c.disc(cx, 62, 28, 28, 2)
        c.disc(cx, 62, 24, 25, 4)
        for y in range(40, 88):
            hw = 16 + (y - 40) // 2
            for x in range(cx - hw, cx + hw + 1):
                if abs(x - cx) < 7 and y < 70:
                    c.set(x, y, 22 if (x + y) % 4 != 0 else 15)  # exposed ribs
                else:
                    c.set(x, y, 25 if x > cx else 26 if (x + y) % 7 == 0 else 24)
        # Crown & skull visage
        c.disc(cx, 25, 13, 14, 15)
        c.disc(cx - 2, 23, 10, 11, 22)
        c.rect(cx - 12, 8, 25, 6, 28)
        for sp in (-10, -4, 0, 4, 10):
            c.rect(cx + sp - 1, 3, 3, 7, 29)
        c.disc(cx - 5, 25, 2.8, 2.4, 30)
        c.disc(cx + 5, 25, 2.8, 2.4, 30)
        c.rect(cx - 4, 32, 9, 3, 1)
    elif kind == "elder_spirit_boar":
        # Massive hunched horned spirit boar
        c.disc(cx, 56, 36, 26, 9)
        c.disc(cx - 4, 50, 30, 20, 10)
        c.disc(cx - 8, 44, 22, 14, 11)
        # Mossy ridge
        for x in range(22, 74, 4):
            c.disc(x, 31 + (x % 5), 4.0, 5.0, 18 if x < 48 else 17)
        # Head & curved jade tusks
        c.disc(26, 54, 15, 14, 10)
        c.disc(14, 58, 7, 6, 26)
        c.line(18, 66, 6, 46, 21)
        c.line(19, 67, 7, 46, 22)
        c.line(30, 66, 20, 49, 21)
        c.disc(23, 49, 2.6, 2.6, 29)
        for lx in (24, 38, 56, 70):
            c.rect(lx, 74, 7, 15, 8)
            c.rect(lx, 87, 7, 4, 3)
    elif kind == "fallen_star_monarch":
        # Celestial astral sovereign wreathed in constellations
        for deg in range(0, 360, 15):
            r = 38 if deg % 30 == 0 else 28
            c.disc(cx + r * math.cos(math.radians(deg)), 44 + r * math.sin(math.radians(deg)), 2.2, 2.2, 29)
        c.disc(cx, 58, 26, 30, 3)
        c.disc(cx - 3, 56, 20, 26, 5)
        c.rect(cx - 4, 34, 9, 54, 29)
        c.disc(cx, 24, 11, 12, 30)
        c.disc(cx - 2, 22, 8, 9, 31)
        c.rect(cx - 10, 10, 21, 5, 29)
        c.line(70, 82, 84, 16, 30)
        c.line(71, 82, 85, 16, 29)
    else:  # astral_fiend
        for arm in range(-3, 4):
            bx = cx + arm * 11
            c.line(cx, 48, bx, 88, 4 if arm % 2 else 6)
            c.disc(bx, 86, 4.0, 4.0, 26)
        c.disc(cx, 44, 26, 26, 2)
        c.disc(cx - 3, 40, 20, 20, 4)
        c.disc(cx, 42, 9, 9, 27)
        c.disc(cx - 10, 32, 4.0, 3.0, 29)
        c.disc(cx + 10, 32, 4.0, 3.0, 29)
        c.disc(cx, 26, 3.5, 4.0, 30)
    c.outline(0)
    return c


def build_tall_48x72(kind: str) -> SlotCanvas:
    c = SlotCanvas(48, 72)
    cx = 24
    if kind == "ow_sect_gate":
        # Two-tiered mountain gatehouse (Shanmen) on steps
        c.rect(4, 62, 40, 8, 5)
        c.rect(12, 60, 24, 10, 7)
        for sx in (10, 35):
            c.rect(sx, 36, 4, 26, 25)
        c.rect(14, 42, 20, 20, 1)  # archway dark
        c.rect(15, 38, 18, 6, 29)  # plaque
        # Lower eaves (y=28..38)
        for dy in range(10):
            hw = 10 + dy * 2
            c.rect(max(1, cx - hw), 28 + dy, min(46, hw * 2 + 1), 1, 18 if dy % 2 else 17)
        # Upper pavilion (y=12..28)
        c.rect(13, 18, 22, 11, 25)
        for dy in range(9):
            hw = 3 + dy * 2
            c.rect(cx - hw, 8 + dy, hw * 2 + 1, 1, 19 if dy < 4 else 17)
        c.rect(cx - 1, 4, 3, 5, 29)
    elif kind == "ow_immortal_palace":
        # Floating 3-tier golden-jade celestial pagoda on cloud plumes
        for cloud_x, cloud_y in ((10, 62), (24, 64), (36, 61)):
            c.disc(cloud_x, cloud_y, 8, 4, 31)
            c.disc(cloud_x, cloud_y + 2, 7, 3, 30)
        tiers = [(44, 16, 20), (28, 12, 15), (14, 8, 11)]
        for y0, hw_b, hw_r in tiers:
            c.rect(cx - hw_b + 3, y0 + 5, (hw_b - 3) * 2, 10, 29)
            c.rect(cx - hw_b + 5, y0 + 6, (hw_b - 5) * 2, 8, 31)
            for dy in range(6):
                hw = max(3, hw_r - (5 - dy) * 2)
                c.rect(cx - hw, y0 + dy, hw * 2 + 1, 1, 29 if dy % 2 == 0 else 28)
        c.line(cx, 2, cx, 14, 29)
        c.disc(cx, 3, 2, 2, 30)
    else:  # ancestral_spirit_tablet
        c.rect(10, 56, 28, 12, 9)
        c.rect(13, 52, 22, 5, 10)
        c.rect(15, 16, 18, 36, 8)
        c.rect(17, 18, 14, 32, 11)
        # Carved golden calligraphy vertical spine
        for yy in range(21, 47, 3):
            c.rect(cx - 1, yy, 3, 2, 29)
        c.disc(cx, 13, 9, 5, 28)
        # Incense burner & smoke wisps
        c.rect(19, 50, 10, 4, 29)
        c.line(cx, 48, cx - 2, 40, 30)
        c.line(cx + 2, 48, cx + 3, 41, 30)
    c.outline(0)
    return c


# ---------------------------------------------------------------------------
# 3. Tiles, Overworld Biomes, Beasts, Items & Paperdoll Overlays (48x48)
# ---------------------------------------------------------------------------
def build_tile_48(name: str) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    seed = name
    if name.endswith("_wall") or name == "wall":
        # Rich bevelled masonry with top cap & carved mortar
        base = (1, 3, 5, 7)
        if "imperial" in name:
            base = (24, 25, 29, 31)
        elif "mind_sea" in name:
            base = (2, 4, 13, 27)
        elif "jade" in name or "bamboo" in name:
            base = (16, 17, 18, 19)
        elif "empyrean" in name:
            base = (28, 29, 30, 31)
        elif "black_wind" in name or "ruins" in name or "abyss" in name:
            base = (24, 2, 4, 6)
        elif "weeping" in name or "azure" in name:
            base = (3, 5, 13, 14)
        for y in range(48):
            for x in range(48):
                # Top crown y=0..28, South face y=28..48
                if y == 0 or y == 28 or y == 47 or x == 0 or x == 47:
                    c.set(x, y, base[0])
                elif y < 28:
                    mortar = (y % 14 == 0) or ((x + (y // 14) * 12) % 24 == 0)
                    c.set(x, y, base[0] if mortar else (base[3] if y < 6 else base[2]))
                else:
                    brick = (y == 38) or ((x + (y // 10) * 12) % 24 == 0)
                    c.set(x, y, base[0] if brick else base[1])
        return c

    if name.endswith("_floor") or name == "floor":
        ramp = (2, 3, 4, 5)
        if "imperial" in name:
            ramp = (16, 17, 21, 29)
        elif "mind_sea" in name:
            ramp = (1, 3, 6, 14)
        elif "jade" in name or "azure" in name:
            ramp = (16, 17, 18, 19)
        elif "bamboo" in name:
            ramp = (8, 16, 17, 18)
        elif "market" in name or "village" in name:
            ramp = (8, 9, 10, 11)
        elif "empyrean" in name:
            ramp = (12, 13, 14, 15)
        for y in range(48):
            for x in range(48):
                seam = (y % 16 == 0) or ((x + (y // 16) * 8) % 16 == 0)
                hv = hval(seed, x // 4, y // 4)
                if seam:
                    c.set(x, y, ramp[0])
                elif hv % 7 == 0:
                    c.set(x, y, ramp[2])
                elif hv % 19 == 0:
                    c.set(x, y, ramp[3])
                else:
                    c.set(x, y, ramp[1])
        return c

    if name in ("stairs_down", "stairs_up"):
        c.rect(4, 4, 40, 40, 2)
        c.rect(6, 6, 36, 36, 4)
        for step in range(7):
            y = 9 + step * 5
            col = 29 if (name == "stairs_up" and step < 3) else (7 - step // 2)
            c.rect(10 + step, y, 28 - step * 2, 4, col if name == "stairs_down" else (11 + step // 2))
            c.rect(10 + step, y, 28 - step * 2, 1, 31 if name == "stairs_up" else 13)
        c.outline(0)
        return c

    if name == "dongfu_door":
        c.rect(8, 4, 32, 42, 9)
        c.rect(11, 7, 26, 37, 11)
        c.rect(23, 7, 2, 37, 0)
        c.disc(19, 25, 2.2, 2.2, 29)
        c.disc(29, 25, 2.2, 2.2, 29)
        c.outline(0)
        return c

    if name == "commander_cursor":
        for i in range(10):
            c.rect(2 + i, 2, 2, 2, 29)
            c.rect(2, 2 + i, 2, 2, 29)
            c.rect(44 - i, 2, 2, 2, 29)
            c.rect(44, 2 + i, 2, 2, 29)
            c.rect(2 + i, 44, 2, 2, 29)
            c.rect(2, 44 - i, 2, 2, 29)
            c.rect(44 - i, 44, 2, 2, 29)
            c.rect(44, 44 - i, 2, 2, 29)
        return c

    if name == "corpse":
        c.disc(24, 30, 14, 7, 25)
        c.disc(20, 29, 10, 5, 26)
        c.disc(14, 26, 4.5, 4.5, 31)
        c.outline(0)
        return c

    # Overworld 48x48 biomes & landmarks
    if name.startswith("ow_"):
        bg = {
            "ow_plains": 17, "ow_bamboo_forest": 16, "ow_spirit_marsh": 2,
            "ow_river": 2, "ow_deep_water": 1, "ow_hills": 9,
            "ow_high_peaks": 4, "ow_snow_peaks": 6, "ow_spirit_valley": 17,
            "ow_road": 9,
        }.get(name, 17)
        c.rect(0, 0, 48, 48, bg)
        if name in ("ow_river", "ow_deep_water"):
            for y in range(48):
                for x in range(48):
                    wave = math.sin((x + y * 0.6) * 0.35)
                    c.set(x, y, 30 if wave > 0.72 else (19 if wave > 0.1 else (16 if name == "ow_river" else 2)))
            return c
        if name in ("ow_high_peaks", "ow_snow_peaks"):
            for pk, base_w, h in ((14, 14, 32), (34, 14, 28), (24, 18, 38)):
                for dy in range(h):
                    hw = max(1, int(base_w * dy / h))
                    y = 44 - h + dy
                    for x in range(pk - hw, pk + hw + 1):
                        if dy < 11 and name == "ow_snow_peaks":
                            c.set(x, y, 31 if x <= pk else 30)
                        else:
                            c.set(x, y, 6 if x < pk else 3)
            return c
        if name in ("ow_bamboo_forest", "ow_herb_valley"):
            for bx in (8, 17, 27, 37):
                c.line(bx, 44, bx + 1, 6, 18)
                c.line(bx + 1, 44, bx + 2, 6, 20)
                for node in (14, 24, 34):
                    c.rect(bx, node, 3, 1, 16)
                    c.line(bx + 2, node, bx + 6, node - 3, 21)
            if name == "ow_herb_valley":
                for hx, hy in ((12, 34), (24, 28), (36, 36)):
                    c.disc(hx, hy, 3.0, 2.5, 29)
                    c.disc(hx, hy - 2, 1.8, 1.8, 27)
            return c
        if name == "ow_road":
            for y in range(48):
                cx_r = 24 + int(4 * math.sin(y * 0.16))
                c.rect(cx_r - 9, y, 19, 1, 11 if (y // 4) % 2 else 10)
            return c
        # Landmark emblem centered over terrain
        if name in ("ow_village", "ow_market_town"):
            houses = [(14, 28), (30, 24), (22, 38)]
            for hx, hy in houses:
                c.rect(hx - 6, hy, 12, 8, 31 if name == "ow_market_town" else 11)
                for dy in range(5):
                    hw = 2 + dy * 2
                    c.rect(hx - hw, hy - 5 + dy, hw * 2 + 1, 1, 26 if name == "ow_market_town" else 28)
        elif name == "ow_dongfu_estate":
            c.rect(10, 18, 28, 22, 19)
            c.rect(14, 22, 20, 14, 21)
            for dy in range(6):
                c.rect(24 - 4 - dy * 2, 12 + dy, (4 + dy * 2) * 2 + 1, 1, 29)
        elif name in ("ow_secret_realm", "ow_dragon_vein"):
            for r, col in ((15, 18), (11, 20), (7, 30), (3, 31)):
                c.disc(24, 24, r, r, col)
        elif name in ("ow_bandit_stronghold", "ow_ancient_tomb", "ow_qiyu_stele", "ow_sealed_ruin"):
            c.rect(12, 14, 24, 28, 5 if "bandit" not in name else 25)
            c.rect(16, 18, 16, 20, 2 if "bandit" not in name else 9)
            c.disc(24, 16, 6, 4, 29 if "qiyu" in name else 27)
        else:
            # Generic hills / plains tufts / marsh ripples
            for y in range(48):
                for x in range(48):
                    hv = hval(name, x // 2, y // 2)
                    if hv % 17 == 0:
                        c.set(x, y, 20 if "plains" in name or "valley" in name else 13)
        return c

    if name in ("roving_caravan", "ow_sect_patrol", "ow_bandit_raiders", "ow_nemesis_hunter"):
        col = {"roving_caravan": 29, "ow_sect_patrol": 30, "ow_bandit_raiders": 27, "ow_nemesis_hunter": 26}[name]
        c.line(16, 42, 16, 6, 11)
        c.rect(17, 7, 22, 14, col)
        c.rect(20, 10, 14, 8, 31 if name != "ow_bandit_raiders" else 0)
        c.disc(26, 34, 6, 8, col)
        c.disc(26, 23, 4, 4, 31)
        c.outline(0)
        return c

    # Non-humanoid beasts & spirits (48x48)
    if name in ("lantern_moth", "bronze_spider", "heart_demon_shadow", "sword_spirit_sentinel", "tribulation_spirit"):
        if name == "lantern_moth":
            c.disc(14, 22, 9, 11, 29)
            c.disc(34, 22, 9, 11, 29)
            c.disc(14, 22, 5, 6, 31)
            c.disc(34, 22, 5, 6, 31)
            c.disc(24, 24, 4, 9, 26)
        elif name == "bronze_spider":
            for sx in (-1, 1):
                for k in (-1, 0, 1):
                    c.line(24, 24 + k * 2, 24 + sx * 16, 16 + k * 8, 28)
                    c.line(24 + sx * 16, 16 + k * 8, 24 + sx * 18, 24 + k * 8, 9)
            c.disc(24, 26, 8, 7, 28)
            c.disc(24, 19, 5, 5, 29)
            c.set(22, 17, 27)
            c.set(26, 17, 27)
        elif name == "heart_demon_shadow":
            c.disc(24, 26, 12, 14, 2)
            c.disc(24, 24, 8, 10, 4)
            c.set(20, 21, 27)
            c.set(28, 21, 27)
            for t in range(-8, 9, 4):
                c.line(24 + t, 36, 24 + t * 2, 45, 25)
        elif name == "sword_spirit_sentinel":
            c.line(24, 42, 24, 6, 30)
            c.line(25, 42, 25, 6, 31)
            c.rect(18, 33, 13, 3, 29)
            c.disc(24, 22, 12, 5, 30)
        else:  # tribulation_spirit
            c.disc(24, 22, 11, 12, 30)
            c.disc(24, 22, 7, 8, 31)
            c.line(18, 6, 28, 22, 29)
            c.line(28, 22, 19, 42, 29)
        c.outline(0)
        return c

    # Items & Props (48x48 crisp icon art)
    if "jian" in name or "dao" in name or name == "flying_needle":
        col = 30 if "spirit" in name else (15 if "needle" not in name else 29)
        c.line(12, 36, 37, 11, col)
        c.line(13, 36, 38, 12, 31)
        if "dao" in name:
            c.line(11, 35, 35, 9, 6)
        c.rect(10, 31, 8, 3, 29)
        c.line(8, 39, 13, 34, 25)
    elif name in ("silk_face_veil", "porcelain_fox_mask", "bamboo_hat"):
        if name == "silk_face_veil":
            c.disc(24, 25, 13, 11, 31)
            c.disc(24, 27, 11, 8, 30)
            c.rect(10, 17, 29, 3, 29)
        elif name == "porcelain_fox_mask":
            c.disc(24, 26, 12, 11, 31)
            for sx in (-1, 1):
                c.rect(24 + sx * 7 - 2, 10, 5, 8, 31)
                c.rect(24 + sx * 4 - 2, 22, 4, 2, 0)
            c.rect(17, 28, 3, 2, 27)
            c.rect(28, 28, 3, 2, 27)
        else:
            for dy in range(11):
                hw = 3 + dy * 2
                c.rect(24 - hw, 14 + dy, hw * 2 + 1, 1, 29 if dy < 5 else 28)
    elif name in ("folding_spirit_skiff", "wind_steed_bridle"):
        if name == "folding_spirit_skiff":
            for dy in range(10):
                hw = 17 - dy
                c.rect(24 - hw, 22 + dy, hw * 2 + 1, 1, 11 if dy < 4 else 9)
            c.rect(10, 22, 29, 2, 29)
            c.line(24, 9, 24, 22, 10)
            c.rect(25, 10, 10, 10, 31)
        else:
            c.disc(24, 22, 9, 8, 9)
            c.rect(18, 28, 12, 6, 29)
            c.disc(17, 31, 2, 2, 30)
            c.disc(31, 31, 2, 2, 30)
    elif name in ("padded_robe", "veil_cloak_talisman"):
        c.disc(24, 26, 11, 14, 14 if "robe" in name else 30)
        c.rect(15, 14, 18, 24, 13 if "robe" in name else 18)
        c.line(20, 14, 28, 24, 29)
    elif "pill" in name or name in ("jade_bone_sculpting_salve", "golden_core", "beast_core"):
        hue = {
            "jade_bone_sculpting_salve": 20, "minor_healing_pill": 27,
            "meridian_mending_pill": 30, "marrow_pill": 26,
            "heaven_opening_pill": 29, "qi_gathering_pill": 19,
            "sentient_pill": 23, "golden_core": 29, "beast_core": 27,
        }.get(name, 29)
        if "salve" in name:
            c.rect(16, 18, 16, 18, 18)
            c.rect(18, 13, 12, 5, 29)
            c.rect(19, 22, 10, 10, hue)
        else:
            c.disc(24, 24, 10, 10, hue)
            c.disc(21, 20, 4, 4, 31)
    elif name == "yao_blood_tub_essence":
        c.disc(24, 29, 13, 8, 25)
        c.disc(24, 25, 11, 6, 27)
        c.disc(21, 23, 4, 2, 29)
        c.rect(14, 18, 20, 3, 28)
    elif name == "black_iron_shackles":
        c.disc(14, 24, 7, 7, 4)
        c.disc(14, 24, 3, 3, None)
        c.disc(34, 24, 7, 7, 4)
        c.disc(34, 24, 3, 3, None)
        c.line(18, 24, 30, 24, 6)
    elif "manual" in name or name in ("weeping_jade_sutra", "technique_scroll", "tianji_jade_scroll", "land_deed", "talisman", "jade_slip_manual"):
        col = 30 if "jade" in name else (26 if "blood" in name else (29 if "talisman" in name or "deed" in name else 25))
        c.rect(14, 10, 20, 28, col)
        c.rect(16, 13, 16, 22, 31)
        for yy in range(17, 32, 4):
            c.rect(19, yy, 10, 2, 4)
    elif name in ("spirit_stone", "copper_cash", "ancient_soul_ring"):
        if "stone" in name:
            for dy in range(24):
                hw = 10 - abs(dy - 12)
                c.rect(24 - hw, 12 + dy, hw * 2 + 1, 1, 30 if dy < 12 else 19)
            c.disc(21, 20, 3, 4, 31)
        elif "ring" in name:
            c.disc(24, 24, 11, 11, 29)
            c.disc(24, 24, 6, 6, None)
            c.disc(24, 13, 4, 3, 30)
        else:
            c.disc(24, 24, 11, 11, 28)
            c.disc(24, 24, 8, 8, 29)
            c.rect(22, 22, 5, 5, None)
    elif name == "thousand_faces_mask":
        c.disc(24, 24, 12, 13, 29)
        c.disc(24, 24, 9, 10, 31)
        c.rect(18, 19, 4, 3, 13)
        c.rect(27, 19, 4, 3, 27)
        c.line(20, 29, 28, 29, 25)
    elif name == "hundred_venom_gu_jar":
        c.disc(24, 28, 12, 11, 25)
        c.disc(24, 27, 8, 7, 16)
        c.rect(17, 14, 14, 5, 29)
        c.disc(24, 24, 3, 3, 27)
    elif name == "aged_spirit_wine":
        c.disc(24, 30, 11, 9, 9)
        c.disc(24, 20, 7, 6, 11)
        c.rect(21, 11, 6, 4, 26)
        c.rect(19, 26, 10, 6, 29)
    elif name == "jade_guqin_zither":
        c.rect(8, 20, 32, 9, 18)
        c.rect(10, 22, 28, 5, 19)
        for sy in (22, 24, 26):
            c.line(10, sy, 38, sy, 29)
    elif name == "hallucinogenic_pill_slag":
        c.disc(24, 27, 11, 7, 13)
        c.disc(21, 24, 6, 4, 27)
        c.disc(29, 25, 4, 3, 20)
    elif name in ("pill_furnace", "sword_scar_stele", "sealing_array_flag", "formation_flag", "illusion_banner", "sealing_chains"):
        if name == "pill_furnace":
            c.disc(24, 26, 13, 11, 28)
            c.disc(24, 25, 8, 6, 27)
            c.rect(14, 35, 4, 7, 9)
            c.rect(30, 35, 4, 7, 9)
            c.rect(17, 13, 14, 4, 29)
        elif "flag" in name or "banner" in name:
            c.line(15, 43, 15, 7, 10)
            c.rect(16, 8, 20, 14, 27 if "sealing" in name else (30 if "formation" in name else 14))
        elif "stele" in name:
            c.rect(13, 10, 22, 32, 6)
            c.line(16, 14, 31, 36, 30)
        else:
            for d in (-6, 0, 6):
                c.disc(24 + d, 24 + d // 2, 5, 5, 7)
                c.disc(24 + d, 24 + d // 2, 2, 2, None)
    else:
        # Generic fallback high-craft item (lingzhi, meat_bun, water_gourd, whetstone, organ, prosthetic, rock)
        if name == "lingzhi":
            c.disc(24, 18, 12, 7, 29)
            c.disc(24, 16, 9, 5, 27)
            c.rect(21, 23, 6, 15, 28)
        elif name == "meat_bun":
            c.disc(24, 27, 12, 9, 31)
            c.disc(24, 23, 8, 5, 29)
        elif name == "water_gourd":
            c.disc(24, 30, 9, 9, 28)
            c.disc(24, 18, 6, 6, 29)
            c.rect(22, 10, 4, 4, 26)
        elif name == "harvested_organ":
            c.disc(24, 25, 10, 9, 26)
            c.disc(21, 22, 4, 5, 27)
        elif name == "prosthetic_limb":
            c.line(14, 34, 26, 20, 28)
            c.line(26, 20, 35, 24, 29)
            c.rect(32, 21, 5, 5, 15)
        else:
            c.disc(24, 26, 11, 8, 7)
            c.disc(21, 23, 7, 5, 15)
    c.outline(0)
    return c


def build_overlay_48(tag: str) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    cx = 24
    if tag == "overlay_mask_veil":
        c.disc(cx, 16, 5.2, 3.2, 31)
        c.rect(cx - 5, 13, 11, 1, 29)
    elif tag == "overlay_mask_fox":
        c.disc(cx, 13, 5.5, 4.5, 31)
        c.set(cx - 2, 12, 0)
        c.set(cx + 2, 12, 0)
        c.set(cx - 4, 14, 27)
        c.set(cx + 4, 14, 27)
    elif tag == "overlay_hat_bamboo":
        for dy in range(5):
            hw = 3 + dy * 3
            c.rect(cx - hw, 2 + dy, hw * 2 + 1, 1, 29 if dy < 2 else (28 if dy < 4 else 10))
    elif tag == "overlay_wep_sword":
        c.line(9, 34, 17, 8, 30)
        c.line(10, 34, 18, 8, 31)
        c.rect(8, 31, 5, 2, 29)
    elif tag == "overlay_wep_sabre":
        c.line(8, 34, 16, 10, 15)
        c.line(9, 34, 17, 10, 31)
        c.rect(7, 32, 5, 2, 26)
    elif tag == "overlay_wep_spear":
        c.line(37, 42, 37, 4, 28)
        c.rect(36, 3, 3, 5, 30)
    elif tag == "overlay_extra_arm":
        c.line(32, 24, 41, 29, 28)
        c.line(32, 25, 41, 30, 29)
        c.disc(42, 30, 2.0, 2.0, 29)
    elif tag == "overlay_severed_arm":
        c.rect(12, 26, 4, 6, 26)
    elif tag.startswith("overlay_aura_"):
        col = {"overlay_aura_golden": 29, "overlay_aura_immortal": 30, "overlay_aura_demonic": 27, "overlay_aura_mad": 15}[tag]
        for deg in range(0, 360, 18):
            ax = int(round(cx + 18 * math.cos(math.radians(deg))))
            ay = int(round(25 + 18 * math.sin(math.radians(deg))))
            c.set(ax, ay, col)
    return c


def emit_all_sprites() -> None:
    humanoid_presets = {
        "wanderer": dict(variant="wanderer", cloth_ramp=(12, 13, 14, 15), weapon="jian"),
        "villager": dict(variant="villager", cloth_ramp=(8, 9, 10, 11)),
        "village_elder": dict(variant="elder", hair_ramp=(6, 15, 31), cloth_ramp=(12, 13, 14, 15), beard=True, weapon="staff"),
        "merchant": dict(variant="merchant", cloth_ramp=(28, 29, 29, 31), weapon="abacus"),
        "blacksmith": dict(variant="blacksmith", cloth_ramp=(24, 25, 10, 11), broad=True, weapon="hammer"),
        "herbalist": dict(variant="herbalist", cloth_ramp=(16, 17, 18, 19), hat="bamboo", weapon="basket"),
        "jade_scholar": dict(variant="jade_scholar", cloth_ramp=(12, 13, 14, 15), hat="lotus"),
        "pill_peddler": dict(variant="pill_peddler", cloth_ramp=(12, 13, 14, 15), hat="bamboo"),
        "shadow_broker": dict(variant="shadow", cloth_ramp=(1, 2, 3, 4), hat="hood"),
        "sect_disciple": dict(variant="sect_disciple", cloth_ramp=(12, 13, 14, 15), weapon="jian"),
        "sect_elder": dict(variant="sect_elder", hair_ramp=(14, 15, 31), cloth_ramp=(12, 13, 14, 15), beard=True, halo=True, weapon="jian"),
        "bandit_chief": dict(variant="bandit", cloth_ramp=(24, 25, 26, 27), hat="bandana", broad=True, weapon="sabre"),
        "jackal_bandit": dict(variant="bandit", cloth_ramp=(24, 25, 26, 27), hat="bandana", weapon="sabre"),
        "jianghu_impostor": dict(variant="impostor", cloth_ramp=(2, 3, 4, 5), weapon="jian"),
        "censorate_inquisitor": dict(variant="censor", cloth_ramp=(24, 25, 26, 27), hat="court_crown", weapon="jian"),
        "heavenly_enforcer": dict(variant="enforcer", cloth_ramp=(28, 29, 29, 31), hat="court_crown", halo=True, weapon="staff"),
        "imperial_guard": dict(variant="imperial_guard", cloth_ramp=(24, 25, 26, 29), hat="court_crown", broad=True, weapon="jian"),
        "player_heart_demon": dict(variant="heart_demon", skin_ramp=(13, 14, 15), hair_ramp=(1, 24, 27), cloth_ramp=(24, 25, 26, 27), aura_slot=27),
        "natal_soul_avatar": dict(variant="sect_elder", skin_ramp=(20, 30, 31), hair_ramp=(30, 30, 31), cloth_ramp=(12, 13, 29, 31), halo=True, weapon="jian"),
        "player_yao_beast": dict(variant="player_yao_beast", cloth_ramp=(12, 13, 14, 15), hat="fox_ears", fox_tail=True),
        "player_sword_spirit": dict(variant="sword_sp", skin_ramp=(19, 30, 31), hair_ramp=(30, 30, 31), cloth_ramp=(12, 13, 14, 15), aura_slot=30, weapon="jian"),
        "player_jiangshi": dict(variant="jiangshi", skin_ramp=(18, 21, 22), cloth_ramp=(1, 2, 3, 4), hat="talisman"),
        "player_plant_spirit": dict(variant="player_plant_spirit", skin_ramp=(18, 20, 22), hair_ramp=(16, 18, 21), cloth_ramp=(16, 17, 18, 19), hat="lotus"),
        "player_automaton": dict(variant="auto", skin_ramp=(9, 28, 29), cloth_ramp=(8, 9, 28, 29), hat="visor", broad=True),
        "moss_jiangshi": dict(variant="jiangshi", skin_ramp=(16, 18, 20), cloth_ramp=(8, 9, 10, 11), hat="talisman"),
        "bronze_puppet": dict(variant="auto", skin_ramp=(16, 17, 28), cloth_ramp=(8, 9, 10, 11), hat="visor"),
    }

    existing = sorted(p.stem for p in SPRITES_DIR.glob("*.txt"))
    extra = [
        "silk_face_veil", "porcelain_fox_mask", "jade_bone_sculpting_salve",
        "folding_spirit_skiff", "wind_steed_bridle",
        "jade_imperial_capital_floor", "jade_imperial_capital_wall", "imperial_guard",
        "mind_sea_arena_floor", "mind_sea_arena_wall",
        "player_heart_demon", "natal_soul_avatar",
        "black_iron_shackles", "yao_blood_tub_essence",
        "thousand_faces_mask", "tianji_jade_scroll",
        "hundred_venom_gu_jar", "aged_spirit_wine", "jade_guqin_zither", "hallucinogenic_pill_slag",
        "overlay_mask_veil", "overlay_mask_fox", "overlay_hat_bamboo",
        "overlay_wep_sword", "overlay_wep_sabre", "overlay_wep_spear",
        "overlay_severed_arm", "overlay_extra_arm",
        "overlay_aura_golden", "overlay_aura_immortal", "overlay_aura_demonic", "overlay_aura_mad",
    ]
    all_names = sorted(set(existing) | set(extra))

    for name in all_names:
        if name in ("corpse_king", "elder_spirit_boar", "fallen_star_monarch", "astral_fiend"):
            cv = build_boss_96(name)
            hdr = f"96x96 V3.1 2x2 boss: {name}"
        elif name in ("ow_sect_gate", "ow_immortal_palace", "ancestral_spirit_tablet"):
            cv = build_tall_48x72(name)
            hdr = f"48x72 V3.1 tall structure: {name}"
        elif name.startswith("overlay_"):
            cv = build_overlay_48(name)
            hdr = f"48x48 V3.1 paperdoll overlay: {name}"
        elif name in humanoid_presets:
            cv = build_humanoid_48(**humanoid_presets[name])
            hdr = f"48x48 V3.1 character: {name}"
        else:
            cv = build_tile_48(name)
            hdr = f"48x48 V3.1 sprite: {name}"
        (SPRITES_DIR / f"{name}.txt").write_text(cv.to_txt(hdr), encoding="utf-8")
    print(f"wrote {len(all_names)} sprites to {SPRITES_DIR}")


# ---------------------------------------------------------------------------
# 4. 96x96 18-Slot Portrait Generator (`mods/core/portraits.toml`)
# ---------------------------------------------------------------------------
class RoleGrid:
    def __init__(self, w: int = 96, h: int = 96):
        self.w = w
        self.h = h
        self.g = [["."] * w for _ in range(h)]

    def set(self, x: int, y: int, ch: str) -> None:
        if 0 <= x < self.w and 0 <= y < self.h:
            self.g[y][x] = ch

    def rect(self, x: int, y: int, w: int, h: int, ch: str) -> None:
        for yy in range(y, y + h):
            for xx in range(x, x + w):
                self.set(xx, yy, ch)

    def disc(self, cx: float, cy: float, rx: float, ry: float, ch: str) -> None:
        for y in range(int(cy - ry - 1), int(cy + ry + 2)):
            for x in range(int(cx - rx - 1), int(cx + rx + 2)):
                if ((x - cx) / max(0.5, rx)) ** 2 + ((y - cy) / max(0.5, ry)) ** 2 <= 1.0:
                    self.set(x, y, ch)

    def line(self, x0: int, y0: int, x1: int, y1: int, ch: str) -> None:
        steps = max(abs(x1 - x0), abs(y1 - y0), 1)
        for i in range(steps + 1):
            x = int(round(x0 + (x1 - x0) * (i / steps)))
            y = int(round(y0 + (y1 - y0) * (i / steps)))
            self.set(x, y, ch)

    def cropped(self) -> tuple[int, int, str]:
        xs = [x for y in range(self.h) for x in range(self.w) if self.g[y][x] != "."]
        ys = [y for y in range(self.h) for x in range(self.w) if self.g[y][x] != "."]
        if not xs:
            return (0, 0, "")
        x0, x1 = min(xs), max(xs)
        y0, y1 = min(ys), max(ys)
        rows = ["".join(self.g[y][x0 : x1 + 1]) for y in range(y0, y1 + 1)]
        return (x0, y0, "\n".join(rows))


def add_part(
    out: list[str],
    pid: str,
    slot: str,
    rg: RoleGrid,
    weight: int = 2,
    sex: str = "any",
    min_age: int = 0,
    legend: str = "",
    mutation: str = "",
) -> None:
    x, y, pix = rg.cropped()
    out.append("[[portrait_part]]")
    out.append(f'id = "{pid}"')
    out.append(f'slot = "{slot}"')
    out.append(f"weight = {weight}")
    if sex != "any":
        out.append(f'sex = "{sex}"')
    if min_age > 0:
        out.append(f"min_age = {min_age}")
    if mutation:
        out.append(f'mutation = "{mutation}"')
    if legend:
        out.append(f"legend = {legend}")
    out.append(f"x = {x}")
    out.append(f"y = {y}")
    if not pix:
        out.append('pixels = ""\n')
    else:
        out.append("pixels = '''\n" + pix + "\n'''\n")


def emit_portraits_toml() -> None:
    lines: list[str] = [
        "# Character portraits: layered 96x96 18-slot pixel-art faces (V3.1), with L/R heterochromia ('E'/'e').",
        "[portrait_style]",
        "size = 96",
        "palette = [",
        '  "#14101c", # 0 outline ink',
        '  "#fbe6d0", "#f0c4a0", "#c48a68", # 1-3 fair porcelain skin',
        '  "#ebc296", "#cf9161", "#945c39", # 4-6 warm bronze skin',
        '  "#c48e62", "#986240", "#663d26", # 7-9 deep amber skin',
        '  "#3c3850", "#231f31", "#120f1a", # 10-12 obsidian hair',
        '  "#7e4d3a", "#563024", "#331912", # 13-15 chestnut hair',
        '  "#f0edf6", "#c4bfd0", "#878296", # 16-18 silver elder',
        '  "#f5f3ec", # 19 eye sclera',
        '  "#4e3222", # 20 iris: warm brown',
        '  "#242136", # 21 iris: ink black',
        '  "#4eb6c4", # 22 iris: glacier cyan-jade',
        '  "#c94d58", # 23 lips / carnelian ruby iris',
        '  "#2c496e", "#4670a0", # 24-25 indigo-azure cloth',
        '  "#e6be58", # 26 imperial gold accent / iris',
        '  "#7d2d3b", "#6e438a", # 27-28 crimson / amethyst',
        '  "#4b9972", # 29 emerald jade',
        '  "#d8e2ee", # 30 spirit frost',
        '  "#cf7474", # 31 scar / blush',
        "]",
    ]
    lines.extend([
        "outline = 0",
        "eye_white = 19",
        "lips = 23",
        "skin_tones = [[2,3,1], [5,6,4], [8,9,7], [30,17,16], [29,24,16], [26,5,1], [17,18,16]]",
        "human_skin_count = 3",
        "hair_colors = [[11,12,10], [14,15,13], [17,18,16], [24,12,25], [27,15,23], [29,12,30]]",
        "elder_hair = [17, 18, 16]",
        "elder_age = 55",
        "eye_colors = [20, 21, 22, 23, 26, 28, 29, 30]",
        "cloth_colors = [[25,24,26], [27,12,26], [29,24,26], [28,12,30], [30,17,22], [26,5,27], [10,12,26]]",
        "",
    ])

    # 1. aura
    add_part(lines, "aura_none", "aura", RoleGrid(), weight=3)
    for aid, leg in [("aura_jade_halo", "{ g = 29, q = 22 }"), ("aura_star_orbit", "{ g = 26, q = 30 }")]:
        rg = RoleGrid()
        for deg in range(0, 360, 12):
            rx = int(48 + 38 * math.cos(math.radians(deg)))
            ry = int(40 + 34 * math.sin(math.radians(deg)))
            rg.disc(rx, ry, 2.0, 2.0, "g" if deg % 24 == 0 else "q")
        add_part(lines, aid, "aura", rg, weight=1, legend=leg)

    # 2. body (Neck + Shoulders at y=58..96)
    for bid, broad in [("body_hanfu_grace", False), ("body_broad_martial", True)]:
        rg = RoleGrid()
        for y in range(56, 72):
            w = 10 if broad else 8
            rg.rect(48 - w, y, w * 2 + 1, 1, "S")
            rg.set(48 - w, y, "K")
            rg.set(48 + w, y, "K")
            rg.rect(48 + 2, y, w - 2, 1, "s")
            if y < 62:
                rg.rect(48 - w + 1, y, w * 2 - 1, 1, "s")
        for y in range(65, 96):
            hw = min(46, (22 if broad else 19) + (y - 65) * 2)
            for x in range(48 - hw, 48 + hw + 1):
                dx = abs(x - 48)
                v_open = max(0, (82 - y) // 2)
                if dx <= v_open and y < 82:
                    rg.set(x, y, "W" if dx == v_open else ("K" if dx == v_open - 1 else "S"))
                elif dx >= hw - 1:
                    rg.set(x, y, "K")
                elif x - 48 > hw - 10 or (y > 84 and (x + y) % 7 == 0):
                    rg.set(x, y, "c")
                else:
                    rg.set(x, y, "C")
        add_part(lines, bid, "body", rg, weight=2)

    # 3. neck (collar/lapel trim)
    for nid, style_c in [("neck_jade_lapel", "A"), ("neck_high_collar", "K")]:
        rg = RoleGrid()
        for y in range(64, 88):
            v = max(0, (82 - y) // 2) + 3
            rg.rect(48 - v - 1, y, 3, 1, style_c if y % 2 == 0 else "A")
            rg.rect(48 + v - 1, y, 3, 1, style_c if y % 2 == 0 else "A")
        add_part(lines, nid, "neck", rg, weight=2)

    # 4. hair_back
    add_part(lines, "hair_back_short", "hair_back", RoleGrid(), weight=1)
    for hbid, y_end, hw in [("hair_back_waist", 84, 24), ("hair_back_shoulder", 70, 23)]:
        rg = RoleGrid()
        for y in range(18, y_end):
            t = (y - 18) / max(1, y_end - 18)
            w = int(hw * (1.0 - 0.18 * t + 0.10 * math.sin(y / 10.0)))
            for x in range(48 - w, 48 + w + 1):
                if abs(x - 48) >= w - 1 or (y > y_end - 4 and (x % 4 == 0)):
                    rg.set(x, y, "K")
                elif abs(x - 48) >= w - 5:
                    rg.set(x, y, "r")
                else:
                    rg.set(x, y, "R")
        add_part(lines, hbid, "hair_back", rg, weight=2)

    # 5. ears
    for eid, pointed in [("ears_human", False), ("ears_spirit_pointed", True)]:
        rg = RoleGrid()
        for y in range(36, 46):
            rg.rect(25, y, 3, 1, "K" if y in (36, 45) else "S")
            rg.set(24, y, "K")
            rg.rect(68, y, 3, 1, "K" if y in (36, 45) else "s")
            rg.set(71, y, "K")
        if pointed:
            rg.line(25, 36, 20, 30, "K")
            rg.line(26, 36, 22, 32, "S")
            rg.line(71, 36, 76, 30, "K")
            rg.line(70, 36, 74, 32, "s")
        add_part(lines, eid, "ears", rg, weight=2 if not pointed else 1)

    # 6. face (Jaw/Skull 96x96)
    for fid, broad in [("face_oval_refined", False), ("face_angular_hero", True)]:
        rg = RoleGrid()
        for y in range(18, 63):
            t = (y - 18) / 44.0
            if t < 0.28:
                hw = int(round(12 + 9 * math.sin((t / 0.28) * (math.pi / 2))))
            elif t < 0.62:
                hw = 21 if not broad else 22
            else:
                u = (t - 0.62) / 0.38
                hw = int(round((22 if broad else 21) * (1.0 - 0.72 * (u ** 1.35))))
            for x in range(48 - hw, 48 + hw + 1):
                if x in (48 - hw, 48 + hw) or y >= 61:
                    rg.set(x, y, "K")
                elif x <= 48 - hw + 5 and y < 38:
                    rg.set(x, y, "H")
                elif x >= 48 + hw - 3 or (y > 50 and x > 53):
                    rg.set(x, y, "s")
                else:
                    rg.set(x, y, "S")
        add_part(lines, fid, "face", rg, weight=2)

    # 7. face_shade (Cheekbones / temple shadow)
    rg_fs = RoleGrid()
    for bx, by in [(30, 44), (31, 46), (62, 43), (63, 46), (64, 49)]:
        rg_fs.rect(bx, by, 3, 2, "s")
    rg_fs.rect(34, 24, 10, 4, "H")
    add_part(lines, "face_shade_chiseled", "face_shade", rg_fs, weight=2)
    add_part(lines, "face_shade_soft", "face_shade", RoleGrid(), weight=1)

    # 8. blush
    add_part(lines, "blush_none", "blush", RoleGrid(), weight=2)
    rg_bl = RoleGrid()
    for bx in (33, 59):
        rg_bl.rect(bx, 42, 4, 2, "b")
    add_part(lines, "blush_rose", "blush", rg_bl, weight=1, legend="{ b = 31 }")

    # 9. mouth
    for mid, mtype in [("mouth_calm", 0), ("mouth_smirk", 1), ("mouth_crimson", 2)]:
        rg = RoleGrid()
        if mtype == 0:
            rg.rect(44, 52, 9, 1, "K")
            rg.rect(45, 53, 7, 1, "M")
        elif mtype == 1:
            rg.line(43, 52, 52, 50, "K")
            rg.rect(45, 52, 5, 1, "M")
        else:
            rg.rect(44, 51, 8, 2, "M")
            rg.rect(44, 52, 8, 1, "K")
        add_part(lines, mid, "mouth", rg, weight=2)

    # 10. nose
    for nid, ntype in [("nose_refined", 0), ("nose_aquiline", 1)]:
        rg = RoleGrid()
        rg.line(47, 35, 47, 44, "H")
        rg.line(48, 35 if ntype == 0 else 33, 48, 44, "s")
        rg.rect(46, 44, 4, 1, "H")
        rg.rect(46, 45, 4, 1, "s")
        add_part(lines, nid, "nose", rg, weight=2)

    # 11. sclera (Left x=33..41, Right x=55..63, y=34..37)
    rg_sc = RoleGrid()
    for ex in (33, 55):
        rg_sc.rect(ex, 35, 9, 2, "W")
    add_part(lines, "sclera_bright", "sclera", rg_sc, weight=3)

    # 12. eyes (Left iris `'E'` at x=36..39, Right iris `'e'` at x=57..60 for heterochromia!)
    for eid, slit in [("eyes_phoenix_iris", False), ("eyes_slit_demon", True)]:
        rg = RoleGrid()
        for dy in (35, 36, 37):
            for dx in range(4):
                if dy == 37 and dx in (0, 3):
                    continue
                rg.set(36 + dx, dy, "E")
                rg.set(57 + dx, dy, "e")
        # Pupils & catchlight
        if slit:
            rg.line(37, 35, 37, 37, "K")
            rg.line(58, 35, 58, 37, "K")
        else:
            rg.rect(37, 35, 2, 2, "K")
            rg.rect(58, 35, 2, 2, "K")
        rg.set(36, 35, "W")
        rg.set(57, 35, "W")
        add_part(lines, eid, "eyes", rg, weight=3 if not slit else 1)

    # 13. lashes
    for lid, wing in [("lashes_clean", False), ("lashes_winged", True)]:
        rg = RoleGrid()
        rg.line(33, 34, 41, 34, "K")
        rg.line(55, 34, 63, 34, "K")
        if wing:
            rg.line(31, 32, 34, 34, "K")
            rg.line(62, 34, 65, 32, "K")
        add_part(lines, lid, "lashes", rg, weight=2)

    # 14. brows
    for bid, slant in [("brows_sword", -1), ("brows_gentle", 0)]:
        rg = RoleGrid()
        rg.line(32, 30 - slant, 42, 30 + slant, "R")
        rg.line(32, 31 - slant, 42, 31 + slant, "K")
        rg.line(54, 30 + slant, 64, 30 - slant, "R")
        rg.line(54, 31 + slant, 64, 31 - slant, "K")
        add_part(lines, bid, "brows", rg, weight=2)

    # 15. beard (min_age = 0 option required!)
    add_part(lines, "beard_clean", "beard", RoleGrid(), weight=3)
    rg_bd = RoleGrid()
    for y in range(54, 69):
        w = max(1, 6 - (y - 54) // 2)
        rg_bd.rect(48 - w, y, w * 2 + 1, 1, "R" if y < 61 else "r")
    rg_bd.line(42, 50, 48, 51, "K")
    rg_bd.line(48, 51, 54, 50, "K")
    add_part(lines, "beard_sage_goatee", "beard", rg_bd, weight=2, sex="male", min_age=30)

    # 16. mark (including required "mark_none", "mark_sword_sigil", "mark_jiangshi_talisman", "mark_scar")
    add_part(lines, "mark_none", "mark", RoleGrid(), weight=4)
    rg_scar = RoleGrid()
    rg_scar.line(34, 24, 43, 45, "z")
    rg_scar.line(35, 25, 42, 44, "K")
    add_part(lines, "mark_scar", "mark", rg_scar, weight=1, legend="{ z = 31 }")
    rg_sw = RoleGrid()
    rg_sw.line(48, 20, 48, 29, "y")
    rg_sw.rect(45, 25, 7, 2, "y")
    add_part(lines, "mark_sword_sigil", "mark", rg_sw, weight=0, legend="{ y = 22 }")
    rg_tal = RoleGrid()
    rg_tal.rect(44, 15, 9, 20, "p")
    rg_tal.rect(47, 19, 3, 12, "t")
    add_part(lines, "mark_jiangshi_talisman", "mark", rg_tal, weight=0, legend="{ p = 26, t = 23 }")

    # 17. hair_front (topknot, parted locks, sweeping bangs)
    for hid, bangs_style in [("hair_topknot_locks", 0), ("hair_swept_bangs", 1)]:
        rg = RoleGrid()
        # Cranium cap y=9..28
        for y in range(10, 27):
            t = (y - 10) / 16.0
            hw = int(round(14 + 10 * math.sin(t * math.pi / 2)))
            for x in range(48 - hw, 48 + hw + 1):
                if abs(x - 48) >= hw - 1 or y == 10:
                    rg.set(x, y, "K")
                elif y <= 14 and 36 <= x <= 54:
                    rg.set(x, y, "h")
                elif abs(x - 48) >= hw - 4:
                    rg.set(x, y, "r")
                else:
                    rg.set(x, y, "R")
        # Topknot crown bun
        rg.disc(48, 8, 7.0, 5.5, "R")
        rg.rect(42, 7, 13, 2, "A")
        # Side tendrils framing jawline
        for y in range(25, 56):
            rg.rect(25, y, 4, 1, "r")
            rg.rect(67, y, 4, 1, "r")
        if bangs_style == 1:
            rg.line(36, 18, 42, 31, "R")
            rg.line(48, 17, 46, 30, "h")
            rg.line(58, 18, 53, 30, "R")
        add_part(lines, hid, "hair_front", rg, weight=2)

    # 18. headwear (including required "head_fox_ears", "head_lotus_crown", "head_bronze_visor")
    add_part(lines, "head_none", "headwear", RoleGrid(), weight=3)
    rg_hd = RoleGrid()
    rg_hd.rect(41, 6, 15, 4, "A")
    rg_hd.line(38, 8, 59, 8, "K")
    add_part(lines, "head_jade_hairpin", "headwear", rg_hd, weight=2)

    rg_fox = RoleGrid()
    for sx in (-1, 1):
        bx = 48 + sx * 15
        for dy in range(14):
            w = max(2, 11 - dy * 7 // 10)
            rg_fox.rect(bx - w // 2, 16 - dy, w, 1, "R" if dy < 10 else "W")
            rg_fox.set(bx - w // 2, 16 - dy, "K")
            rg_fox.set(bx + w // 2, 16 - dy, "K")
    add_part(lines, "head_fox_ears", "headwear", rg_fox, weight=0)

    rg_lot = RoleGrid()
    for ox, oy in ((-8, 6), (8, 6), (0, 4)):
        rg_lot.disc(48 + ox, oy + 4, 5, 6, "g")
    add_part(lines, "head_lotus_crown", "headwear", rg_lot, weight=0, legend="{ g = 29 }")

    rg_vis = RoleGrid()
    rg_vis.rect(31, 22, 35, 16, "b")
    rg_vis.rect(33, 31, 11, 3, "g")
    rg_vis.rect(52, 31, 11, 3, "g")
    add_part(lines, "head_bronze_visor", "headwear", rg_vis, weight=0, legend="{ b = 26, g = 22 }")

    # Overlays (mutations matching existing deviations in portraits.toml)
    rg_o1 = RoleGrid()
    rg_o1.disc(38, 36, 3, 2, "y")
    rg_o1.disc(58, 36, 3, 2, "y")
    add_part(lines, "ov_ghost_sight", "overlay", rg_o1, weight=0, mutation="ghost_sight", legend="{ y = 22 }")

    rg_o2 = RoleGrid()
    for y in range(28, 56, 3):
        rg_o2.rect(34 + (y % 5), y, 4, 2, "z")
    add_part(lines, "ov_withered", "overlay", rg_o2, weight=0, mutation="withered_flesh", legend="{ z = 18 }")

    rg_o3 = RoleGrid()
    rg_o3.rect(34, 42, 4, 3, "b")
    rg_o3.rect(58, 42, 4, 3, "b")
    add_part(lines, "ov_bronze", "overlay", rg_o3, weight=0, mutation="bronze_skin", legend="{ b = 26 }")

    rg_o4 = RoleGrid()
    rg_o4.line(30, 52, 41, 66, "m")
    rg_o4.line(58, 56, 67, 70, "m")
    add_part(lines, "ov_cracked", "overlay", rg_o4, weight=0, mutation="cracked_meridians", legend="{ m = 23 }")

    PORTRAITS_TOML.write_text("\n".join(lines), encoding="utf-8")
    print(f"wrote 96x96 18-slot portraits to {PORTRAITS_TOML}")


if __name__ == "__main__":
    emit_all_sprites()
    emit_portraits_toml()
