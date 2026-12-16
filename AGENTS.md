# Project Overview & Agent Instructions

## Vision
A systemic 2D top-down pixel-art roguelike in Rust inspired by *Caves of Qud*, *Dwarf Fortress*, and *Elin*. Supports starting as a single protagonist (with optional transition into colony management), or starting directly in colony-focus mode.
**Theme:** cultivation / wuxia → xianxia mix, *Caves of Qud*-level weird, in an original Chinese-inspired world. Colony mode = founding a sect. Deep relationships, romance, family and lineage are core pillars (see the design spec).

## Workspace Architecture (Cargo Workspace)
- `crates/sim_core`: Pure headless deterministic simulation using standalone `bevy_ecs = "0.20"`, `serde`, `toml`, and `rand_chacha`. **ZERO rendering, windowing, audio, or input imports allowed.**
- `crates/client`: Presentation layer using `bevy = "0.20"`. Handles top-down tile rendering, 32-color biome palette shaders, keyboard-first input, right-click mouse context menus, and UI panels.
- `mods/core/`: All base-game content (`items.toml`, `creatures.toml`, `mutations.toml`, `materials.toml`, `biomes.toml`). Base content uses the exact same TOML loader exposed to players for modding.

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
- Design Specification: @docs/DESIGN_SPEC.md
- Milestone Roadmap: @docs/ACTION_ITEMS.md