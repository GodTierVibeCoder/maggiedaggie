# Xianlu (仙路) Action Items & Milestone Tracker

Status legend: `[x]` done | `[ ]` open

Current baseline: **`v0.5.30`** (`SAVE_VERSION = 11`, `MIN_COMPATIBLE_SAVE_VERSION = 1`, `657` workspace tests passing + `2` ignored, `0` clippy warnings, `0` GDScript check errors, `0` Godot exit leaks, `524` handcrafted sprites, `28` core TOML files, `9` CC0 `.ogg` soundtrack tracks).

## 1. Current Release: `v0.5.30` (Complete, Verified & Packaged)

- [x] **Build Speedups & Gated Dev Sandbox:** Apple Silicon macOS CI runner, parallel CI jobs, Godot 4.8 binary caching, `release-fast` profile, `#[ignore]` soak test, and `F12` Dev Playtest Sandbox gated behind `--dev-sandbox`.
- [x] **Fog-Gated POI Finder, Bulletin Boards & 3-Tier World Atlas:** `poi_directory.rs`, Town Gate Signposts, moving-NPC pursuit, physical `town_bulletin_board` / `sect_task_stele` / `biaoju_escort_desk` contracts, tactical Spirit-Ox Caravan skirmishes, `atlas_intel.rs` (`Unknown -> Rumor -> Verified`, `1x-4x` zoom LOD, layer chips, event ticker, coord crosshair), terrain-hugging geodesic borders, and 24 regional minor factions.
- [x] **Living Continuity, Companions & Jianghu Crime:** 3-path death continuation, playable Ten-Hall *Diyu* revival (even on Permadeath), permanent one-way living retirement, Party Studio (`F4` / `Shift+C`, cap 4, doctrines, auto-pill), NPC pocket casing/pickpocketing, 4-stage alarms, sabotagable gongs, 4 constable tiers, arrest/brig/cellmates, fencing, and counterfeit relic forging.
- [x] **96x96 Portraits, Titles & Zero Legacy Text Modals:** 24-layer `96x96` `64`-color portraits with 3-state identity rendering, Vanity Mirror, `titles_epithets.rs` (formal *Minghao* and sticky Street Epithets), split-pane visual studios for all gameplay panels, and retired final text modals (`Controls [F1]` -> Atlas Compendium Tab `8`, `Mod Manager [[]` -> Settings Tab `5`).
- [x] **Immortal Continents, Heaven/Diyu Studio & Apex Bosses:** 4 full `ContinentSize`-matched Immortal biomes (40-60 sites per plane), 16 Mystical Clans with playable Bloodline Trials, Immortal Spirit Jade currency, Immortal branch sects, pixel-art Cosmology / Empyrean Court / Ten-Hall Diyu scrolls (`U` / `]`), Rank-0 insult offices, playable `36x22` Millennial Peach Banquet, playable `52x24` Living Diyu jailbreak, and `96x96` `2x2` apex bosses.
- [x] **Handcrafted Aseprite Art, 5-Material UI & Atmosphere:** `524` layered handcrafted Aseprite sprites (incl. 15 character overlays, wildlife, homesteads, tools, V2 art pass), 5-material `9-slice` dark-mode pixel UI (`lacquer`/`silk`/`jade`/`vermilion`/`obsidian`), `320x180` animated twilight title panorama, ambient biome FX, Dawn/Dusk/Night grading with lantern halo, and studio pixel icons.
- [x] **11-Slot Gear, 5-Layer Dao Forge & Combat VFX:** expanded 11 slots with sets/uniques/resonance scaling and procedural `[CURIO]` items, 5-Layer Custom Dao Forge (`dao_creation.rs`, `dao_forge_ui.gd`), Qud-style pixel VFX ring buffer, and GLES3 `shockwave.gdshader` rings below `UiLayer`.
- [x] **Unique World/Tile Gen, Tactical Combat, Family & Sect Commander:** 8 terrain tiles, terrain-driven wilderness, 4 town topologies, 5 doctrine sect layouts, closed-door FOV, seamless surface borders, linked `104x68` multi-tile districts, 2-turn ground telegraphs, expanded Five-Phase combos, rival dungeon parties & vault puzzles, proactive spouse/heir events, dedicated Sect Commander HUD with frontier start & **Embody Any Disciple**, undercover spies, and cozy-sect defections.
- [x] **Living Depth, Non-Human Evolution & True Parasitic Xinmo:** `world_depth.rs`, `non_human_world.rs`, `species.rs` (evolution loops & 6 racial hotbar skills), 16 origins & 32 scenarios with Origin Inspector, diversified 7-rival Nemesis Board, and true parasitic host-riding Heart Demon (`Xinmo`).
- [x] **Wuxia Love-Letter Pass:** 4 martial stances (`Fierce`, `Yielding`, `Swift`, `Still`), weapon clashes, *Qinggong* vaulting, orbiting flying swords, rainy roadside inns & teahouses (Storytellers, Weiqi, Guqin, drinking duels), Nine-Grade Golden Core Crucible, *Biguan* seclusion, 3-part *Canjuan* Torn Manuals, Jianghu Code (*En-Chou* & *Weijunzi*), Grand Wulin Dahui, yearly refreshing 120-day festivals, and sealable Legacy Caves.
- [x] **Unified Split Storage UI & 20-Chapter Guided Academy:** Split-pane pack/ring/chest storage UI inside Inventory, 20 chapters across 4 balanced tracks (`5x4`, including **Ch. 19: Crime, Captives & Companions** and **Ch. 20: Oaths, Forbidden Alchemy, Duels & Legacy**), refreshed Ch. 4/15/16/18 copy, fixed CLI chapter/compendium clamps, button-level `TutorialGuideOverlay` spotlights across all major studios, `22` Smart Dao Tips, `45` Dao Compendium entries, inline `?` help buttons, and desktop + `800x360` mobile docking.
- [x] **Systemic Meshing Pass:** craft-from-nearby-chest & Sect Treasury Coffer, outdoor weather <-> Five-Phase combat surfaces, companion doctrines synced to martial stances & *Qinggong* vaulting, Lore Codex -> Torn Manuals -> Dao Forge synergy, unified crime/*Weijunzi*/auction blackmail dossiers, Wulin rival brackets, and Heir continuity for feuds/debts.
- [x] **CC0 Sampled Wuxia Soundtrack:** `crates/music_tool` + `DSK Asian DreamZ` producing `9` seamless `.ogg` tracks in `mods/core/music/` (`title`, `peaceful`, `wilderness`, `sect`, `dungeon`, `celestial`, `combat`, `inn`, `boss`), dual-deck crossfading in `sfx.gd`, and external mod music overrides.
- [x] **Legacy Overhauls #1-#7:**
  - *#1 Heart-Demon Oaths, Personal Disciples & Ancestral Spirit Tablets*
  - *#2 Dongfu Estate, Spirit Vein & Feng Shui Dashboard*
  - *#3 Captives, Shackling, Interrogation, Ransom & Mercy Release*
  - *#4 Forbidden Organ Alchemy, Chimera Roots & Corpse Thralls*
  - *#5 Honor Duels, 3-Year Duel Pacts, Almanac Duel Desk & Qi Mishap HUD Badges*
  - *#6 Retired Legacy Text Modals (`Controls [F1]` & `Mod Manager [[]`)*
  - *#7 Post-`v0.5.30` Backlog Gems (Awakened Past-Life Technique Unlocks at `25/50/75/100%`, 4 Cross-World Faith Decrees, Runaway Pill Chaos Chain & `LureSentientPill`)*
