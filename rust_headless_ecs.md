---
trigger: always_on
description: "Enforces Rust headless ECS boundaries, TOML modding, deterministic RNG, and UI fallbacks"
---

# Rust & Simulation Invariants
- **Headless Boundary:** `crates/sim_core/Cargo.toml` must NEVER depend on `bevy` (full engine), `winit`, `wgpu`, or `bevy_render`. Only `bevy_ecs` and pure data crates are permitted.
- **Data-Driven Modding:** Never hardcode item stats, creature definitions, mutation numbers, or biome palettes in `.rs` files. Deserialize all definitions from `mods/**/*.toml` with clear error messages so modders can edit plain text files easily.
- **Determinism:** Ban `rand::thread_rng()` and `HashMap` iteration order in `sim_core`. Always use `ChaCha8Rng` seeded from `WorldSeed` and `BTreeMap` / `IndexMap` so turn execution and save replays remain 100% deterministic.
- **32-Color Biome Palette:** Tile and entity rendering in `crates/client` must constrain colors to the active biome's 32-color palette definition loaded from `biomes.toml`.
- **Input & Anti-Grind Parity:** Every player action must be triggerable via keyboard shortcuts AND right-click tile/entity context menus. Maintain compatibility with Auto-Explore and Auto-Collect filter rules whenever adding new item categories or hazards.