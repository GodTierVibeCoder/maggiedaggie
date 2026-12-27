# Xianlu Codebase Index

Quick navigation map for developers and contributors. Current snapshot: **`v0.5.30`** (`118` `sim_core` `.rs` files, `24` `frontend` `.rs` files, `11` `godot_bridge` `.rs` files, `1` `music_tool` `.rs`, `1` `sprite_tool` `.rs`, `43` top-level Godot `.gd` scripts / `62` recursive, `28` core `.toml` files, `524` handcrafted `.png` sprites, `9` CC0 `.ogg` soundtrack tracks).

## 1. Headless Simulation Core (`crates/sim_core/src/`)

Pure deterministic ECS (`bevy_ecs = "0.20"`, `ChaCha8Rng`, zero rendering/windowing/audio imports).

- **Entry, Tick Loop & Content (11):**
  [lib.rs](../crates/sim_core/src/lib.rs),
  [sim/mod.rs](../crates/sim_core/src/sim/mod.rs),
  [sim/spec.rs](../crates/sim_core/src/sim/spec.rs),
  [sim/views.rs](../crates/sim_core/src/sim/views.rs),
  [systems.rs](../crates/sim_core/src/systems.rs),
  [components.rs](../crates/sim_core/src/components.rs),
  [events.rs](../crates/sim_core/src/events.rs),
  [rng.rs](../crates/sim_core/src/rng.rs),
  [content/mod.rs](../crates/sim_core/src/content/mod.rs),
  [content/defs.rs](../crates/sim_core/src/content/defs.rs),
  [content/validate.rs](../crates/sim_core/src/content/validate.rs)
- **World, Mapgen, Travel & Geography (15):**
  [worldgen.rs](../crates/sim_core/src/worldgen.rs),
  [world_history.rs](../crates/sim_core/src/world_history.rs),
  [world_sim.rs](../crates/sim_core/src/world_sim.rs),
  [world_depth.rs](../crates/sim_core/src/world_depth.rs),
  [overworld_map.rs](../crates/sim_core/src/overworld_map.rs),
  [mapgen.rs](../crates/sim_core/src/mapgen.rs),
  [dungeon.rs](../crates/sim_core/src/dungeon.rs),
  [tactical_realms.rs](../crates/sim_core/src/tactical_realms.rs),
  [grid.rs](../crates/sim_core/src/grid.rs),
  [spatial.rs](../crates/sim_core/src/spatial.rs),
  [fov.rs](../crates/sim_core/src/fov.rs),
  [explore.rs](../crates/sim_core/src/explore.rs),
  [poi_directory.rs](../crates/sim_core/src/poi_directory.rs),
  [atlas_intel.rs](../crates/sim_core/src/atlas_intel.rs),
  [swimming.rs](../crates/sim_core/src/swimming.rs)
- **Procedural Events, Lore, Festivals, Inns & Sandbox Physics (10):**
  [proc_events.rs](../crates/sim_core/src/proc_events.rs),
  [proc_systems.rs](../crates/sim_core/src/proc_systems.rs),
  [lore_codex.rs](../crates/sim_core/src/lore_codex.rs),
  [wacky_mini.rs](../crates/sim_core/src/wacky_mini.rs),
  [chaos.rs](../crates/sim_core/src/chaos.rs),
  [goldmine.rs](../crates/sim_core/src/goldmine.rs),
  [ecology_phenomena.rs](../crates/sim_core/src/ecology_phenomena.rs),
  [festivals.rs](../crates/sim_core/src/festivals.rs),
  [teahouse.rs](../crates/sim_core/src/teahouse.rs),
  [main_saga.rs](../crates/sim_core/src/main_saga.rs)