- [x] **Settings, Audio & Performance Polish:** 6 card-grouped tabs (`Display & Perf`, `Audio`, `Windows & HUD`, `Touch & D-Pad`, `Gameplay`, `Mods & Saves`), live 0-100% audio sliders (Master/Music/SFX/Ambience + Test SFX Chime + Mute All + Mute on Unfocus), Ultra/Balanced/Smooth presets, FPS Cap (`30/60/120/Unlimited`), VSync, live FPS counter, and 7 granular `map_renderer.gd` toggles that halt idle 60ms redraws when disabled.
- [x] **Optimization, Memory & Modularization Pass:**
  - `Arc`-shared `SpriteIndexLibrary.sources` (zero deep-clone of 524 sprite buffers on New/Load Game).
  - Added `TileMap::contains_tile` fast-path and removed hot-path `TileMap::clone()` / `ContentRegistry::clone()` in `swimming.rs`, `mishaps.rs`, `explore.rs`, `tactical_realms.rs`, `sealing.rs`, `martial_arts.rs`, and `ecology_phenomena.rs`.
  - Bounded `WorldState` ledgers via `push_legend` (cap `120`), `push_rumor` (cap `24`), and `deeds_recorded` (cap `80`).
  - Shared LRU-bounded icon cache (`MAX_SPRITE_ICON_CACHE = 160`) in `ui_theme.gd`, removed duplicate caches in `atlas_compendium_ui.gd` and `character_profile_ui.gd`, LRU-bounded portrait cache (`48`) in `jianghu_studios_ui.gd`, emblem cache cap (`24`) in `ceremony_scene_popup_ui.gd`, cleaned dead Music V1 code & `accent_streams` pinning in `sfx.gd`, cached `_music_path_cache`, and complete session cache clearing on return-to-title in `main.gd` + `map_renderer.gd`.
  - Modularized `crates/frontend/src/ui/jianghu_studios.rs` (2,322 lines) into 4 files under `crates/frontend/src/ui/jianghu_studios/` and `godot/xianlu/jianghu_studios_ui.gd` (3,129 lines) into `jianghu_studios_ui.gd` (515), `dianxue_body_chart.gd` (549), `jianghu_studios_body_tabs.gd` (855), and `jianghu_studios_world_tabs.gd` (1,232).

## 2. `v0.6.0` & Future Roadmap (Open Ideas)

