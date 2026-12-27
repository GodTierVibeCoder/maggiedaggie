# Project Overview & Agent Instructions

## Vision
A systemic 2D top-down pixel-art roguelike in Rust inspired by *Caves of Qud*, *Dwarf Fortress*, and *Elin*. Supports starting as a single protagonist (with optional transition into colony management), or starting directly in colony-focus mode.
**Theme:** cultivation / wuxia -> xianxia mix, *Caves of Qud*-level weird, in an original Chinese-inspired world. Colony mode = founding a sect. Deep relationships, romance, family, and lineage are core pillars (see the design spec).

## Workspace Architecture (Cargo Workspace)
- `crates/sim_core`: Pure headless deterministic simulation using standalone `bevy_ecs = "0.20"`, `serde`, `toml`, and `rand_chacha`. **ZERO rendering, windowing, audio, or input imports allowed.**
- `crates/frontend`: Engine-agnostic UI state, menus, input routing, and biome-palette sprite indexing over `sim_core`.
- `crates/godot_bridge` + `godot/xianlu/`: **The Godot 4.8 front-end.** A GDExtension (`godot` crate) exposing `frontend`/`sim_core` to Godot 4 as the `XianluSim` class; the Godot project renders it with a 32-color biome palette shader and forwards input. Game rules never live in GDScript.
- `crates/music_tool` + `crates/sprite_tool`: Offline asset tooling for rendering the CC0 sampled soundtrack (`mods/core/music/*.ogg`) and handcrafted pixel sprites (`mods/core/sprites/*.png`).
- `mods/core/`: All base-game content (`28` `.toml` files + `524` handcrafted `.png` sprites + `9` `.ogg` soundtrack tracks). Base content uses the exact same TOML loader exposed to players for modding.

## Core Simulation Rules
1. **Pure ECS Composition:** No OOP class hierarchies. Build everything from flat components communicating via priority-ordered events.
2. **Unified Protagonist / Colony Control:** Never hardcode player-only mechanics. An entity is player-controlled only if it holds `DirectPlayerControl`; colony mode swaps control to `CommanderCursor` + `SettlementJobBoard` while characters run `ColonistAI`.
3. **Two-Tier World Ticking:**
   - *Active Chunk:* Full turn-by-turn tick simulation on a 2D grid (discrete stair/map transitions between floors and chunks).
   - *Background World:* Lightweight abstract ticks for off-screen settlements, faction wars, trade, economy, and history (*Dwarf Fortress* style).
4. **Visual Pragmatism:** Mutations and severed limbs apply lightweight sprite modifiers (overlay mask/tint/sub-sprite) when art tags exist, and **must always** fall back cleanly to explicit UI status badges so gameplay never blocks on missing sprites.

## Verification Command
After every code change in `sim_core`, run:
`cargo test --workspace`
All tests must use fixed `ChaCha8Rng` seeds for 100% deterministic reproduction.

## Key Reference Docs
- Codebase Rapid Lookup Index: @docs/CODEBASE_INDEX.md
- Design Specification: @docs/DESIGN_SPEC.md
- Milestone Roadmap: @docs/ACTION_ITEMS.md
