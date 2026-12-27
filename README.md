# Xianlu (仙路)

A 2D top-down pixel-art cultivation roguelike built with Rust and Godot 4.8, set in an original Chinese-inspired world. You can start as a lone mortal with a rusty sword and a terrible breathing manual, or jump straight into founding a sect. Along the way you temper your body, condense qi, survive weird qi deviations, build rivalries and families, sneak into auctions and secret realms, run a sect from the ground up, and eventually fight your way into the Immortal Realm and the Heavenly Court.

Inspired by *Caves of Qud*, *Dwarf Fortress*, *Elin*, *Crusader Kings*, and wuxia/xianxia fiction.

- **Latest Version:** `v0.5.30` (Windows `x86_64`, Linux / Steam Deck `x86_64`, macOS Universal `.app` desktop, Android `.apk`)
- **Play / Download:** https://nubyll.itch.io/xianlu
- **Discord:** https://discord.gg/2wW9WBNRtT
- **Documentation Hub:** [docs/README.md](docs/README.md)

## Highlights in `v0.5.30`

- **Handcrafted pixel art, 5-material dark UI & sampled soundtrack:** 524 layered Aseprite sprites (including 15 live gear/mutation overlays and `96x96` `2x2` apex bosses), `96x96` 24-layer character portraits, a dark lacquer/silk/jade/vermilion/obsidian interface, and a 9-track CC0-sampled pentatonic soundtrack (`mods/core/music/*.ogg`) with tactile SFX synthesis and scrollable audio/performance controls.
- **Deep cultivation, martial choreography & custom arts:** 19 realms from Mortal to Immortal Monarch, 11 equipment slots with sets and procedural curios, 38 skills (`Lv.100` cap), 4 martial stances with *Qinggong* vaulting and weapon clashes, Nine-Grade Golden Core Crucible, *Biguan* seclusion, Torn Manuals (*Canjuan*), and a 5-Layer Custom Dao Forge with Qud-style VFX and shockwave rings.
- **Six playable non-human paths:** Play as a Spirit Beast, Sword Spirit, Plant Spirit, Yin Ghost/Jiangshi, Bronze Automaton, or a parasitic host-riding Heart Demon (Xinmo), backed by 5 hidden enclaves and disguised NPCs.
- **Living world, systemic meshing & organic events:** 16 origins, 32 scenarios, pre-embark World History Weaver, 3-tier Fog-of-Intel World Atlas with animated caravans/sieges/omens, Living Lore steles, procedural world events, Rainy Inns & yearly refreshing festivals, an interactive Jianghu Almanac & Duel Desk, a physical enterable `30x22` Grand Velvet Auction Hall, and a `38x24` 3-Wing Jade Imperial Palace.
- **Sects, overhauled legacy systems & upper realms:** Dedicated Sect Commander HUD (`F6`) where you can embody any disciple, Sect Treasury Coffer, Dongfu Estate & Spirit Vein dashboard (`F9`), Captives & Stronghold Cells (`F8`), Forbidden Organ Alchemy & Corpse Thralls (`Shift+P`), Oaths & Ancestral Lineage (`t`), Jianghu crime and 4-stage alarms, dynamic Titles and sticky Street Epithets, 4 full-size Immortal continents with 16 Mystical Clans, Cross-World Faith Decrees, a physical `36x22` Millennial Peach Banquet, and a `52x24` Living Diyu jailbreak.
- **Onboarding, storage & controls:** 20-chapter Tutorial Academy across 4 balanced tracks with hands-on pickups and pulsing gold button spotlights, 22 contextual Smart Dao Tips during real runs, inline `?` help buttons in every studio, a 45-entry searchable Dao Compendium (`9` tabs), unified Split-Pane Storage UI for pack/rings/world chests, and dedicated Controls & Mod Manager studios.

## Workspace Layout

| Path | What lives there |
| --- | --- |
| `crates/sim_core` | Headless deterministic simulation (`118` `.rs` files, `bevy_ecs = "0.20"`, `ChaCha8Rng`). Zero rendering, input, or audio imports. |
| `crates/frontend` | Engine-agnostic UI state, menus, input routing, studio view-models, and biome-palette sprite indexing (`24` `.rs` files). |
| `crates/godot_bridge` | GDExtension (`godot` crate) exposing `frontend` and `sim_core` to Godot 4.8 as `XianluSim` (`11` `.rs` files). |
| `godot/xianlu` | Godot 4.8 client: 32-color biome palette shader, studios, HUD, touch controls, and audio/SFX routing (`43` top-level / `62` total `.gd` files). |
| `crates/music_tool` | Offline CC0 sample-based pentatonic soundtrack renderer (`mods/core/music/*.ogg`). |
| `crates/sprite_tool` | Palette-indexed sprite checker and biome preview sheet generator. |
| `mods/core` | Base-game content (`28` `.toml` files + `524` handcrafted `.png` sprites + `9` `.ogg` soundtrack tracks), loaded through the same mod pipeline players use. |
| `docs/` | Player guides, modding docs, roadmap, design notes, and developer references. See [docs/README.md](docs/README.md). |

## Getting Started

### Playing
Download the build for your platform from [itch.io](https://nubyll.itch.io/xianlu).

Note for Apple users: `xianlu-macos-universal-*.zip` (`Xianlu.app`) is for **macOS Desktop** only. iOS cannot run `.app` downloads from the Files app; mobile play is on Android (`.apk`).

Cross-version saves live in `user://saves/` on every platform. See [docs/PLAYING.md](docs/PLAYING.md) for controls, touch HUD tips, and launch flags.

### Running from Source (Godot 4.8)

```powershell
cargo build -p godot_bridge
```

Open `godot/xianlu/project.godot` in Godot 4.8 and press `F5`. For a quick local Windows release package:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -Itch -FileSuffix v0530
```

For fast local iteration during development:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -FastRelease
```

### Testing & Linting

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Simulation tests use fixed `ChaCha8Rng` seeds (`657` passing workspace tests, plus `2` long-running soak/stress tests marked `#[ignore]`).

## Modding & Art

Drop a mod folder into `mods/` on desktop, or import `.toml` files directly in **Settings -> Mods & Saves** on Android. Every PNG in `mods/<mod>/sprites/` snaps cleanly to the active biome's 32-color palette. See [docs/MODDING.md](docs/MODDING.md) and [docs/ASEPRITE_WORKFLOW.md](docs/ASEPRITE_WORKFLOW.md).

## Development Note

AI tools were used during development to help look over code, graphics, and UI layouts. Game sprites are palette-indexed pixel art authored and exported through the Aseprite pipeline.

## License

MIT License. See [LICENSE](LICENSE).
