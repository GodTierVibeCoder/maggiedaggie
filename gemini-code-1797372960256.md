# Locked Design & Technical Specification

## 1. Gameplay Mode & World Structure
- **Playable Modes:** Unified Protagonist & Colony simulation. Players can start as a lone adventurer (and found/manage a colony later) OR start directly in Colony Focus mode.
- **Spatial Grid:** 2D top-down orthographic tile grids with discrete transitions for dungeon floors, stairs, and adjacent map zones.
- **Simulation Bubble:**
  - *Foreground:* Full entity/material/turn tick simulation inside the active loaded chunk.
  - *Background:* Abstract macro-simulation ticking off-screen colonies, factions, resource production, raids, and world history.
- **Death & Persistence Modes (World-Gen Toggle):**
  - *Classic Roguelike:* Strict permadeath.
  - *Persistent / Checkpoint:* Optional checkpoint saves OR persistent world continuation (new protagonist or surviving colonists continue in the same world state).

## 2. Art, Visuals & Audio-Visual Feedback
- **Perspective:** Top-down orthographic pixel-art tiles.
- **Color Constraint:** Strict **32-color palette per biome**, defined in TOML so biomes feel visually distinct and cohesive.
- **Mutations & Anatomy Representation:**
  - *Tier 1 (Visual):* Slight procedural sprite modifications (hide/tint limb layer or draw mutation overlay sprite if defined).
  - *Tier 2 (Guaranteed Fallback):* Explicit status/anatomy tags in inspect tooltips and HUD status bars whenever a custom sprite variant is absent.

## 3. Controls & Quality of Life
- **Input Hybrid:** Keyboard-first navigation (Vi-keys / Numpad / WASD + hotkeys) paired with full mouse support featuring **right-click context menus** on any tile, item, or creature.
- **Automation / Anti-Grind:** Built-in **Auto-Explore** (pauses on spotted hostiles/hazards/POIs) and customizable **Auto-Collect** rules (filter by item category, weight-to-value ratio, or liquid type).

## 4. Tech Stack & Modding
- **Language & Engine:** Rust Cargo workspace (`bevy_ecs` 0.20 headless core + `bevy` 0.20 client).
- **Easy Modding:** Drop-in folder structure (`mods/<mod_name>/*.toml`). Dropping a new `.toml` file and optional `.png` sprite into `mods/` automatically registers new items, mutations, recipes, or biomes at startup without recompiling Rust.