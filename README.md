# Xianlu (仙路)

A systemic 2D top-down pixel-art cultivation & martial-world roguelike in Rust + Godot 4.8, set in an original Chinese-inspired world. Temper your body, condense qi, survive qi deviations, earn sworn siblings and blood enemies, raise heirs, run playable sect entrance trials, found a sect, and ascend through the Immortal Realm. Inspired by *Caves of Qud*, *Dwarf Fortress*, *Elin*, *Crusader Kings*, and wuxia/xianxia fiction.

- **Latest Release:** **`v0.5.30`** (Windows `x86_64`, Linux / Steam Deck `x86_64`, macOS Universal `.app`, Android `arm64`/`x86_64` `.apk`)
- **Play / Download:** https://nubyll.itch.io/xianlu
- **Community Discord:** https://discord.gg/2wW9WBNRtT
- **Documentation Hub:** [docs/README.md](docs/README.md)

---

## Workspace Layout

| Path | What lives there |
| :--- | :--- |
| `crates/sim_core` | Headless, deterministic simulation (`bevy_ecs = "0.20"`, `ChaCha8Rng`). Zero rendering/input/audio imports. |
| `crates/frontend` | Engine-agnostic UI state, menus, input routing, studio JSON view-models, and biome-palette sprite indexing. |
| `crates/godot_bridge` | GDExtension (`godot` crate) exposing `frontend` / `sim_core` to Godot 4.8 as the `XianluSim` class. |
| `godot/xianlu` | Godot 4.8 front-end: 32-color biome palette shader, 10 split-pane studios, HUD, touch controls & SFX. |
| `crates/sprite_tool` | Palette-indexed sprite & portrait preview generator. |
| `mods/core` | Base-game content (`28` `.toml` files + `327` embedded pixel-art PNGs), loaded via the player modding pipeline. |
| `docs/` | Organized guides, roadmap, active plan & architecture docs, see [docs/README.md](docs/README.md). |

---

## Playing & Packaging

- **Download:** Grab the build for your platform from [itch.io](https://nubyll.itch.io/xianlu) or [GitHub Releases](https://github.com/GodTierVibeCoder/maggiedaggie/releases/tag/v0.5.30).
  *(Note: `xianlu-macos-universal-*.zip` / `Xianlu.app` is for **macOS Desktop** only; iOS cannot run `.app` downloads directly from Files. Mobile play is on Android `.apk`.)*
- **Local Windows release package:**
  ```powershell
  powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -Itch -FileSuffix v0530
  ```
  Builds `godot_bridge.dll`, mirrors `dist\xianlu\`, compresses `dist\xianlu-win64-alpha-v0530.zip`, and refreshes the **Play Xianlu** shortcut. Cross-version saves live in `user://saves/` across all platforms.
- **Controls & Launch Flags:** See [docs/PLAYING.md](docs/PLAYING.md).

## Running from Source (Godot 4.8)

```powershell
cargo build -p godot_bridge          # builds target/debug/godot_bridge.dll
```

Then open `godot/xianlu/project.godot` in Godot 4.8 and press Play (`F5`). For headless verification:

```powershell
.\dist\xianlu\xianlu_console.exe --headless --quit-after 25
```

## Testing & Linting

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

All simulation tests use fixed `ChaCha8Rng` seeds for 100% deterministic reproduction (`335` integration + `50` unit tests passing in `v0.5.30`).

## Modding & Sprites

Drop a folder into `mods/` (Desktop) or `Android/data/com.nubyll.xianlu/files/mods` / **Settings -> Mods & Saves -> Import `.toml`** (Android). Every pixel in `mods/<mod>/sprites/*.png` (`48x48` standard, `96x96` `2x2` apex bosses, transparent corners for overworld landmarks) snaps to the active biome's 32-color palette automatically. See [docs/MODDING.md](docs/MODDING.md).

## License

MIT License - see [LICENSE](LICENSE).