- **Cultivation, Bodies, Martial Arts, Species & Combat (25):**
  [cultivation/mod.rs](../crates/sim_core/src/cultivation/mod.rs),
  [cultivation/crucible.rs](../crates/sim_core/src/cultivation/crucible.rs),
  [cultivation/keystones.rs](../crates/sim_core/src/cultivation/keystones.rs),
  [cultivation/tribulation.rs](../crates/sim_core/src/cultivation/tribulation.rs),
  [cultivation/techniques.rs](../crates/sim_core/src/cultivation/techniques.rs),
  [cultivation/views.rs](../crates/sim_core/src/cultivation/views.rs),
  [ascension_paths.rs](../crates/sim_core/src/ascension_paths.rs),
  [crucible_soul_depth.rs](../crates/sim_core/src/crucible_soul_depth.rs),
  [meridians.rs](../crates/sim_core/src/meridians.rs),
  [weiya.rs](../crates/sim_core/src/weiya.rs),
  [skills.rs](../crates/sim_core/src/skills.rs),
  [dao_creation.rs](../crates/sim_core/src/dao_creation.rs),
  [manuals.rs](../crates/sim_core/src/manuals.rs),
  [legacy_arts.rs](../crates/sim_core/src/legacy_arts.rs),
  [martial_arts.rs](../crates/sim_core/src/martial_arts.rs),
  [tactical_ai.rs](../crates/sim_core/src/tactical_ai.rs),
  [natal_alchemy.rs](../crates/sim_core/src/natal_alchemy.rs),
  [gu_worms.rs](../crates/sim_core/src/gu_worms.rs),
  [organs.rs](../crates/sim_core/src/organs.rs),
  [martial_medicine.rs](../crates/sim_core/src/martial_medicine.rs),
  [mishaps.rs](../crates/sim_core/src/mishaps.rs),
  [sealing.rs](../crates/sim_core/src/sealing.rs),
  [possession.rs](../crates/sim_core/src/possession.rs),
  [species.rs](../crates/sim_core/src/species.rs),
  [non_human_world.rs](../crates/sim_core/src/non_human_world.rs)
- **Items, Gear, Crafts, Housing & Surfaces (14):**
  [items.rs](../crates/sim_core/src/items.rs),
  [gear.rs](../crates/sim_core/src/gear.rs),
  [storage_stacking.rs](../crates/sim_core/src/storage_stacking.rs),
  [inventory_view.rs](../crates/sim_core/src/inventory_view.rs),
  [crafts.rs](../crates/sim_core/src/crafts.rs),
  [furniture/mod.rs](../crates/sim_core/src/furniture/mod.rs),
  [furniture/spawn.rs](../crates/sim_core/src/furniture/spawn.rs),
  [furniture/homestead.rs](../crates/sim_core/src/furniture/homestead.rs),
  [furniture/actions.rs](../crates/sim_core/src/furniture/actions.rs),
  [dongfu.rs](../crates/sim_core/src/dongfu.rs),
  [surfaces.rs](../crates/sim_core/src/surfaces.rs),
  [commerce/mod.rs](../crates/sim_core/src/commerce/mod.rs),
  [commerce/auctions.rs](../crates/sim_core/src/commerce/auctions.rs),
  [commerce/auction_hall.rs](../crates/sim_core/src/commerce/auction_hall.rs)
- **Sects, Factions, Empire, Heaven & Diyu (17):**
  [sect.rs](../crates/sim_core/src/sect.rs),
  [sect_politics.rs](../crates/sim_core/src/sect_politics.rs),
  [sect_trials.rs](../crates/sim_core/src/sect_trials.rs),
  [sect_commander.rs](../crates/sim_core/src/sect_commander.rs),
  [faction_wars.rs](../crates/sim_core/src/faction_wars.rs),
  [regional_factions.rs](../crates/sim_core/src/regional_factions.rs),
  [mortal_empire.rs](../crates/sim_core/src/mortal_empire.rs),
  [immortal.rs](../crates/sim_core/src/immortal.rs),
  [diyu_celestial.rs](../crates/sim_core/src/diyu_celestial.rs),
  [heaven_court_depth/mod.rs](../crates/sim_core/src/heaven_court_depth/mod.rs),
  [heaven_court_depth/clans.rs](../crates/sim_core/src/heaven_court_depth/clans.rs),
  [heaven_court_depth/worldgen.rs](../crates/sim_core/src/heaven_court_depth/worldgen.rs),
  [heaven_court_depth/runtime.rs](../crates/sim_core/src/heaven_court_depth/runtime.rs),
  [heaven_court_depth/actions.rs](../crates/sim_core/src/heaven_court_depth/actions.rs),
  [heaven_court_depth/banquet_raids.rs](../crates/sim_core/src/heaven_court_depth/banquet_raids.rs),
  [continuity.rs](../crates/sim_core/src/continuity.rs),
  [biaoju_caravan.rs](../crates/sim_core/src/biaoju_caravan.rs)
