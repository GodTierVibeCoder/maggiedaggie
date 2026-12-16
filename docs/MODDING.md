# Modding Xianlu (仙路)

Every piece of game content in **Xianlu**—items, creatures, realms, cultivation methods, techniques, crafts, formations, factions, worlds, Heavenly Court offices, and 32-color palettes—is loaded from TOML files under `mods/`. The base game itself is `mods/core/`, loaded with the exact same pipeline available to community mods.

---

## 1. Mod Folder Layout & `mod.toml`

Place each mod in its own folder under `mods/<folder>/`:

```text
mods/
  core/                  # Always loads first
    mod.toml
    biomes.toml
    ...
  my_mod/
    mod.toml             # Manifest (optional, recommended)
    my_content.toml      # Any number of .toml content files (sorted alphabetically)
    sprites/
      my_item.png        # Optional 24x24 PNG sprites mapped to the reference palette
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

---

## 2. Validation & In-Game Mod Report (`[` / Esc)

`ContentLoader` checks every `.toml` file, detects unknown fields (`#[serde(deny_unknown_fields)]`), missing cross-references (unknown materials, realms, biomes, factions, catalysts, skills), 32-color biome palettes, missing hard dependencies, and dependency cycles.

- Press **`[`** in-game (or open **System `Esc` → Mod load & validation report**) to view loaded mods, overrides, and any errors.
- If an optional non-core mod has broken TOML or dangling references, Xianlu's resilient loader (`load_mods_dir_resilient`) quarantines only the broken mod(s), keeps `core` and valid mods playable, and opens the **Mod Validation Report** automatically at startup.

---

## 3. Content Tables (`ModFile`)

Any `.toml` content file (other than `mod.toml`) may combine any of these tables:

- `[[material]]`: Physical substances, liquids, durability/value modifiers.
- `[[item]]`: Weapons, armor (`equip = "hand" | "body" | "head" | ...`), pills, manuals (`teaches_method`), scrolls (`teaches_technique`), storage (`carry_bonus`), formations (`deploys_formation`), seeds (`plants_herb`), constructs (`deploys_puppet`), and contract talismans (`tames_beast`).
- `[[creature]]`: Entities with `max_hp`, `speed`, `damage = [min, max]`, `faction`, `ai` (`none | neutral | hostile`), `body`, `realm`, `method`, `techniques`, and `tags` (e.g. `["guardian"]`).
- `[[biome]]`: Dungeons (`kind = "realm"`) or towns/sects (`kind = "settlement"` with `leads_to`), each requiring an exact 32-color hex `palette` matching palette slot conventions (`0..7` darks, `8..15` terrain, `16..23` organics, `24..31` accents/UI). Set `spawn_weight = 0` on overworld-only biomes so default starter rolls stay scoped.
- `[[body_plan]]`: External equipment slots and `internal = true` meridians/dantian.
- `[[realm]]`: Mortal (`tier = "mortal"`) and Immortal (`tier = "immortal"`) cultivation stages, lifespan, qi caps, and breakthrough rates.
- `[[cultivation_method]]`, `[[technique]]`, `[[grade]]`, `[[quality]]`: Progression, martial skills, item rarity grades.
- `[[personality_trait]]`, `[[dialogue]]`, `[[spirit_root]]`, `[[physique]]`, `[[dao]]`: NPC personalities, lineages, and Dao comprehension.
- `[[recipe]]`, `[[enchantment]]`, `[[formation]]`: Alchemy/forging recipes (`craft_discipline`), weapon/armor inscriptions, map arrays (`spirit_gathering | defensive_ward | lightning_trap | teleport_beacon`).
- `[[faction]]`: Jianghu and Immortal Court factions (`goal = "righteous_order" | "dominate" | "wealth_and_trade" | "secluded_dao" | "plunder"`, `rivals`, `allies`).
- `[[world]]`: Mortal/Immortal cosmological planes with `time_ratio`, `qi_density_percent`, `max_realm`, `biomes`, `factions`.
- `[[office]]`: Heavenly Court ministries, required realm/merit, stipends, and edicts.

See [`mods_examples/crimson_gourd_sect/`](../mods_examples/crimson_gourd_sect/) for a complete ready-to-copy example mod.
