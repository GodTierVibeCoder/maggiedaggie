"""Generate V4 native 48x48 architectural tile sprites, 48x48 material-tintable furniture
(painted with cloth_ramp slots 12..15 for `mat_ramp_*`), harvestable nodes, and crafting materials.

Uses `SlotCanvas` from `generate_v3_1_art.py`, writes `art/sprites/*.txt`, and relies on
`cargo run -p sprite_tool` to compile all PNGs into `mods/core/sprites/`.
"""

from __future__ import annotations

from pathlib import Path
from generate_v3_1_art import SPRITES_DIR, SlotCanvas, hval

M0, M1, M2, M3 = 12, 13, 14, 15


def save_sprite(key: str, canvas: SlotCanvas) -> None:
    out = SPRITES_DIR / f"{key}.txt"
    out.write_text(canvas.to_txt(f"v4 {key}"), encoding="utf-8")


# ---------------------------------------------------------------------------
# 1. Architectural Tiles (48x48)
# ---------------------------------------------------------------------------
def build_tile_window() -> SlotCanvas:
    c = SlotCanvas(48, 48)
    # Stone sill top & bottom + timber frame + jade-sky lattice panes
    c.rect(0, 0, 48, 48, 4)
    c.rect(2, 2, 44, 44, 8)
    c.rect(4, 4, 40, 40, 30)
    # Lattice muntins
    for x in (14, 24, 34):
        c.rect(x - 1, 4, 3, 40, 9)
    for y in (14, 24, 34):
        c.rect(4, y - 1, 40, 3, 9)
    # Glass diagonal shimmer
    for i in range(6, 38, 4):
        c.set(i, i, 31)
        c.set(i + 1, i, 31)
    # Heavy stone bottom sill
    c.rect(0, 38, 48, 10, 6)
    c.rect(0, 38, 48, 2, 15)
    return c


