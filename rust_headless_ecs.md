---
trigger: always_on
description: "Enforces Rust headless ECS boundaries, TOML modding, deterministic RNG, and UI fallbacks"
---

# Rust & Simulation Invariants
- **Headless Boundary:** `crates/sim_core/Cargo.toml` must NEVER depend on `bevy` (full engine), `winit`, `wgpu`, or `bevy_render`. Only `bevy_ecs` and pure data crates are permitted.
- **Data-Driven Modding:** Never hardcode item stats, creature definitions, mutation numbers, or biome palettes in `.rs` files. Deserialize definitions from `mods/**/*.toml` with clear error messages so modders can edit plain text files easily.
- **Determinism:** Ban `rand::thread_rng()` and `HashMap` iteration order in `sim_core`. Always use `ChaCha8Rng` seeded from `WorldSeed` and ordered collections (`BTreeMap` / `BTreeSet`) so turn execution and save replays remain 100% deterministic.
- **32-Color Biome Palette:** Tile and entity rendering in `crates/godot_bridge` + `godot/xianlu` must constrain map colors to the active biome's 32-color palette definition loaded from `biomes.toml` (portraits use their dedicated 64-color palette).
- **Input & Anti-Grind Parity:** Every player action must be triggerable via keyboard shortcuts AND right-click tile/entity context menus. Keep Auto-Explore and Auto-Collect filter rules compatible whenever adding new item categories or hazards.
