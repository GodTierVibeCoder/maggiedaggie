# maggiedaggie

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

## Running

```sh
cargo run -p client                      # random seed
cargo run -p client -- --seed 1234       # reproducible world
cargo run -p client -- --biome rust_ruins
```

Controls: move with WASD + Q/E/Z/C, arrows, vi-keys (hjklyubn) or numpad; wait with `.` / Space;
`x` enters look mode (`x` inspect, `t` travel, Enter opens the action menu); right-click any tile for
its context menu; F5 generates a new world.

## Testing

```sh
cargo test --workspace
```

All simulation tests use fixed seeds, so runs are bit-for-bit reproducible.

## Modding

Drop a folder into `mods/` containing any number of `.toml` files. Each file may define
`[[item]]`, `[[creature]]`, `[[mutation]]`, `[[material]]` and `[[biome]]` tables (see `mods/core`
for every field). `core` loads first, other mods alphabetically; reusing an `id` overrides it.
Load errors list the file and the problem, and all problems are reported at once.
