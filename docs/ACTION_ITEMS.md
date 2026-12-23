# Xianlu (仙路) — Action Items & Milestone Tracker

Status legend: `[x]` done · `[~]` in progress · `[ ]` not started

**Contents:**
1. [Active Plan: `v0.5.30` Roadmap (Phases 0-16)](#1-active-plan-v0530-roadmap-phases-0-16)
2. [Freeform Upcoming Feature Guidelines](#2-freeform-upcoming-feature-guidelines)
3. [Version History & Rollback Reference](#3-version-history--rollback-reference)
4. [Completed Releases Archive (`v0.5.20` → `M0`)](#4-completed-releases-archive)

---

## 1. Active Plan: `v0.5.30` Roadmap (Phases 0-16)

- [x] **Phase 0 — Local & CI Build Speedups + `F12` Dev Playtest Arena**
  - Switch `build-macos` in `.github/workflows/multiplatform-release.yml` from `macos-15-intel` → `macos-15` (Apple Silicon M-series runner, ~14m → ~5m Universal `lipo` build).
  - Run CI `test` in parallel with `build-linux`, `build-macos`, `build-android`, and `build-windows`; gate `github-release` on `needs: [test, build-linux, build-macos, build-android, build-windows]`.
  - Cache Godot `4.8-stable` editor binaries & export templates via `actions/cache@v4`.
  - Add `.cargo/config.toml` (`rust-lld` linker on Windows MSVC), `[profile.release-fast]` (`lto = false`, `codegen-units = 16`) for fast local `package.ps1 -FastRelease`, and mark the ~95s soak test `#[ignore]` (run `--include-ignored` in CI).
  - Restore `F12` Dev Playtest Sandbox with a dedicated `56×38` **Dev Playtest Proving Grounds** map (`enter_dev_arena` / `leave_dev_arena` / `reset_poi_fog`) active during `v0.5.30` development and stripped/hidden in Phase 9 before final release.
- [x] **Phase 1 — Fog-Gated `Backspace` / `Find` NPC & POI Auto-Walk + Town Gate Signposts**
  - Create `poi_directory.rs` + `poi_finder_ui.gd`: keep local POIs (`People & Shops`, `Quests & Trials`, `Stations & Shrines`, `Stairs & Nodes`) hidden until spotted/explored in FOV; exclude loose ground loot items from Town Signposts & the `Backspace` POI Finder.
  - Place physical `town_directory_signpost` props inside peaceful town/sect gates that unlock that settlement's full directory when read, plus high **Divine Sense / Pure Soul (`tier >= 2`)** wall-sweep pings inside dungeons.
  - Dynamic `TravelTarget::Entity { sid, on_arrival }` & `TravelTarget::Tile` pursuit (`Go Talk`, `Go Trade`, `Go To`) tracking moving NPCs, auto-opening unlocked doors, preferring dry bridges, drawing a dotted path preview, auto-aborting on danger, and World Atlas `"Chart Route"`.
- [x] **Phase 2 — Physical Town Bulletin Boards, Coordinate-Pinned Quests, Tactical *Biaoju* Skirmishes & Atlas `Faction Territory` Map**
  - Stop Turn-1 auto-seeding in `QuestLog::default()`; quests come strictly in-world from physical `town_bulletin_board`, `sect_task_stele`, `teahouse_rumor_table`, `biaoju_escort_desk`, and NPC dialogue.
  - Build `bulletin_board_ui.gd` parchment/jade-slip contract cards with `[x, y]` coordinates, `1★–9★` difficulty, deadlines, Atlas pins, and ranked ***Biaoju* Mercenary Tally** ladder (`Iron → Heaven`).
  - Build `biaoju_caravan.rs`: Overworld caravan ambushes pull your party into a **tactical local road skirmish map** defending a physical `spirit_ox_caravan_cart` entity across 2–3 waves or until the Raider Boss falls.
  - Overhaul World Atlas `Faction Territory` tab (`Atlas (M)` → Tab 2): distinct heraldic colors for every faction (incl. custom Year-0 & player sects), **rough borders shown from Turn 1 for well-known empires & major sects** while hidden strongholds/secret realms stay fogged, `1px` crisp borders, crimson-gold war fronts, HQ emblems, rich hover banners, and clickable Faction Legend sidebar.
- [x] **Phase 2.5 — Detailed 3-Tier Fog-of-Intel Continental World Atlas**
  - Create `atlas_intel.rs` (`AtlasIntelState`, `AtlasRumor`, `AtlasCorpsePin`, `AtlasRetiredPin`, `overworld_divine_sense_radius`, stealth contest penalties, replay-safe `buy_informant` / `divine_rumor` actions): distant supply trains, Nemesis hunters, steles, ruins, & distant calamities stay blank (`Tier 0`) until heard as jittered `?` fuzzy Rumor Zones (`Tier 1`) or pinpointed via Divine Sense / scouting / *Tianji* / *Gaibang* / Divination (`Tier 2`).
  - Add `world_atlas_render`, `sprite_colored_rgba`, `atlas_overlay_json`, and `atlas_intel_act` in `godot_bridge/src/snapshots_atlas.rs` + `lib.rs` (strictly read-only queries, terrain relief underneath translucent borders, optional fog shade, bounded A\* route ETA & risk preview).
  - Overhaul `godot/xianlu/atlas_compendium_ui.gd` with crisp nearest-neighbor `ow_*` / `roving_*` icon overlay, `1x–4x` Zoom LOD (multi-tile Capital/Sect districts & moving party arrows), 7 toggleable Layer Chips, clickable Live Event/Rumor Ticker, search bar, mouse-wheel zoom & drag-pan, single-click Right-Sidebar Intelligence Card (`★ Travel Here` + `Pin Route` + Informant/Divination actions), and collapsible Mobile `800×360` drawer.
- [x] **Phase 2.6 — Natural Terrain-Hugging Borders, Dynamic Expansion & Conquest, Player-Sect Atlas Territory & 6-Province Regional Minor Factions**
  - Create `regional_factions.rs`: 24 province-themed minor factions (4 per `ClimateProvince`) seeded on isolated RNG streams (`WORLD_SIM + 773/779`), scaled by continent size & density, with road links, local rivalries, and pre-game frontier town shifts.
  - Replace Euclidean territory circles with multi-source terrain-weighted geodesic borders (fast along Post Roads, slowing across forests/hills, bending along rivers & mountain ridges, stopping at deep oceans) scaled dynamically by `effective_faction_power` and `site.prosperity`.
  - Wire mid-run player-founded & breakaway sects (`"player_sect"`) to stamp a real Overworld Sect HQ, live power scaling, and charterable road-linked branch outposts (`Establish Outpost (80c)` on the World Atlas).
  - Add dynamic background war captures with Mountain-Gate Array HQ shields (frontier towns flip at `+12`, minor HQs at `+24`, Great Power / `ProtectedAnchor` HQs at `+55`, `"player_sect"` HQ protected off-screen) + peaceful outpost founding.
  - Hide distant unvisited minor factions at Turn 1 (revealed via Town Gate Signposts, province travel, Divine Sense, or Informant/Divination rumors) and declutter `1x` `?` Rumor Zone text pills (shown at `2x+` or when selected).
- [x] **Phase 3 — Living-World Continuity (Death, Playable *Diyu* Corpse-Run Revival & One-Way Retirement) & Companions Studio**
  - Add 3-path `"YOU HAVE DIED"` Accept Fate options (**Succeed as Living Heir**, **Meng Po Age-16 Reincarnation**, **New Wanderer in This World** with `+0/+5/+20 Yr` skip & persistent grave/loot/Nemesis) **plus** playable **Ten-Hall *Diyu* Underworld Corpse-Run Revival** (Permadeath-enabled!): naked soul keeps realm/skills/arts/karma + picks 1 dissolving spectral starter weapon across 3 realm-scaled rooms (*Naihe Bridge → Ox-Head/Horse-Face → Book of Life & Death*); Option A wakes at `25% HP` (`Yin-Chilled`) at nearest Shrine/Sect/Dongfu with real gear waiting on corpse, escalating Hell grudge (*Wuchang → Yama Judge*), and one-shot death inside *Diyu*.
  - Add **One-Way While-Alive Retirement** (System Hub / Save Manager): hand current cultivator permanently over to autonomous `NeutralAi` + `NpcSchedule` and spawn a new wanderer in the exact same world.
  - Create `companions.rs` + `companion_studio_ui.gd`: party cap `1..=4` scaled by Presence, Leadership/Sect Rank, and Core Formation+; 4 Tactical Doctrines (`Aggressive`, `Guard Leader`, `Support / Ranged`, `Hold / Evade Tribulation`), auto-pill healing, gear/ring equipping, HUD mini-plaques, and split-pane Party Studio.
- [x] **Phase 4 — 5-Part Jianghu Crime, 4-Stage Town Alarms, 4 Guard Tiers & Black-Market Fencing**
  - Create `crime_justice.rs`: real NPC inventory pocket casing & item pickpocketing (keys, tokens, manuals, Storage Rings) with live `%` odds; witnessed `StealOrSmash` no longer auto-pockets furniture.
  - 4-stage settlement alert ladder (`Calm → Suspicious ? → Gong Alarm ! → Martial Lockdown & Bounty !!`) with sabotagable physical `town_alarm_gong` / `sect_bell_tower` props.
  - 4 guard tiers (`Militia Watchman → Iron-Badge Constable → Golden-Seal Six-Doors Catcher → Sect Law-Enforcement Elder / Imperial Dragon Guard`).
  - Arrest Confrontation prompt hooked to `captivity.rs` (*Pay `2×` Fine*, *Bribe*, *Surrender to Brig* for sentence time-skip or playable Prison Break, or *Resist*), plus `[Stolen]` heat, Night-Market/*Gaibang* fencing, and `E4` Counterfeit Relic forging.
- [x] **Phase 5 — Expansive `96×96` True-Pixel Modular Portrait Studio + 3-State Face / Mask / Silhouette Engine**
  - Upgrade `mods/core/portraits.toml` & `PortraitStyleDef` to hand-pixelled *Eastward* / *Chained Echoes*-style `96×96` shoulders-up parts (`64`-color master palette, 4-step shaded ramps, strict `TEXTURE_FILTER_NEAREST`).
  - Expand `PortraitSlot` (`portrait.rs`) to **24 layer slots across 5 tabs**, **8 independent recolor channels**, per-layer `offset_x/y -6..=+6` & `flip_x`, `Pin/Lock` + `Reroll Unpinned`, Archetype Presets, Share Codes, Stage 4 Clan Family portrait styling, mid-run `bronze_vanity_mirror` restyling, legacy 18-slot save migration, and `.toml`/`.png` modding.
  - Implement **3-State Identity Portrait Renderer**: **Known Face** vs. **Masked Figure** (Iron Demon Mask / Silk Half-Veil / Shadow *Douli*) vs. **`???` Ink-Wash Silhouette** revealed on sight, talk/fight/Probe, *Gaibang* eavesdrop, or *Tianji* Jade Booklet (`E4`).
- [x] **Phase 6 — Zero `1–9` Modals (Part 1): Visual Jianghu Studios (`N`, `P`, `F8`, `L`, `t`) & Dynamic Player/NPC Titles & Epithets**
  - Add `titles_epithets.rs` (`EarnedTitles` shared by player & all living NPCs): freely selectable Official Titles (*Minghao*) + witness-coined **sticky** Street Epithets (*Waihao*, separate True vs. Masked identity, cannot unequip infamous nicknames for free — must eclipse or pay *Tianji*/*Gaibang* rebranding, subtle live social/trade/suspicion/*Weiya* modifiers across hover/dialogue/POI/cards/tablets).
  - `Fabao, 3-Slot Emergent Cauldron & Puppets` Studio (`N` + `E2` recipe notebook & orbiting Spirit Avatar).
  - `Physician, Dianxue & Bloodline` Studio (`P` + `E6` acupoint body chart & Spirit-Ice crisis wakeup).
  - `Nemesis Hierarchy` Studio (`F8` — 5-tier card pyramid with `96×96` face/mask/silhouette portraits, Blood Brothers, grudges, trophies & Atlas pins).
  - `Tianji Pavilion Scrolls` Studio (`L` + `E4` — 4-Roll `#1–#10` `96×96` face/mask/silhouette cards, True vs. Masked desk, printable `tianji_jade_scroll` & broker alias erasure).
  - `Clan & Visual Lineage Tree` Studio (`t` + `E6` multi-gen graphical tree with `96×96` kin portraits & Heir Succession).
- [x] **Phase 7 — Zero `1–9` Modals (Part 2): Visual Sect/Tournament, Architect, War-Table, Imperial & Ecology Studios (`F6`, `F9`, `W`, `I`, `E`)****
  - `Sect Hall, Six Peaks & Grand Tournament` Studio (`F6` + `E5` playable 1v1 7-Year Tournament bracket).
  - `Dockable Dongfu Architect Brush Palette` (`F9` + `E1` non-blocking side palette with live Feng Shui delta preview).
  - `Faction Wars, Diplomacy & Siege War-Table` Studio (`W` — pick any faction with leader portrait/silhouette, treaties, caravans, & siege waves).
  - `Jade Imperial Court & Jinshi Exam` Studio (`I` + `E7` 3-question exam + mid-dialogue `[Heart-Demon Whisper]` crimson choices).
  - `Beast Ecology, Yao-King Tides & Divination` Studio (`E` + `E3` physical `2×2` Yao-King Herald bosses; redirect `Shift+B` to `CultivationStudioUI`).
- [x] **Phase 8 — Physical *Ti Xiu* Crucibles (`E3`), Exponential Tribulations & 9-Wave Celestial Gate Ascension**
  - Place interactive Volcanic Lava Pools, Abyssal Frost Vents, and High-Gravity Sword Steles on local cavern grids for *Ti Xiu* tempering (`E3`).
  - Exponential target-realm Tribulation scaling (`~32% → 52%` Max HP per unmitigated wave bolt), stat-mirroring `heart_demon_shadow` (`75%–95%`), and tier-scaled traps/cauldron blasts/siege bolts.
  - Unify Qi, Rootless *Ti Xiu*, and Pure Soul Tier 6 into a playable **9-Wave Nine-Heavens Ascension Storm** opening a physical `golden_celestial_gate` + Split-Seal Immortal Ascension Ceremony.
- [x] **Phase 9 — Pixel-Map Heavenly Court & *Diyu* Studio, Sprites, Clean Release Strip & `v0.5.30` Ship**
  - Replace the last `]` / `U` `1–9` modal with interactive `Heaven & Diyu` Studio cards + left-pane `~120×136` palette-indexed pixel-art layout maps (*Immortal Planes Cosmology Scroll*, *Empyrean Court Bird's-Eye Palace Map*, *Ten-Hall Diyu Sketch*).
  - Generate 10+ new `48×48` (& `96×96` Yao-King) sprites (`furn_bulletin_board`, `furn_sect_task_stele`, `furn_biaoju_desk`, `spirit_ox_cart`, `ow_biaoju_caravan`, `furn_alarm_gong`, `constable_catcher`, `yao_king_herald`, `furn_celestial_gate`, `furn_vanity_mirror`).
  - Strip/hide `F12` Dev Playtest Sandbox for final release; update Tutorials & Dao Compendium (no legacy `"Press 1-9"` hints); run deterministic `ChaCha8Rng` test suites, cross-version save verification, live screenshots, and 4-platform `v0.5.30` CI release.
- [x] **Phase 9.5: Gear Overhaul, 423 Handcrafted Aseprite Sprites, Optimizations, Door FOV & Linked Multi-Tile Districts**
  - Expanded gear to 11 humanoid slots, added `% Realm Resonance` scaling, 2-pc / 4-pc set bonuses, and boss unique relic drops with provenance (`e259891` / `v5_30_gear_overhaul.rs`).
  - Hooked up Aseprite 1.3.18.7 pipeline (`scripts/aseprite/`) and replaced all 423/423 core sprites with pure handcrafted layered Aseprite pixel art, including 8 upgraded giant bosses + `yao_king_herald` (`96x96`) (`e259891`).
  - Added studio pixel-art icons across 6 studios, split `MapTileLayer`, cached `index_textures` across biomes, accelerated startup quantization, set `codegen-units = 4`, and bumped release metadata to `0.5.30` (`0ac8714`).
  - Fixed closed door FOV (`lattice_door` `blocks_sight_when_closed = true` + preserved own closed sprite), opened outer borders on surface maps for seamless edge walking, and added linked `104x68` per-tile districts across multi-tile Sects, Imperial Capitals, and Bandit Fortresses with independent persistent snapshots (`ac3cea1`).
- [x] **Phase 10: Unique World & Tile Generation Overhaul (Towns, Sects & Wilderness)**
  - Add 8 new terrain tiles in `grid.rs` with handcrafted Aseprite sprites: `BambooGrove`, `TallGrass`, `SpiritPaddy`, `LotusPond`, `CliffEdge`/`CloudChasm`, `DirtTrail`, `TimberFence`/`SpiritBarrier`, and `StoneSteps`, plus deterministic `(x, y)` micro-variants and 4-bit cardinal auto-tiling in `map_renderer.gd`.
  - Replace the single generic `wilderness()` layout with Overworld-terrain-driven cellular-automata/noise generators (`wilderness_for_cell`), aligning local `SwiftRiver` and `PavedRoad` orientation with neighboring Overworld tiles, plus 1-2 wilderness micro-landmarks per tile (Earth-God shrines, bandit campfires, duel clearings, herb rings, ruined arches, hermit huts).
  - Break the rigid `+` crossroad with 4 town topologies (River-Bend Canal Town, Ring-Plaza Market Town, Terraced Hillside Village, Crooked Post-Road Hamlet) and non-rectangular architecture (Siheyuan courtyard manors with `Yingbi` screens & `LotusPond`, octagonal pagodas/pavilions, fenced yards).
  - Add 5 doctrine-driven sect architectures (Cloud-Peak Sword Sect, Monastic Cloister, Alchemy/Herb Valley, Demonic/Bandit Crag Fortress, Immortal Celestial Isle) tied to multi-tile secondary districts.
- [x] **Phase 11: Tactical Combat Readability & Secret Realms Overhaul**
  - Add `PendingTelegraph` 2-turn ground telegraph system for `2x2` bosses, tribulation lightning, and apex techniques with countdown warning overlays rewarding Qinggong movement and knock-in tactics.
  - Expand Five-Phase surface combos in `surfaces.rs`: lightning + water chain-arcs & stun, wind + fire/alcohol downwind firestorm walls, frost + stunned/wet `IceSheet` brittle shatter, poison + fire chain detonation leaving sight-blocking `SteamFog`, and sword-array pins that root fast bosses.
  - Overhaul Secret Realms & Dungeons (`dungeon.rs`, `mapgen.rs`): spawn 1-2 rival expedition parties exploring/fighting on the same floor (temporary alliance, treasure race, ambush/feud, looting), sealed Treasury Vault puzzles backed by 2-4 Elemental Array Nodes, and Ancient Inheritance Altars with risk/reward choice popups.
- [x] **Phase 12: Living Family, Companions & Lineage Drama**
  - Add proactive camp & town events (`tick_living_bonds`): dual-cultivation and sparring invitations, companion breakthrough/tribulation pleas, and sworn-sibling loyalty tests.
  - Add noble marriage-alliance proposals and classic broken-engagement drama (accept quietly, invoke a 3-year scheduled duel pact for major reputation/title payoff, or challenge immediately).
  - Give adult heirs (`age >= 16`) 3 paths: keep in party, assign to your sect roster, or send out to roam the Jianghu as live `BackgroundNpc` agents who send periodic jade-slip letters, climb the Tianji Prodigy Scroll, and return at your Mountain Gate or in the Upper Realms.
- [x] **Phase 13: Sect Commander Mode Overhaul + Embody Any Disciple**
  - Replace the solo HUD while in Sect Mode with a dedicated Sect Commander HUD: top Sect Command Bar (name, prestige, treasury, stocks, array integrity, Feng Shui grade, counts, raid alerts), left collapsible disciple portrait strip, and 5-window Commander Dock (Roster & Priority Matrix, Architect & Multi-Tile Peak Zoning, Mountain Gate Intake with spy detection, Overworld Expedition Squads, Sect Laws & Treasury).
  - Add `embody_sect_member(disciple_sid)` and `return_to_sect_commander()` so `DirectPlayerControl` can drop seamlessly into any living sect member (works for both Colony-start and Protagonist-founded sects) with a top-center control pill (`Controlling: [Name] ([Rank]) [Return to Commander (F6)] [Switch Member]`), while all other disciples continue running upgraded `ColonistAi`.
  - Add living disciple mood, inner-demon risk, bottleneck requests, rivalries over resources, and Elder council petitions for emergent colony drama.
- [x] **Phase 14: Upper Realms Overhaul Part A (4 Distinct Biomes, Dense Continents & Real Immortal Ecology)**
  - Build 4 distinct Immortal biomes with unique 32-color palettes and tiles: `jade_cloud_terrace` (floating jade islands & sky-bridges), `star_iron_warfront` (obsidian-iron craters & crimson-gold astral fissures), `nether_moon_dominion` (eclipsed indigo sky, bone-lantern ghost canals & yin-jade pagodas), and `empyrean_palace` (marble/vermilion ministerial districts).
  - Expand `build_full_immortal_continent` from 10 sites to 40-60 sites per Immortal plane: 12-16 Minor Immortal Houses/Sects alongside the 4 Great Mystical Clans plus 25-35 procedural Immortal landmarks (Ascension Pools, Spirit-Jade Mines, Immortal Medicine Gardens, Fallen True-Immortal Grottoes using Phase 11 puzzles/rivals, Phantom-Lantern Ghost Markets, Astral Rift Incursions).
  - Replace mortal placeholders (`sect_elder`, `bronze_spider`) in Heaven with 20+ handcrafted Aseprite-sprited Immortal NPCs and beasts spanning True Immortal to Immortal Monarch.
- [x] **Phase 15: Upper Realms Overhaul Part B (Playable Clan Trials, Ministry Field Loops & Immortal Sects)**
  - Add playable Mystical Clan compounds and on-the-ground Bloodline Trials + Clan Treasury shops across all 16 Mystical Clans to earn Bloodline Heritages in-world.
  - Place physical Heavenly Bulletin Boards in Immortal capitals/towns for plane-specific bounties, tribute escorts, Void Rift sealings, and on-the-ground Censorate Ledger investigations.
  - Establish Immortal Spirit Jade as upper-realm currency, add 6 plane-flavored Immortal Manuals, and add Immortal Alchemy & Fabao forging using Star-Iron, Phoenix Plumes, Dao Fruits, and Nether Jade.
  - Enable founding Immortal Branch Sects using the Phase 13 Commander HUD + Embody Any Disciple system, plus an Ascension Relay Altar pulling top mortal disciples, spouses, and roaming heirs upward into your Heavenly roster.
- [x] **Phase 16: Dark-Mode 5-Material Pixel UI, Sect Frontier Start & V2 Handcrafted Sprites**
  - Exported 10 crisp 9-slice Aseprite UI assets (`frame_lacquer`, `frame_silk`, `frame_jade`, `frame_vermilion`, `frame_obsidian`, button states, `chop_seal`) via `build_phase16_ui_frames.lua` and wired all 5 dark-mode silk/slate materials across every studio and HUD panel in `ui_theme.gd` while keeping all in-window art and `96x96` modular character portraits untouched.
  - Fixed `sect_commander_ui.gd` top bar right margin (clear of minimap) and bottom dock horizontal clearance (clear of Chronicle).
  - Added Sect Mode Frontier Start (`setup_sect_frontier_start`, `WorldConfig::sect_start_xy`) with clickable Overworld map picker in World Forge Stage 5 (`weaver_set_sect_pick`), raw wild frontier clearing with Founding Banner Stele + supply chest + 2 disciples, and commander-range Architect building (`steps`, `fence`, `SectState.spirit_stones` fallback).
  - Upgraded V2 handcrafted `48x48` sprites (`draw_kit.lua` leaner 3/4 humanoids with zero cyan rim-light on mortal outfits; true roaring 3/4 quadruped `imm_thunder_lion` and tall gaunt slender `imm_eclipse_wraith` with `Base`-behind-`Glow` painter order).

---

## 2. Freeform Upcoming Feature Guidelines

> *Flexible backlog — pull, combine, reorder, or drop items anytime based on playtesting & player feedback.*

### In-World *Biaoju* Extras & Dense Living Local Maps
- [ ] **Hireable Mercenary Retainers & `"Biaoju Mercenary Escort"` Starting Origin**: Tavern-hireable bodyguards for daily coin upkeep, siege-auxiliary war contracts, and a dedicated Market Town Escort Bureau starting origin.
- [ ] **Clustered Biome Flora, Cave Veins & Seasonal Regrowth (`45–80+` Nodes/Map)**: Bamboo thickets, mulberry/spirit-silk groves, herb patches, riverside lotus/clay beds, and cavern ore/jade veins regrowing across `GameTime`.
- [ ] **Harvesting Tool Multipliers & Ambient Hunting Wildlife**: Crafted axes/pickaxes/sickles doubling yield and unlocking rare veins (`Star-Iron`, `Frost-Jade`), plus grazing/fleeing wildlife (spirit-deer, wild boars, canal koi, cranes, cave bats, fireflies) dropping meat/pelts/reagents.
- [ ] **Street, Courtyard & Roadside Micro-Life**: Wayside incense shrines, actively sparring sect training dummies, rice-paddy farmers, and traveling campfires.

### Regional Weather, Monsoon Currents, Cartography Scrolls & Provincial Customs
- [ ] **Procedural Regional Weather & Monsoon Sailing**: Wind/humidity-driven `folding_spirit_skiff` speeds across `EasternDragonSea` and sandstorm visibility penalties in `WesternSaltDesert`.
- [ ] **Cartography Fog-Revealing Scrolls & Border Customs**: Paid Mapmakers selling partial province charts; highway bridge checkpoints checking demonic karma, contraband beasts & bounties.

### Counterfeit Relics, Era-Stratified Ruins & Multi-Peak Sect Architecture
- [ ] **Artifact Stele Rubbings & Counterfeit Relic Forging**: Copy genuine `ItemHistory` lineages onto forged jade slips/swords to bait Auctions (with Scholar appraisal checks).
- [ ] **Era-Stratified Ruin Architects & Physical Peak Architecture**: Distinct era tilesets/guardians inside `causal_ruin:` sites, playable 7-Year Sect Tournament brackets, and distinct physical peak courtyards (Sword Peak sparring rings, Punishment Cliff caves, 5-story Scripture Tower).

### Palace *Jinshi* Trivia, Dragon-Throne Chamber, Dynastic Decrees & Host-Cycle *Xinmo*
- [ ] **Palace Exam Trivia & Throne Hall Interior**: Interactive poetry/law/stratagem choices, dedicated Throne Hall floor in `jade_imperial_capital`, and Emperor decree broadcasts (taxes, levies, censors).
- [ ] **Playable NPC Host Day-Cycle & Inner-Voice *Xinmo* Temptations**: Contextual whispered temptations during a host's daily patrol and conversations.

### Environmental Crucibles, *Tianji* Pamphlets & Face-Value Merchant Pricing
- [ ] **In-World Crucible Tiles**: Lava, glacier, and sword-gravity tiles inside local caverns doubling as interactive *Ti Xiu* tempering spots.
- [ ] **Printable *Tianji* Pamphlets & Face-Value Pricing Hook**: Physical `tianji_jade_scroll` pamphlets decrypting `???` leaderboard slots, broker alias erasure, and `tianji.merchant_face_discount_pct` pricing integration.

### Animated Atlas Caravans, Siege Choreography & Embodied *Fabao* / Wine Cellars
- [ ] **Animated Overworld Caravan Tokens & Siege Array Choreography**: Marching cart icons on the World Atlas (`Shift+M`), plus turn-by-turn AoE bolt visuals from placed formation glyphs during sieges.
- [ ] **Embodied Artifact Spirit Companions & Aged Wine Cellars**: Physical orbiting `natal_fabao` entity during `ProjectArtifactSpiritAvatar` and `GameTime`-aging potency on buried `aged_spirit_wine`.

### Five-Element Cauldron Synergies, *SteamFog* FOV & Spirit-Ice Crisis Wakeups
- [ ] **Freeform Alchemy Synergy Matrix**: Multi-slot Five-Element synthesis producing custom pills with persistent recipe discovery notebooks.
- [ ] **Heir Crisis Wakeup During Spirit-Ice Entombment**: Interrupt hibernation automatically when an heir or Spirit Tablet sends a distress signal during a siege.

### Local-Grid Yao-King Heralds, Atlas Omen Pins, *Diyu* Map & *Yaochi* Heist
- [ ] **Physical Yao-King Herald Arena & Divination Pins**: Spawn a multi-tile Yao-King mini-boss during Beast Tides and render predicted Heavenfall meteor/Mirage pins on the World Atlas.
- [ ] **Dedicated Ten-Hall *Diyu* Map & Physical *Yaochi* Vault Heist**: Multi-room Underworld floor tileset (*Naihe Bridge*, *Three-Lives Stone*, *Yama's Hall*) and stealth peach/pill vault raid map on `empyrean_court_capital`.
- [ ] **Awakened Past-Life Technique Unlocks & Cross-World Faith Decrees**: Restore 1 lost signature Dao art at `50%` / `100%` reincarnation memory and broadcast shrine taxation / Miracle Rain edicts across stored mortal worlds.

### Elemental Terrain Combos, Knockback Physics & Cozy *Dongfu* Homesteading
- [ ] **Elemental Terrain Combos & Knockback Physics**: Knock enemies through doors/stalls or into rivers; arc lightning across wet/rain tiles; ignite bamboo groves and spilled oil/wine.
- [ ] **Cozy *Dongfu* Multi-Day Herb Homesteading & Disciple Chores**: Fertilized multi-day herb beds, fish ponds, relic display racks, and outer disciples tending crops/brewing while you delve.

### Expanded Xianxia Lore, Visual Polish & Wacky Cultivation Chaos
- [ ] **Deeper Cosmology, Myths & Authentic Wuxia/Xianxia Lexicon**: Ancient-war myths, Primordial Era stories, founding sutras, and richer poetic era/manual/relic prose inside the Dao Compendium & Legends Encyclopedia.
- [ ] **Province/Qi-Balance Reroll Controls & Paperdoll Overlays**: Fine-grained Qi-era abundance sliders, Year-0 custom sect rivalries, animated weather/Qi swirls, and visible hats/cloaks/weapons/masks/prosthetics/mutations on `48×48` sprites.
- [ ] **Wacky Sentient Creations & Chaotic Dao Shenanigans**: Runaway Sovereign pills fleeing cauldron lids, jealous/rebellious Sword Spirits, pocket-dimension Spirit Gourds/Painted Scrolls, weird *Qud*-grade Qi deviations & haunted prosthetics, weaponized Lightning-Rod tribulation redirection onto rival sect gates, Spirit-Beast fighting/racing dens, and disguised Old Monsters.
- [ ] **Optional iOS/iPadOS `.xcframework` Packaging**: Extend native touch packaging beyond Android.

---

## 3. Version History & Rollback Reference
- **Annotated Git Release Tags**: Every release commit (`v0.5.10`, `v0.5.11`, `v0.5.12`, `v0.5.20`, etc.) carries an annotated Git tag producing permanent 4-platform GitHub Release archives.
- **Reverting to an Older Version**:
  - Inspect or run an older release safely on a temp branch: `git checkout -b inspect-v0520 v0.5.20`
  - Safely undo newer commits on `main` without losing history: `git revert <bad_commit_sha>`
  - Hard-restore a branch to a verified tag: `git reset --hard v0.5.20`

---

## 4. Completed Releases Archive

### `v0.5.20` — Grand Studios, Realms, Professions, Life Skills, 320-Sprite Revamp, Playable Sect Trials & World Forge ✅
- [x] **Phase 1 — UI Fixes, NPC Profession Badges & Market Stalls**: Tightened tutorial banner height & wrapping, fixed odd trailing card spanning on Sect Induction, and added overhead pixel-art NPC profession badges + proximity pills + minimap vendor markers + physical Market Stall Counters. *(Temporary `F12` Dev Sandbox removed cleanly prior to final `v0.5.20` publish.)*
- [x] **Phase 2 — Exponential Realm Curve, *Weiya* Suppression & Persona Growth**: Rebalanced `realms.toml` (`1.8×–2.4×` major realm leaps up to *Immortal Monarch* with natural Qi-armor), added *Weiya* aura stances & pierce trump cards (`weiya.rs`), and wired deed-based Persona stat growth.
- [x] **Phase 3 — Exclusive Rootless Body-God Limit-Break & Shattered-Dantian Fork**: Locked the 9-realm **Unbound Body-God** ladder to `no_root` or abandoned shattered-dantian cultivators at Body Tempering 9th Layer, added Zero-Qi Fist martial arts (`Star-Plucking Suplex`, `Indestructible Vajra Bell`), Limit-Break Ceremony popup, and mid-run Dantian Reconstruction fork.
- [x] **Phase 4 — `Lv.100` Skills, Playable Trials, Monks/Beggars & Multi-Tile Worlds**: Rebalanced `MAX_SKILL_LEVEL = 100` with 8 stackable XP boosters and 12 Life/Gathering skills (`38` total), Golden Bell Monastery (*Fomen*) & Nine-Knot Beggars' Sect (*Gaibang*), multi-tile expanding sects, gated proportional Imperial Capitals, villager retaliation, `420×260` Mythic Continent, and `1★–9★` refreshing dungeons.
- [x] **Phase 5 — Stall Trade Cart/Haggle, Dialogue & 10 Consolidated Studios**: Added `trade_studio_ui.gd` (cart + haggle + 3-round Auctions, responsive on `800×360`), `dialogue_studio_ui.gd` (mood-reactive topics & quick chips), `studio_hub_ui.gd` (consolidated Quests/Sect/Jianghu/World/System hubs), `ui/studios_phase5.rs`, quickbar auto-prune/unpin, and tactical skill-range ground highlights.
- [x] **Phase 6 & 6.5 — 12-Chapter Tutorial Academy & Full 320-Sprite Pixel-Art Revamp**: Added `Ch. 7–12` Advanced Masterclasses (zero reward, tabbed academy) and revamped all **320** pixel-art sprites including rebuilt *Bronze Puppet* v2, 26 transparent-corner overworld landmarks, and 10 opaque terrain tiles.
- [x] **Phase 7 — 5-Stage Character Creation & World Forge Wizard**: Built `destiny.rs` (strict `5`-pt budget, 22 Boons, 22 Flaws, `Roll Random Fate`, `Randomize All`), 27 scenarios, Clan Family fate tiers, 3 World Density sliders (`60%–220%`), Custom Sect Architect (`ProtectedAnchor` vs. `OrganicHistory`), vibrant province atlas colors, and modular `char_wizard_ui.gd`.
- [x] **Pre-Phase-8 Optimization & Modularization**: Added `item_quickbar_json`, O(1) `player_hud_summary`, revision-gated HUD/portrait/minimap/layout/panel caches, pre-filtered `world_atlas_data_impl`, embedded-core sprite dedup + quantize cache, and split `cultivation/`, `sim/`, `commerce/`, `three_paths_scroll_ui.gd`, and `ceremony_scene_popup_ui.gd`.
- [x] **Post-Release `v0.5.20` Polish — Playable Quest-Based Sect Trials, Dev Sandbox Removal, Stationary Tutorial NPCs & Roving Sprite Revamp**: Added `sect_trials.rs` (Examiners, Town Envoy Recruiters & Trial Invitation Writs, 5 physical courtyard/street trial quests with live gold objective pulse, prodigy direct **Inner Disciple** promotion, World Forge Custom Sect support, `ReplayCommand` determinism), removed `dev_sandbox.rs` / `dev_sandbox_ui.gd` / `F12`, froze all tutorial NPCs across `Ch. 1–12`, revamped **Ch. 5 & Ch. 9** tutorials, redrew `ow_bandit_raiders.png` (*Black Wind Scouting Pack*), `ow_sect_patrol.png`, `ow_nemesis_hunter.png`, plus 7 trial prop/item PNGs, fixed Blood-Pit Initiate `jackal_bandit` sprite override & `main.gd` Examiner dialogue hook, and pruned stale `.gd` scripts in `package.ps1` (`326/326` tests, `0` clippy warnings, CI `50615487489` 6/6 green).

### `v0.5.12` — Keep-Open Inventory, Studios, Storage Rings, PC Zoom & Grip Fixes ✅
- [x] Keep-Open Inventory Drawer (`Slim/Wide`, stacking, lock, gear deltas, `Q1..Q4`), Spatial Storage Rings & specialty auto-sorting bags, Split-Pane Crafting (`r`) & Three-Paths Cultivation (`v`) Studios, `Pick Up All`, decoupled Context Pills, resizable Chronicle, Toast banner, PC zoom/fullscreen fix (`F11`/`Alt+Enter`), idempotent `⠿` drag headers, `1×` World Atlas fit, and `3d`/`7d` dungeon refresh.

### `v0.5.11` — Save Manager, Cross-Version Saves, Draggable Windows, Scalable Hotbar & 5-Tab Settings ✅
- [x] Multi-slot Save Manager (`SAVE_VERSION = 11`, `MIN_COMPATIBLE_SAVE_VERSION = 1`, `[LOCKED]` copies, region-travel autosave, `user://saves/` migration, permanent Android signing keystore), universal cross-platform draggable chrome & staggered defaults, `70%–160%` Technique/Action bar scaling, Tutorial Academy fix, readable Patch Notes, 5-tab Settings (`60%–160%` D-Pad size), scrollable touch menus (`220 ms` debounce), `Look 🔍` cursor mode, HUD portrait tap, Weaver `Reset History`, portrait-safe reroll, Sect Founding/Architect balance gates, and Discord link.

### `v0.5.10` — Tutorial Academy, Dao Compendium, Multi-Platform CI & Android Touch HUD ✅
- [x] Title-screen 6-Chapter Tutorial Academy with live side-by-side comparison chambers, Safe Practice toggle & searchable Dao Compendium (`?`/`F1`); embedded core mods + multi-platform GitHub Actions matrix (Windows/Linux/macOS/Android; browser retired); Android landscape Touch HUD, `100%–200%` UI scale & external `.toml` modding.

### `V4.1–V4.6` — Living Architecture, Regional Towns, Furniture, Two-Stage Crafting & Feng Shui ✅
- [x] `104×68` → `144×96` tiered regional maps, windows with indoor LOS, bridges, swimming/river-sweep hazards, hot-spring bathhouses, 6 province-unique town styles, booby-trapped chests, concealed basements, town ownership tickets, two-stage material-inherited crafting, live `Shift+F` Feng Shui overlay & chronic exposure, Architect Mode (`F9`), custom family designer, 4-phase NPC daily schedules, and itch.io promo pack.

### `V3.1–V3.12` — `48×48` Pixel Art, Continental World, History Weaver, Empire, Alternate Paths & 4-Plane Immortal Realms ✅
- [x] `48×48` sprites, `96×96` 18-slot portraits & 2.5D autotiling (`V3.1`); `220×140` / `300×180` Continental Overworld, 6 Climate Provinces & edge-walking (`V3.2`); *Dwarf Fortress* World-History Weaver, Legends Encyclopedia & `ItemHistory` (`V3.3`); Sect career ladder, 6 Peaks & 4-Stream Quests (`V3.4`); Mortal Emperor & *Longqi* (`V3.5`); *Ti Xiu*, Pure Soul & Playable *Xinmo* (`V3.6`); *Tianji* leaderboards, masks & tournaments (`V3.7`); Faction territory wars, caravans & sieges (`V3.8`); Emergent alchemy, *Benming Fabao*, *Gu* jars & memory puppets (`V3.9`); Five-Phase tile chemistry, *Dianxue* & physician medicine (`V3.10`); Beast ecology, Yao-King tides & *Mijing* scrambles (`V3.11`); 4-Plane Immortal Overworlds, Celestial Court & *Diyu* (`V3.12`).

### `V2.1–V2.9` & `M0–M10` / `G` — Foundations, Godot 4.8 Migration & Core Systems ✅
- [x] Headless `bevy_ecs` deterministic core, TOML mod loader, `ChaCha8Rng` streams, FOV, anatomy/inventory/grades/durability, Qi/meridians/mishaps, save/load & replay (`M0–M1.10`); Godot 4.8 `godot_bridge` migration (`G`); Social Graph, Romance/Marriage/Heirs/Succession, Cultivation Crafts, Jianghu world sim, Sect Colony Mode, Immortal Court, Title/Settings (`M2–M10`); Wallet, Synth SFX, Elin 6-tab Profile, `NpcKnowledge` fog, Aimed Limbs, Golden Core Grades, Multi-Wave Tribulations, Yandere Obsession & Heart-Demon Oaths, Organ Alchemy, Captivity/Prisons, Auctions, Nemesis Board (`F8`), Custom Dao Arts, Sealing Arrays, *Duoshe* Possession, `80×50` Overworld, 5 non-human species, Corrupt Celestial Court & initial overworld sprites (`V2.1–V2.9`).