- **Social, Crime, Lineage, Code & Quests (14):**
  [social.rs](../crates/sim_core/src/social.rs),
  [family.rs](../crates/sim_core/src/family.rs),
  [living_bonds.rs](../crates/sim_core/src/living_bonds.rs),
  [oaths.rs](../crates/sim_core/src/oaths.rs),
  [companions.rs](../crates/sim_core/src/companions.rs),
  [nemesis.rs](../crates/sim_core/src/nemesis.rs),
  [captivity.rs](../crates/sim_core/src/captivity.rs),
  [crime_justice.rs](../crates/sim_core/src/crime_justice.rs),
  [duels.rs](../crates/sim_core/src/duels.rs),
  [jianghu_code.rs](../crates/sim_core/src/jianghu_code.rs),
  [wulin_assembly.rs](../crates/sim_core/src/wulin_assembly.rs),
  [quests.rs](../crates/sim_core/src/quests.rs),
  [tianji_scrolls.rs](../crates/sim_core/src/tianji_scrolls.rs),
  [titles_epithets.rs](../crates/sim_core/src/titles_epithets.rs)
- **Identity, Scenarios, Tutorials, Saves & Interaction (12):**
  [destiny.rs](../crates/sim_core/src/destiny.rs),
  [persona_stats.rs](../crates/sim_core/src/persona_stats.rs),
  [portrait.rs](../crates/sim_core/src/portrait.rs),
  [names.rs](../crates/sim_core/src/names.rs),
  [profile.rs](../crates/sim_core/src/profile.rs),
  [scenarios.rs](../crates/sim_core/src/scenarios.rs),
  [knowledge.rs](../crates/sim_core/src/knowledge.rs),
  [interact.rs](../crates/sim_core/src/interact.rs),
  [scene_popups.rs](../crates/sim_core/src/scene_popups.rs),
  [tutorial.rs](../crates/sim_core/src/tutorial.rs),
  [dev_sandbox.rs](../crates/sim_core/src/dev_sandbox.rs),
  [save.rs](../crates/sim_core/src/save.rs)

## 2. Frontend, Godot Bridge & Offline Asset Tools

- **`crates/frontend/src/` (`24` files):**
  - Core: `lib.rs`, `game.rs`, `input.rs`, `sprites.rs` (`Arc`-shared palette-indexed sprite library)
  - UI & Studios: `ui/mod.rs`, `ui/status.rs`, `ui/modals.rs`, `ui/profile_studio.rs`, `ui/tests.rs`, `ui/studios/` (`mod.rs`, `inventory.rs`, `crafting.rs`, `cultivation.rs`, `species_poi.rs`), `ui/studios_phase5.rs`, `ui/jianghu_studios/` (`mod.rs`, `natal_physician.rs`, `nemeses_tianji.rs`, `almanac_clan.rs`), `ui/world_sect_studios.rs`, `ui/heaven_court_studio.rs`
  - Context Menus: `ui/menus/mod.rs`, `ui/menus/execute.rs`, `ui/menus/execute_jianghu.rs`
- **`crates/godot_bridge/src/` (`11` files):**
  - `lib.rs` (main `XianluSim` GDExtension class)
  - `char_weaver.rs` (character creation, portraits, World Forge & custom sects)
  - `snapshots_atlas.rs` & `atlas_overlay.rs` (tiles/entities/palette buffers, HUD/tutorial/JIT tip JSON, World Atlas & overlays)
  - `saves_mods.rs` (multi-slot save manager, JSON import/export, external `.toml` mods & diagnostics)
  - `continuity_companions.rs` (death continuity, Diyu trial, retirement, Party Studio, Qi mishap/duel HUD badges)
  - `crime_justice.rs` (pickpocketing, alert/brig HUD, crime actions)
  - `music_synth.rs`, `music_v2.rs`, `sfx_synth.rs` (procedural audio & Karplus-Strong SFX synthesizers)
  - `view_models.rs` (`serde` view structs)
- **`crates/music_tool/src/main.rs` (`1` file):** Offline synthesizer/renderer for the CC0 sampled Wuxia soundtrack (`mods/core/music/*.ogg`).
- **`crates/sprite_tool/src/main.rs` (`1` file):** Offline pixel-art sprite validation & generation helper.

## 3. Godot 4.8 Front-End (`godot/xianlu/`, `43` top-level `.gd` scripts)

