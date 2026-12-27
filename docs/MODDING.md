# Modding Xianlu (仙路)

Every piece of game content in **Xianlu** (items, creatures, realms, cultivation methods, techniques, crafts, formations, factions, worlds, Heavenly Court offices, scenarios, and 32-color palettes) is loaded from TOML files under `mods/`. The base game itself is `mods/core/`, loaded with the exact same pipeline available to community mods.

**Contents:** [1. Mod Folder Layout & `mod.toml`](#1-mod-folder-layout--modtoml) | [2. Validation & Mod Report](#2-validation--in-game-mod-report--esc) | [3. Content Tables (`ModFile`)](#3-content-tables-modfile) | [4. Installing Mods (Desktop & Android)](#4-installing-mods-on-desktop--android)

## 1. Mod Folder Layout & `mod.toml`

Place each mod in its own folder under `mods/<folder>/`:

```text
mods/
  core/                  # Always loads first (28 TOMLs + 485 handcrafted PNG sprites)
    mod.toml
    biomes.toml
    ...
  my_mod/
    mod.toml             # Manifest (optional, recommended)
    my_content.toml      # Any number of .toml content files (sorted alphabetically)
    sprites/
      my_item.png        # Optional 48x48 PNG (96x96 2x2 bosses, transparent corners for ow_*)
```

### Manifest Format (`mod.toml`)

```toml
id = "my_mod"                         # lowercase ASCII letters, digits, and `_` only
name = "My Sect Expansion"
version = "1.0.0"
author = "Author Name"
description = "Short summary shown in the Mod Validation Report."
dependencies = ["core"]               # hard requirements; sorted strictly after listed mods
load_after = ["other_library_mod"]    # soft ordering hints (ignored if that mod is absent)
```

- **Dependency Resolution:** `core` always loads first, followed by remaining mods in topological order (`dependencies` + present `load_after`, breaking ties alphabetically by `id`).
- **Overriding Base Content:** Defining an entry with the same `id` as an earlier mod replaces the earlier entry and records an override note.
- **No-manifest drop-ins:** Folders without a `mod.toml` synthesize an automatic manifest depending on `core`.

## 2. Validation & In-Game Mod Report (`[` / Esc)

`ContentLoader` checks every `.toml` file, flags unknown fields (`#[serde(deny_unknown_fields)]`), missing cross-references (unknown materials, realms, biomes, factions, catalysts, skills), 32-color biome palettes, missing hard dependencies, and dependency cycles.

- Press **`[`** in-game (or open **System (`Esc`) -> Mod load & validation report**) to inspect loaded mods, overrides, and any errors.
- If a non-core mod has broken TOML or dangling references, the resilient loader (`load_mods_dir_resilient`) quarantines only the broken mod(s), keeps `core` and valid mods playable, and opens the **Mod Validation Report** at startup.

## 3. Content Tables (`ModFile`)

Any `.toml` content file (other than `mod.toml`) may combine any of the base tables used in `mods/core/`:

- `[[material]]`: Physical substances, liquids, durability/value modifiers.
- `[[item]]`: Weapons, armor (11 equipment slots), pills, manuals (`teaches_method`), scrolls (`teaches_technique`), storage (`carry_bonus`), formations (`deploys_formation`), seeds (`plants_herb`), constructs (`deploys_puppet`), and contract talismans (`tames_beast`).
- `[[creature]]`: Entities with `max_hp`, `speed`, `damage = [min, max]`, `faction`, `ai` (`none | neutral | hostile`), `body`, `realm`, `method`, `techniques`, and `tags` (e.g. `["guardian"]`).
- `[[biome]]`: Dungeons (`kind = "realm"`) or towns/sects (`kind = "settlement"` with `leads_to`), each requiring an exact 32-color hex `palette` matching palette slot conventions (`0..7` darks, `8..15` terrain, `16..23` organics, `24..31` accents/UI). Set `spawn_weight = 0` on overworld-only biomes so default starter rolls stay scoped.
- `[[body_plan]]`, `[[mutation]]`: External equipment slots, `internal = true` meridians/dantian, and qi-deviation mutations.
- `[[realm]]`, `[[cultivation_method]]`, `[[technique]]`, `[[grade]]`, `[[quality]]`: Mortal and Immortal cultivation stages, martial skills, rarity grades, and crafting quality tiers.
- `[[personality_trait]]`, `[[dialogue]]`, `[[spirit_root]]`, `[[physique]]`, `[[dao]]`, `[[scenario]]`: NPC personalities, conversation pools, lineages, Dao laws, and starting scenarios/origins.
- `[[recipe]]`, `[[enchantment]]`, `[[formation]]`, `[[furniture]]`: Crafting/alchemy recipes, inscriptions, map arrays, and placeable props/stations.
- `[[faction]]`, `[[world]]`, `[[office]]`: Factions and rivalries, cosmological planes (time ratios, qi density, biome/faction lists), and Heavenly Court / Imperial offices.
- `palettes.toml`, `portraits.toml`, `names.toml`, `worldgen.toml`, `autocollect.toml`: Master 32-color/64-color palette definitions, `96x96` portrait layers, procedural name pools, worldgen tuning, and default auto-collect rules.

See [`mods_examples/crimson_gourd_sect/`](../mods_examples/crimson_gourd_sect/) for a ready-to-copy example mod.

## 4. Installing Mods on Desktop & Android

- **Desktop (Windows / Linux / macOS):** Place your mod folder inside `mods/` beside the game executable (or pass `--mods=<path>` via CLI).
- **Android:** Place mod folders inside `Android/data/com.nubyll.xianlu/files/mods/` (auto-synced on startup), **or** open **Settings -> Mods & Saves -> Import `.toml`** (file picker or clipboard paste) to install directly into `user://mods/`.
- **Sprite Recoloring:** Every pixel in `sprites/*.png` automatically snaps to the nearest slot in `palettes.toml` (`reference`) and renders in the active biome's 32-color palette. Use transparent corners (`alpha = 0`) on overworld landmark (`ow_*`) sprites so roads and terrain show cleanly underneath.
