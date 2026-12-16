# Xianlu

*(working title)* A systemic 2D top-down pixel-art cultivation roguelike in Rust, set in a strange
Chinese-inspired world of our own. Temper your body, condense qi, survive qi deviations, make sworn
siblings and blood enemies, fall in love, raise heirs, found a sect. Inspired by *Caves of Qud*,
*Dwarf Fortress*, *Elin* and wuxia/xianxia fiction. See the [design spec](docs/DESIGN_SPEC.md).

## Layout

| Path | What lives there |
| --- | --- |
| `crates/sim_core` | Headless, deterministic simulation (`bevy_ecs` only). All game rules. |
| `crates/client` | Bevy presentation layer: rendering, keyboard + mouse input, UI. |
| `mods/core` | Base-game content as TOML, loaded with the same loader mods use. |
| `docs/` | [Design spec](docs/DESIGN_SPEC.md) and [milestone roadmap](docs/ACTION_ITEMS.md). |

## Godot front-end (in progress)

The game is moving to a **Godot 4** front-end. The rules stay in Rust (`sim_core`); the
`godot_bridge` crate is a GDExtension that exposes them to Godot as the `XianluSim` class.

```sh
cargo build -p godot_bridge          # builds target/debug/godot_bridge.dll
```

Then open `godot/xianlu/project.godot` in Godot 4.8 and press Play (F5). The extension is
registered in `godot/xianlu/xianlu.gdextension`; rebuild the crate after Rust changes (the
editor hot-reloads it). Headless screenshot check:
`Godot_console.exe --path godot/xianlu -- --seed=1234 --screenshot=target/godot_shot.png`.

## Playing a test build

- **Download:** every push to `main` publishes a Windows build as the rolling
  [latest pre-release](https://github.com/GodTierVibeCoder/maggiedaggie/releases/tag/latest):
  unzip `xianlu-windows.zip` and run `xianlu.exe`.
- **Local:** `powershell -ExecutionPolicy Bypass -File scripts\package.ps1` builds a release into
  `dist\xianlu` and refreshes the **Play Xianlu** shortcut in the project folder.
  Saves in `dist\xianlu\saves` survive rebuilds.
- The window title shows the build (commit + date). Controls: [docs/PLAYING.md](docs/PLAYING.md).

## Running from source

```sh
cargo run -p client                      # random seed
cargo run -p client -- --seed 1234       # reproducible world
cargo run -p client -- --biome fallen_immortal_ruins
```

Controls: move with WASD + Q/E/Z/C, arrows, vi-keys (hjklyubn) or numpad; wait with `.` / Space;
`g` pick up, `i` inventory, `f` character profile, `m` meditate, `v` cultivation menu, `1`-`9`
techniques, `>` / `<` stairs, `o` auto-explore, `p` auto-collect rules;
`x` enters look mode (`x` inspect, `t` travel, Enter opens the action menu); right-click any tile for
its context menu; F2 save, F3 load, Esc system menu, F5 new world.

Options: `--seed <n>`, `--biome <id>`, `--load` (start from the quicksave), `--permadeath` (the save
is deleted when you die), `--profile` (open the profile screen), `--screenshot <png>` (render, save a
screenshot, exit).

## Testing

```sh
cargo test --workspace
```

All simulation tests use fixed seeds, so runs are bit-for-bit reproducible.

## Modding

Drop a folder into `mods/` containing any number of `.toml` files. Each file may define
`[[item]]`, `[[creature]]`, `[[mutation]]`, `[[material]]`, `[[biome]]`, `[[body_plan]]`,
`[[name_pool]]` and `[[palette]]` tables (see `mods/core` for every field). `core` loads first,
other mods alphabetically; reusing an `id` overrides it. Load errors list the file and the
problem, and all problems are reported at once.

### Sprites

Put PNGs in `mods/<mod>/sprites/`. A sprite's key is its file name (`lantern_moth.png` is used by
the creature `lantern_moth`; terrain uses `<biome>_floor`, `<biome>_wall`, `stairs_down`). Any
colors work: every pixel is snapped to the nearest slot of the `reference` palette and drawn with
the active biome's color for that slot, so sprites recolor per biome and never break the 32-color
rule. Missing sprites fall back to glyphs.

The base art is authored as text grids in `art/sprites/*.txt` (one character per pixel: `.` is
transparent, `0`-`9`/`a`-`v` are palette slots 0-31). Rebuild the PNGs and preview sheets with:

```sh
cargo run -p sprite_tool
```
