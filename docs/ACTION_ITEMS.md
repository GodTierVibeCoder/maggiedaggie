# Milestone Roadmap

Status legend: `[x]` done · `[~]` in progress · `[ ]` not started

## M0 — Foundations (vertical slice skeleton)
- [x] Cargo workspace: `crates/sim_core` (headless `bevy_ecs`), `crates/client` (`bevy`), `mods/core/`
- [x] Data-driven mod loader (`mods/<mod>/*.toml`, `core` loads first, others alphabetical, later mods override by id)
- [x] Content schemas: items, creatures, mutations, materials, biomes (32-color palette validated)
- [x] Deterministic RNG (`WorldSeed` → `ChaCha8Rng`), `BTreeMap` registries, no `HashMap` iteration
- [x] Tile grid + seeded rooms-and-corridors generator for the active chunk
- [x] Energy-based turn scheduler, `DirectPlayerControl` command input, movement, bump-attack, death
- [x] Priority-ordered `SimEvent` queue + message log
- [x] Simple hostile AI (chase if visible within range, otherwise seeded wander)
- [x] Determinism + rules tests with fixed seeds
- [x] Client: palette-constrained tile rendering, keyboard movement (WASD / arrows / vi / numpad), camera follow, HUD + log
- [x] Client: right-click context menu on tiles (walk toward / attack / inspect / wait) for keyboard parity

## M1 — Living Active Chunk
- [ ] Field of view + explored-tile memory (shadowcasting)
- [ ] Items on the ground, pickup / drop / inventory UI, equipment slots
- [ ] Stairs + discrete floor transitions; chunk persistence across visits
- [ ] Material properties on tiles (flammable, liquid, etc.) driven by `materials.toml`
- [ ] Inspect tooltip showing anatomy / status badges (Tier 2 fallback)
- [ ] Save / load (serde) + replay from seed + command log

## M2 — Anatomy & Mutations
- [ ] Body-part components (limbs, organs) defined in `creatures.toml`
- [ ] Limb severing, bleeding, prosthetics
- [ ] Mutation application from `mutations.toml` with stat modifiers & granted abilities
- [ ] Sprite modifier tags (overlay / tint / hide-layer) with guaranteed HUD badge fallback

## M3 — Automation / Anti-Grind
- [ ] Auto-Explore (pauses on hostiles, hazards, POIs)
- [ ] Auto-Collect rules (category, weight-to-value ratio, liquid type) configurable in UI and TOML

## M4 — Colony Mode
- [ ] `CommanderCursor` control mode + `SettlementJobBoard`
- [ ] `ColonistAI` job selection (haul, build, mine, craft)
- [ ] Protagonist → colony founding transition; Colony Focus world start
- [ ] Recipes / crafting from TOML

## M5 — Background World
- [ ] Overworld map + chunk addressing
- [ ] Abstract ticks: settlements, factions, trade, raids, history log
- [ ] Death & persistence world-gen toggle (permadeath / checkpoint / persistent continuation)

## M6 — Modding Polish
- [ ] Mod-supplied `.png` sprites auto-registered at startup
- [ ] Mod manifest (`mod.toml`) with load order / dependencies
- [ ] Validation report UI for broken mod files