- **Core, Theme & Rendering:** `main.gd`, `cli_launcher.gd`, `ui_theme.gd` (shared LRU-bounded sprite icon cache), `map_renderer.gd` (7 granular perf toggles, LRU texture cache), `sfx.gd` (dual-deck crossfading, cached mod/music lookup, LRU SFX cache), `palette.gdshader`, `shockwave.gdshader`
- **Title, Creation & Settings:** `title_char_ui.gd` (title screen & 4-track 20-chapter Tutorial Academy), `char_wizard_ui.gd` + `char_wizard_world_forge.gd` (5-stage Character & World Forge Wizard + Origin Inspector), `settings_ui.gd` (6 card-grouped tabs: Display & Perf, Audio, Windows & HUD, Touch & D-Pad, Gameplay, Mods & Saves), `save_manager_ui.gd`
- **HUD, Modals & Navigation:** `status_modal_ui.gd` + `tutorial_hud_ui.gd` + `tutorial_guide_overlay.gd` (HUD, hotbars, Qi mishap/duel badges, opaque/mobile docked tutorial bar, pulsing gold button-level spotlight overlay across all studios, 22 Smart Dao Tips), `atlas_compendium_ui.gd` (3-tier World Atlas + 45-entry Dao Compendium + Tab `8` searchable Controls), `poi_finder_ui.gd`, `world_event_popup_ui.gd`, `ceremony_scene_popup_ui.gd`, `dev_sandbox_ui.gd`
- **Gameplay Studios:**
  - `inventory_bar_ui.gd` (Keep-Open Inventory drawer, Unified Split Storage UI, `Q1..Q4`, curios, sets)
  - `crafting_studio_ui.gd` (Crafting & Refinement Studio, craft-from-nearby-chest, `?` button)
  - `cultivation_studio_ui.gd`, `three_paths_scroll_ui.gd`, `dao_forge_ui.gd`, `species_studio_cards.gd` (5-tab Cultivation Studio, 5-Layer Dao Forge, Species & Kin / Xinmo, Golden Core Crucible, Biguan, Canjuan)
  - `trade_studio_ui.gd` (trade cart, haggle, auctions) & `dialogue_studio_ui.gd`
  - `bulletin_board_ui.gd` (Bulletin Boards & *Biaoju*) & `studio_hub_ui.gd` (Quests/System hubs)
  - `character_profile_ui.gd` (6-tab `Status [f]` + Titles/Epithets) & `vanity_mirror_ui.gd`
  - `companion_studio_ui.gd`, `death_continuity_ui.gd`, `crime_justice_ui.gd`
  - `jianghu_studios_ui.gd` + `dianxue_body_chart.gd` + `jianghu_studios_body_tabs.gd` + `jianghu_studios_world_tabs.gd` (modularized Natal/Forbidden Organs/Runaway Pills, Physician/Dianxue, Nemeses/Captives, Tianji, Almanac + interactive Duel Desk, Clan/Oaths/Disciples/Spirit Tablets)
  - `world_sect_studios_ui.gd`, `world_depth_cards.gd`, `sect_commander_ui.gd`, `architect_palette_ui.gd` (Dongfu Estate & Feng Shui dashboard)
  - `heaven_court_diyu_ui.gd`, `heaven_pixel_map_canvas.gd` (Heaven Court, Cross-World Faith Decrees, Past-Life Technique Unlocks, Living Diyu)

## 4. Base Mod Data (`mods/core/`, `28` `.toml` files + `524` `.png` sprites + `9` `.ogg` tracks)

- **TOML data (`28`):** `autocollect.toml`, `biomes.toml`, `bodies.toml`, `creatures.toml`, `cultivation.toml`, `daos.toml`, `dialogue.toml`, `enchantments.toml`, `factions.toml`, `formations.toml`, `furniture.toml`, `grades.toml`, `items.toml`, `materials.toml`, `mod.toml`, `mutations.toml`, `names.toml`, `offices.toml`, `palettes.toml`, `physiques.toml`, `portraits.toml`, `realms.toml`, `recipes.toml`, `scenarios.toml`, `spirit_roots.toml`, `traits.toml`, `worldgen.toml`, `worlds.toml`.
- **Music (`9` CC0 sampled `.ogg` tracks in `mods/core/music/`):** `boss.ogg`, `celestial.ogg`, `combat.ogg`, `dungeon.ogg`, `inn.ogg`, `peaceful.ogg`, `sect.ogg`, `title.ogg`, `wilderness.ogg`.

## 5. Verification & Preview CLI Flags

- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo build -p godot_bridge`
- `powershell -ExecutionPolicy Bypass -File scripts\package.ps1`
- `--dev-sandbox`: unlocks the `F12` Dev Playtest Sandbox UI inside Godot (`dev_sandbox.rs`, `dev_sandbox_ui.gd`).