- [ ] **Playable Mountain-Gate Sieges & Grand Protective Arrays (*Hushan Dazhen*):** upgrade `faction_wars` into playable sect siege maps with array-node pylons, rival elders on the mountain steps, surrender tributes, and Scripture Pavilion raids.
- [ ] **Grand Wedding Ceremonies & Dual Cultivation Rituals:** physical Red-Lantern Wedding Hall events where `SocialGraph` guests bring gifts, Nemeses or jealous rivals can crash the ceremony to duel, and Dao Companions unlock Yin-Yang Dual Cultivation in your Dongfu.
- [ ] **Cross-Province Mythic Auctions & Rival-Squad Immortal Tombs:** Heavenly-tier auctions with disguised Immortal envoys and post-auction ambushes, plus multi-stage Immortal Tomb races where 2-3 rival sect squads compete, betray, or form truces against awakening guardians.
- [ ] **Spirit-Stone Flying Arks (*Feizhou*) & Hatchable Spirit-Beast Companions:** buildable late-game Flying Boats for fast overworld sailing with deck encounters (sky-pirates, cloud-whales, thunder-squalls) and onboard crafting stations, plus rare beast eggs with bloodline evolution.
- [ ] **Great Calamity Era Cycles (*Liangjie*):** karma- and history-driven continental catastrophes (Spirit-Vein Drought, Demon-Tide Rift, Falling Star-Shatter) reshaping trade routes and spawning world-boss Calamity Avatars that players can seal or harvest.
- [ ] **Modding, Sharing & Platform Expansion:** compact share codes / exportable mod packs for Custom Dao Manuals, Portraits, and Sects; Audio/Music Modding guide (`mods/<mod>/music/*.ogg`); Controller / Steam Deck gamepad polish; optional iOS / iPadOS `.xcframework` packaging.
- [ ] **Remaining Wacky Chaos Chains & Technical Backlog:** remaining Rube Goldberg chains in [BRAINSTORM_WACKY_SYSTEMS.md](BRAINSTORM_WACKY_SYSTEMS.md) (runaway pills eaten by wild boars for sudden breakthroughs, self-sabotaging kidnapped Spirit-Gourds), further modularization of `dev_sandbox.rs` / `main.gd` / `map_renderer.gd`, and automated release-build perf/memory benchmarks.

## 3. Release & Git Rollback Quick Reference

- Every release commit (`v0.5.10`, `v0.5.11`, `v0.5.12`, `v0.5.20`, etc.) carries an annotated Git tag for version tracking and rollback.
- Inspect an older release safely: `git checkout -b inspect-v0520 v0.5.20`
- Revert a bad commit cleanly on a branch: `git revert <commit_sha>`
- Hard-restore a local branch to a verified tag: `git reset --hard v0.5.20`

## 4. Completed Releases Archive

- **`v0.5.20` (2026-12-20):** Keep-Open Inventory (`i`), spatial Storage Rings, Crafting Studio (`r`), Three-Paths Cultivation Studio (`v`/`Shift+B`), Stall Trade Cart, Mood-Reactive Dialogue, 5-Stage Character Creation & World Forge Wizard, exponential realm curve + Weiya, rootless Body-God limit-break, `Lv.100` skills + 12 life skills, playable 4-tradition sect entrance trials (`sect_trials.rs`), 320-sprite revamp, 12-chapter Academy, and submodule refactors.
- **`v0.5.12`:** Keep-Open Inventory polish, storage bags, studio foundations, `Pick Up All`, resizable Chronicle, PC zoom/fullscreen (`F11`), `1x` World Atlas fit, and `3d`/`7d` dungeon refresh.
- **`v0.5.11` (2026-12-18):** Multi-slot Save Manager (`[LOCKED]` copies, region-travel autosave, `user://saves/` migration, permanent Android keystore), universal draggable windows, scalable hotbar (`70%-160%`) & D-Pad (`60%-160%`), 5-tab Settings, scrollable touch menus (`220 ms` debounce), `Look` cursor mode, portrait-tap Status, and Discord link.
- **`v0.5.10` (2026-12-17):** 6-chapter Tutorial Academy with live comparison chambers, Safe Practice mode, 7-tab Dao Compendium, Android Touch HUD, `100%-200%` UI scaling, external `.toml` modding, and 4-platform CI.
- **`V4.1-V4.6`:** Tiered regional maps, windows with indoor LOS, bridges, swimming, hot springs, 6 town styles, booby-trapped chests, basements, two-stage crafting, Feng Shui (`Shift+F`), Architect (`F9`), custom family designer, and 4-phase NPC schedules.
- **`V3.1-V3.12`:** `48x48` pixel art, `96x96` portraits, continental overworld, History Weaver, sect ladder, Mortal Emperor, alternate paths, Tianji scrolls, faction wars, emergent alchemy, Five-Phase chemistry, ecology, and 4-plane Immortal foundations.
- **`V2.1-V2.9` & `M0-M10` / `G`:** Headless `bevy_ecs` core, TOML mod loader, deterministic RNG, Godot 4.8 `godot_bridge` migration, social/romance/lineage, crafting, colonies, Immortal Court, Wallet, synth SFX, `NpcKnowledge`, aimed limbs, organ alchemy, captivity, auctions, Nemesis Board, custom arts, sealing arrays, possession, `80x50` overworld, and 5 non-human species.