def build_tile_paved_road() -> SlotCanvas:
    c = SlotCanvas(48, 48)
    c.rect(0, 0, 48, 48, 8)
    for row_idx, y0 in enumerate(range(0, 48, 12)):
        off = 8 if row_idx % 2 == 1 else 0
        for x0 in range(-off, 48, 16):
            bw, bh = 15, 11
            tone = 10 if (row_idx + (x0 // 16)) % 3 == 0 else (9 if (hval("road", x0, y0) & 1) == 0 else 11)
            c.rect(x0 + 1, y0 + 1, bw - 1, bh - 1, tone)
            c.rect(x0 + 1, y0 + 1, bw - 1, 1, 14)
    return c


def build_tile_wood_floor() -> SlotCanvas:
    c = SlotCanvas(48, 48)
    c.rect(0, 0, 48, 48, 8)
    for row, y0 in enumerate(range(0, 48, 8)):
        plank = 10 if row % 2 == 0 else 9
        c.rect(0, y0, 48, 7, plank)
        c.rect(0, y0, 48, 1, 11)
        seam = 24 if row % 2 == 0 else 12
        c.rect(seam, y0, 1, 7, 1)
        c.set(seam + 2, y0 + 3, 28)
        c.set(seam - 2 if seam >= 4 else 40, y0 + 3, 28)
    return c


def build_tile_jade_floor() -> SlotCanvas:
    c = SlotCanvas(48, 48)
    c.rect(0, 0, 48, 48, 16)
    for y0 in (0, 24):
        for x0 in (0, 24):
            c.rect(x0 + 1, y0 + 1, 22, 22, 17 if (x0 ^ y0) == 0 else 18)
            c.rect(x0 + 2, y0 + 2, 20, 1, 20)
            c.rect(x0 + 2, y0 + 2, 1, 20, 20)
            c.set(x0 + 12, y0 + 12, 21)
    return c


def build_tile_bridge() -> SlotCanvas:
    c = SlotCanvas(48, 48)
    c.rect(0, 0, 48, 48, 30)  # water glimpsed beneath edges
    c.rect(0, 4, 48, 40, 8)
    for x in range(0, 48, 6):
        c.rect(x, 6, 5, 36, 10 if (x // 6) % 2 == 0 else 11)
        c.rect(x, 6, 5, 2, 28)
        c.rect(x, 40, 5, 2, 9)
    # Stone/bamboo handrails north & south
    c.rect(0, 2, 48, 4, 15)
    c.rect(0, 42, 48, 4, 14)
    for post in (4, 22, 40):
        c.rect(post, 0, 4, 7, 29)
        c.rect(post, 41, 4, 7, 28)
    return c


def build_tile_water(swift: bool, hot_spring: bool = False) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    base = 17 if hot_spring else (24 if not swift else 26)
    mid = 20 if hot_spring else (26 if not swift else 30)
    hi = 22 if hot_spring else 31
    c.rect(0, 0, 48, 48, base)
    for y in range(4, 46, 7):
        for x in range((y * 3) % 10, 44, 11 if swift else 14):
            w = 7 if swift else 5
            c.line(x, y, x + w, y + (1 if swift else 0), mid)
            if (x + y) % 3 == 0:
                c.line(x + 1, y - 1, x + 3, y - 1, hi)
    if hot_spring:
        # Swirling warm steam tendrils
        for sx in (10, 24, 36):
            c.line(sx, 36, sx + 2, 20, 23)
            c.line(sx + 2, 20, sx - 1, 8, 31)
    return c


# ---------------------------------------------------------------------------
# 2. Furniture (48x48, primary frame painted with M0..M3 for `mat_ramp_*`)
# ---------------------------------------------------------------------------
def build_furniture(kind: str) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    if kind == "furn_sawhorse":
        c.line(10, 38, 16, 18, M0)
        c.line(22, 38, 16, 18, M1)
        c.line(30, 38, 34, 18, M0)
        c.line(40, 38, 34, 18, M1)
        c.rect(8, 15, 32, 5, M2)
        c.rect(8, 15, 32, 2, M3)
        c.rect(14, 11, 20, 4, 28)  # log resting on top
    elif kind == "furn_carpentry":
        c.rect(8, 22, 32, 16, M0)
        c.rect(6, 14, 36, 9, M2)
        c.rect(6, 14, 36, 2, M3)
        c.rect(12, 11, 10, 3, 28)  # plane
        c.line(28, 18, 36, 10, 30)  # hand saw
        c.rect(36, 10, 4, 4, 26)
    elif kind == "furn_stonecutter":
        c.rect(8, 22, 32, 16, M0)
        c.rect(6, 15, 36, 8, M2)
        c.rect(14, 10, 14, 6, M3)
        c.line(30, 10, 36, 17, 30)  # chisel
    elif kind == "furn_smelter":
        c.disc(24, 26, 14, 13, M0)
        c.disc(24, 24, 11, 10, M2)
        c.rect(19, 8, 10, 8, M1)
        c.disc(24, 29, 5, 5, 26)
        c.disc(24, 30, 3, 3, 29)
    elif kind == "furn_anvil":
        c.rect(14, 34, 20, 6, M0)
        c.rect(17, 24, 14, 10, M1)
        c.rect(8, 16, 30, 8, M2)
        c.rect(34, 17, 8, 4, M3)
        c.rect(10, 16, 26, 2, 31)
    elif kind == "furn_drying_rack":
        c.rect(9, 10, 4, 30, M1)
        c.rect(35, 10, 4, 30, M1)
        c.rect(9, 12, 30, 3, M2)
        c.rect(9, 24, 30, 3, M2)
        for hx in (14, 21, 28, 33):
            c.rect(hx, 15, 3, 7, 19)
            c.rect(hx - 1, 27, 4, 6, 21)
    elif kind == "furn_alchemy_tripod":
        c.line(13, 40, 18, 28, M0)
        c.line(35, 40, 30, 28, M0)
        c.rect(22, 30, 4, 11, M1)
        c.disc(24, 22, 12, 10, M2)
        c.rect(16, 10, 16, 4, M3)
        c.disc(24, 35, 4, 3, 27)
        c.set(24, 35, 29)
    elif kind == "furn_loom":
        c.rect(8, 10, 4, 30, M1)
        c.rect(36, 10, 4, 30, M1)
        c.rect(8, 10, 32, 4, M2)
        c.rect(8, 28, 32, 4, M2)
        for x in range(13, 35, 3):
            c.line(x, 14, x, 28, 31 if x % 2 == 0 else 26)
    elif kind == "furn_inscription_desk":
        c.rect(8, 22, 32, 16, M0)
        c.rect(6, 14, 36, 9, M2)
        c.rect(12, 16, 16, 6, 31)  # scroll paper
        c.rect(30, 16, 5, 4, 1)    # inkstone
        c.line(33, 18, 38, 10, 26) # brush
    elif kind == "furn_cooking_hearth":
        c.rect(8, 16, 32, 24, M0)
        c.rect(10, 14, 28, 10, M2)
        c.disc(24, 16, 9, 5, 1)
        c.disc(24, 15, 7, 4, 3)  # wok
        c.rect(18, 28, 12, 10, 26)
        c.rect(20, 31, 8, 6, 29)
    elif kind == "furn_wine_vat":
        c.disc(24, 25, 12, 14, M1)
        c.rect(12, 18, 24, 3, M3)
        c.rect(12, 30, 24, 3, M3)
        c.disc(24, 13, 9, 3, M2)
        c.rect(21, 9, 6, 4, 26)
    elif kind in ("furn_bed", "furn_kang_bed", "furn_jade_bed"):
        c.rect(7, 10, 34, 30, M0)
        c.rect(9, 10, 30, 7, M2)
        if kind == "furn_jade_bed":
            c.rect(9, 17, 30, 21, 19)
            c.rect(11, 19, 26, 16, 22)
        elif kind == "furn_kang_bed":
            c.rect(9, 17, 30, 21, 25)
            c.rect(11, 23, 26, 13, 26)
            c.rect(18, 36, 12, 4, 28)  # hearth flue
        else:
            c.rect(9, 17, 30, 21, 31)
            c.rect(10, 23, 28, 14, 25)  # quilt
        c.rect(13, 16, 22, 5, 31)  # pillow
    elif kind == "furn_bath_tub":
        c.disc(24, 25, 15, 12, M1)
        c.disc(24, 23, 12, 9, 20)
        c.disc(24, 23, 9, 6, 30)
        c.line(18, 17, 19, 9, 31)
        c.line(29, 16, 27, 8, 31)
    elif kind in ("furn_chest", "furn_vault_chest"):
        c.rect(9, 17, 30, 21, M1)
        c.rect(9, 14, 30, 8, M2)
        c.rect(9, 22, 30, 2, 0)
        trim = 30 if kind == "furn_vault_chest" else 29
        c.rect(11, 14, 3, 24, trim)
        c.rect(34, 14, 3, 24, trim)
        c.rect(22, 20, 4, 6, 29)
    elif kind == "furn_medicine_cabinet":
        c.rect(10, 8, 28, 32, M0)
        for y in range(11, 36, 6):
            for x in range(12, 33, 6):
                c.rect(x, y, 5, 4, M2)
                c.set(x + 2, y + 2, 29)
    elif kind == "furn_tea_table":
        c.disc(24, 23, 12, 9, M2)
        c.rect(14, 30, 4, 9, M0)
        c.rect(30, 30, 4, 9, M0)
        c.disc(21, 22, 3, 3, 20)  # teapot
        c.set(28, 23, 31)
        c.set(25, 19, 31)
    elif kind == "furn_bookshelf":
        c.rect(8, 8, 32, 32, M0)
        for sy in (11, 20, 29):
            c.rect(10, sy, 28, 7, M1)
            for bx in range(11, 36, 4):
                c.rect(bx, sy + 1, 3, 6, 30 if (bx + sy) % 3 == 0 else (26 if bx % 2 == 0 else 21))
    elif kind == "furn_weapon_rack":
        c.rect(10, 10, 4, 30, M1)
        c.rect(34, 10, 4, 30, M1)
        c.rect(10, 18, 28, 3, M2)
        c.rect(10, 30, 28, 3, M2)
        c.line(16, 8, 16, 34, 30)
        c.line(24, 8, 24, 34, 31)
        c.line(32, 10, 32, 34, 29)
    elif kind == "furn_armor_stand":
        c.rect(22, 10, 4, 28, M1)
        c.rect(14, 36, 20, 4, M0)
        c.rect(15, 14, 18, 14, M2)
        c.rect(19, 10, 10, 5, M3)
    elif kind == "furn_pedestal":
        c.rect(12, 34, 24, 6, M0)
        c.rect(16, 20, 16, 14, M2)
        c.rect(13, 17, 22, 4, M3)
        c.disc(24, 11, 4, 4, 30)
        c.set(24, 10, 31)
    elif kind == "furn_wine_rack":
        c.rect(9, 10, 30, 28, M0)
        for ry in (14, 25):
            for rx in (13, 21, 29):
                c.disc(rx + 2, ry + 2, 3, 3, 26)
                c.set(rx + 2, ry, 29)
    elif kind == "furn_altar":
        c.rect(8, 22, 32, 16, M1)
        c.rect(6, 17, 36, 6, M2)
        c.rect(20, 8, 8, 10, 28)  # brass censer/tablet
        c.set(24, 6, 27)
    elif kind == "furn_screen":
        for p in (7, 18, 29):
            c.rect(p, 8, 10, 32, M1)
            c.rect(p + 1, 10, 8, 28, 31)
            c.line(p + 2, 32, p + 8, 18, 18)  # bamboo painting
    elif kind == "furn_lantern":
        c.rect(22, 18, 4, 22, M0)
        c.rect(16, 36, 16, 4, M1)
        c.disc(24, 14, 7, 8, 26)
        c.disc(24, 14, 4, 5, 29)
    elif kind == "furn_brazier":
        c.rect(12, 26, 24, 10, M1)
        c.line(14, 36, 10, 41, M0)
        c.line(34, 36, 38, 41, M0)
        c.disc(24, 22, 8, 5, 27)
        c.disc(24, 20, 5, 4, 29)
    elif kind == "furn_lion":
        c.rect(12, 33, 24, 7, M1)
        c.disc(24, 24, 10, 10, M2)
        c.disc(24, 15, 7, 6, M3)
        c.set(21, 14, 29)
        c.set(27, 14, 29)
    elif kind == "furn_bonsai":
        c.rect(14, 30, 20, 8, M1)
        c.line(24, 30, 20, 20, 9)
        c.line(20, 20, 29, 14, 9)
        c.disc(18, 16, 7, 5, 18)
        c.disc(28, 13, 8, 5, 20)
    elif kind == "furn_cage":
        c.rect(8, 8, 32, 4, M1)
        c.rect(8, 36, 32, 4, M1)
        for bx in range(10, 39, 5):
            c.rect(bx, 10, 2, 28, M2)
    elif kind == "furn_door":
        c.rect(10, 4, 28, 40, M1)
        c.rect(12, 6, 24, 36, M2)
        c.rect(15, 10, 18, 12, M3)
        c.rect(31, 23, 3, 4, 29)
    elif kind == "furn_door_open":
        c.rect(10, 4, 7, 40, M2)
        c.rect(11, 6, 5, 36, M3)
        c.rect(10, 4, 28, 3, M0)
    elif kind == "furn_trapdoor":
        c.rect(10, 12, 28, 24, M0)
        c.rect(12, 14, 24, 20, M2)
        c.rect(14, 18, 20, 2, M1)
        c.rect(14, 26, 20, 2, M1)
        c.disc(31, 23, 2, 2, 29)  # brass ring handle
    c.outline(0)
    return c


# ---------------------------------------------------------------------------
# 3. Harvestable Nodes & Two-Stage Items (48x48)
# ---------------------------------------------------------------------------
def build_node(kind: str) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    if kind == "node_tree":
        c.rect(20, 26, 8, 16, 9)
        c.rect(22, 26, 3, 16, 10)
        c.disc(24, 18, 15, 12, 17)
        c.disc(21, 14, 11, 8, 19)
        c.disc(27, 13, 8, 6, 21)
    elif kind == "node_bamboo":
        for x in (13, 22, 31):
            c.rect(x, 8, 4, 34, 18)
            c.rect(x + 1, 8, 2, 34, 20)
            for ny in (16, 25, 34):
                c.rect(x - 1, ny, 6, 2, 16)
        c.disc(16, 10, 7, 4, 21)
        c.disc(31, 12, 7, 4, 20)
    elif kind == "node_rock":
        c.disc(24, 28, 14, 11, M0)
        c.disc(22, 25, 11, 8, M2)
        c.disc(19, 22, 6, 4, M3)
    elif kind == "node_ore":
        c.disc(24, 28, 14, 11, 4)
        c.disc(22, 25, 10, 8, 6)
        for ox, oy in ((17, 22), (26, 20), (29, 28), (19, 31)):
            c.rect(ox, oy, 5, 4, M2)
            c.set(ox + 1, oy + 1, M3)
    elif kind == "node_jade":
        c.disc(24, 29, 13, 10, 5)
        for cx, cy, h in ((16, 24, 14), (23, 26, 18), (30, 25, 13)):
            c.rect(cx, cy - h // 2, 5, h, 19)
            c.rect(cx + 1, cy - h // 2 + 1, 2, h - 2, 22)
    c.outline(0)
    return c


def build_item(kind: str) -> SlotCanvas:
    c = SlotCanvas(48, 48)
    if kind == "item_plank":
        c.rect(8, 18, 32, 10, M1)
        c.rect(8, 18, 32, 4, M2)
        c.rect(8, 18, 32, 1, M3)
    elif kind == "item_stone_block":
        c.rect(12, 14, 24, 20, M1)
        c.rect(14, 14, 20, 6, M3)
    elif kind == "item_ingot":
        c.rect(11, 22, 26, 10, M1)
        c.rect(14, 16, 20, 7, M3)
    elif kind == "item_cloth_bolt":
        c.rect(10, 16, 28, 16, M2)
        c.disc(38, 24, 4, 8, M3)
        c.disc(38, 24, 2, 4, M0)
    elif kind == "item_furniture_kit":
        c.rect(10, 12, 28, 24, M1)
        c.rect(12, 14, 24, 20, M2)
        c.line(12, 14, 36, 34, 28)
        c.line(36, 14, 12, 34, 28)
        c.rect(10, 12, 28, 3, M3)
    elif kind == "item_ticket":
        c.rect(10, 15, 28, 18, 29)
        c.rect(12, 17, 24, 14, 31)
        c.rect(16, 21, 16, 6, 26)
    c.outline(0)
    return c


def main() -> None:
    SPRITES_DIR.mkdir(parents=True, exist_ok=True)
    save_sprite("tile_window", build_tile_window())
    save_sprite("tile_paved_road", build_tile_paved_road())
    save_sprite("tile_wood_floor", build_tile_wood_floor())
    save_sprite("tile_jade_floor", build_tile_jade_floor())
    save_sprite("tile_bridge", build_tile_bridge())
    save_sprite("tile_canal_water", build_tile_water(swift=False))
    save_sprite("tile_swift_river", build_tile_water(swift=True))
    save_sprite("tile_hot_spring", build_tile_water(swift=False, hot_spring=True))

    for k in (
        "furn_sawhorse", "furn_carpentry", "furn_stonecutter", "furn_smelter",
        "furn_anvil", "furn_drying_rack", "furn_alchemy_tripod", "furn_loom",
        "furn_inscription_desk", "furn_cooking_hearth", "furn_wine_vat",
        "furn_bed", "furn_kang_bed", "furn_jade_bed", "furn_bath_tub",
        "furn_chest", "furn_vault_chest", "furn_medicine_cabinet",
        "furn_tea_table", "furn_bookshelf", "furn_weapon_rack", "furn_armor_stand",
        "furn_pedestal", "furn_wine_rack", "furn_altar", "furn_screen",
        "furn_lantern", "furn_brazier", "furn_lion", "furn_bonsai",
        "furn_cage", "furn_door", "furn_door_open", "furn_trapdoor",
    ):
        save_sprite(k, build_furniture(k))

    for k in ("node_tree", "node_bamboo", "node_rock", "node_ore", "node_jade"):
        save_sprite(k, build_node(k))

    for k in (
        "item_plank", "item_stone_block", "item_ingot",
        "item_cloth_bolt", "item_furniture_kit", "item_ticket",
    ):
        save_sprite(k, build_item(k))
    print("Generated all V4 tile, furniture, node, and material sprites in art/sprites/.")


if __name__ == "__main__":
    main()
