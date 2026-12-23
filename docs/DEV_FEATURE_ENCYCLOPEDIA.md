# Xianlu — Developer Feature & Depth Encyclopedia (Internal Reference)

> **Audience:** Solo Developer only (do **not** publish verbatim as player-facing notes unless edited). Keep untracked locally unless you want it versioned in Git.
> **Snapshot Baseline:** `v0.5.20` (`2b203ee`, `SAVE_VERSION = 11`, `326/326` workspace tests green, `327` embedded core pixel-art sprites, `38` skills capped at `Lv.100`, `27` scenarios, `22` Boons / `22` Flaws, modularized `cultivation/`, `sim/`, `commerce/` submodules & playable `sect_trials.rs`).
> **Legend:**
> - **`[DEEP]`** — Multi-layered systemic loop, integrated into simulation ticks/AI/UI, with concrete costs, rewards, and failure states.
> - **`[MEDIUM-DEEP]`** — Functional gameplay loop with real mechanics and progression, usually backed by text modal or partial UI rather than a bespoke graphical studio.
> - **`[FOUNDATION / READY TO EXPAND]`** — Core data model and initial actions wired cleanly; primed for deeper balance, dedicated UI studio, or physical map choreography in **`v0.5.30`**.

---

## Quick Snapshot Dashboard

| Domain | Modules (`sim_core`) | TOML Data | Overall Depth | Dedicated Graphical UI? |
| :--- | :---: | :---: | :---: | :--- |
| [1. Core ECS, Turn Loop & Saves](#1-core-ecs-architecture-turn-energy-scheduler--determinism) | 10 | — | `[DEEP]` | Save Manager (`save_manager_ui.gd`) |
| [2. Worldgen, Biomes & World Forge](#2-continental-worldgen-regional-biomes--historical-world-weaver) | 6 | `biomes`, `worldgen`, `worlds` | `[DEEP]` | World Atlas + Stage-5 World Forge |
| [3. Qi Cultivation, Meridians & Tribulations](#3-qi-cultivation-ladder-14-meridians-tribulations--mishaps) | 3 | `realms`, `cultivation`, `daos`, `spirit_roots`, `physiques` | `[DEEP]` *(v0.5.30 tribulation scaling)* | Three-Paths Studio (`cultivation_studio_ui.gd`) |
| [4. Alternate Paths (*Ti Xiu*, Soul, Species, *Xinmo*)](#4-alternate-ascension-paths--playable-non-human-species) | 3 | `bodies`, `scenarios` | `[DEEP]` | Shared Three-Paths Studio |
| [5. 38 Skills (`Lv.1..100`), 8 XP Boosters & Custom Arts](#5-38-skills-lv1100-8-xp-boosters-custom-dao-art-synthesis--steles) | 3 | `daos`, `cultivation` | `[DEEP]` | Profile / Studio Hubs |
| [6. Inventory, Storage Rings, Crafting & Alchemy](#6-inventory-stacking-spatial-storage-rings-two-stage-crafting--emergent-alchemy) | 5 | `items`, `materials`, `recipes`, `grades`, `enchantments`, `autocollect` | `[DEEP]` | Keep-Open Drawer + Crafting Studio |
| [7. Dongfu Architect, Traps, Basements & Feng Shui](#7-dongfu-architect-mode-furniture-traps-secret-basements-swimming--feng-shui) | 4 | `furniture`, `formations` | `[MEDIUM-DEEP]` | Map overlay (`Shift+F`) + Architect popup |
| [8. Combat, Five-Phase Chemistry & Acupoints](#8-tactical-combat-five-phase-tile-chemistry-acupoints--spirit-ice) | 3 | `formations`, `mutations` | `[MEDIUM-DEEP]` | Range highlights + SFX/overlays |
| [9. Persona Stats, Beauty & Psychosis](#9-persona-stats-beauty-reactions-bone-sculpting--mad-daoist-psychosis) | 1 | `traits`, `portraits` | `[DEEP]` | Profile HUD tab + Floating Popups |
| [10. Social, Dialogue, Romance, Oaths & Clan Bloodlines](#10-social-bonds-romance-oaths-clan-bloodlines--npc-schedules) | 5 | `dialogue`, `names`, `portraits`, `traits` | `[DEEP]` | Dialogue Studio (`dialogue_studio_ui.gd`) |
| [11. Sects, Playable Trials, Monks/Beggars & Wars](#11-sects-colony-mode-vs-disciple-career-entrance-trials-peak-politics--faction-wars) | 4 | `factions`, `offices` | `[DEEP]` | Examiner Dialogue + Sect Hub |
| [12. Quests, Trade Cart, Auctions, *Tianji*, Nemesis & Organs](#12-4-stream-quests-tianji-pavilion-scrolls-auctions-nemesis-sealing--organ-alchemy) | 7 | `items`, `grades` | `[MEDIUM-DEEP]` *(v0.5.30 boards/Biaoju)* | Trade Studio + Quests/Jianghu Hubs |
| [13. Ecology, Beast Tides, Mounts, Herbs & Mijing](#13-beast-ecology-yao-king-tides-mounts-herb-breeding-heavenly-flames--mijing) | 1 | `creatures` | `[MEDIUM-DEEP]` | World Hub (`E`) |
| [14. Mortal Emperor & Jade Capital (*Longqi*)](#14-mortal-emperor-jade-capital-politics--imperial-longqi) | 1 | `offices`, `factions` | `[MEDIUM-DEEP]` | World Hub (`E` / `I`) |
| [15. 4-Plane Immortal Realms, Court & Diyu](#15-4-plane-immortal-overworlds-33-heaven-celestial-court--ten-hall-diyu) | 2 | `worlds`, `offices`, `realms` | `[FOUNDATION / MEDIUM-DEEP]` *(v0.5.30 studio + pixel maps)* | Legacy `]` / World Hub (`U`) |
| [16. Frontend, Godot 4.8 & Mobile Touch HUD](#16-frontend--godot-48-multi-platform-ui-architecture) | `frontend` + `godot_bridge` | `palettes` | `[DEEP]` | 10 Consolidated Studios + Touch HUD |

**Sections:** [1](#1-core-ecs-architecture-turn-energy-scheduler--determinism) · [2](#2-continental-worldgen-regional-biomes--historical-world-weaver) · [3](#3-qi-cultivation-ladder-14-meridians-tribulations--mishaps) · [4](#4-alternate-ascension-paths--playable-non-human-species) · [5](#5-38-skills-lv1100-8-xp-boosters-custom-dao-art-synthesis--steles) · [6](#6-inventory-stacking-spatial-storage-rings-two-stage-crafting--emergent-alchemy) · [7](#7-dongfu-architect-mode-furniture-traps-secret-basements-swimming--feng-shui) · [8](#8-tactical-combat-five-phase-tile-chemistry-acupoints--spirit-ice) · [9](#9-persona-stats-beauty-reactions-bone-sculpting--mad-daoist-psychosis) · [10](#10-social-bonds-romance-oaths-clan-bloodlines--npc-schedules) · [11](#11-sects-colony-mode-vs-disciple-career-entrance-trials-peak-politics--faction-wars) · [12](#12-4-stream-quests-tianji-pavilion-scrolls-auctions-nemesis-sealing--organ-alchemy) · [13](#13-beast-ecology-yao-king-tides-mounts-herb-breeding-heavenly-flames--mijing) · [14](#14-mortal-emperor-jade-capital-politics--imperial-longqi) · [15](#15-4-plane-immortal-overworlds-33-heaven-celestial-court--ten-hall-diyu) · [16](#16-frontend--godot-48-multi-platform-ui-architecture) · [Modules](#complete-module-inventory-createssim_coresrc) · [Data Files](#complete-data-inventory-modscore--28-files)

---

## 1. Core ECS Architecture, Turn Energy Scheduler & Determinism

- **Depth Rating:** `[DEEP]`
- **Primary Files:** `crates/sim_core/src/lib.rs`, `sim.rs`, `components.rs`, `systems.rs`, `events.rs`, `rng.rs`, `spatial.rs`, `fov.rs`, `grid.rs`, `explore.rs`, `save.rs`, `crates/frontend/src/game.rs`, `crates/godot_bridge/src/saves_mods.rs`
- **What Exists & Exact Mechanics Today:**
  - Pure headless deterministic ECS (`bevy_ecs = "0.20"`), zero rendering/windowing/audio imports.
  - Seeded `ChaCha8Rng` (`SimRng` split into deterministic sub-streams via `rng::streams`); `BTreeMap`/`BTreeSet` everywhere (never iterates `HashMap`).
  - Unified player/NPC model: player control is strictly the `DirectPlayerControl` component; colony mode hands control to `CommanderCursor` + `SettlementJobBoard`.
  - Energy-based turn scheduler with spatial indexing (`spatial.rs`), shadowcasting FOV (`fov.rs` with `SteamFog` opacity hook), and `TICKS_PER_DAY` day/night pacing.
  - **Cross-Version Saves (`save.rs`):** `SAVE_VERSION = 11`, `MIN_COMPATIBLE_SAVE_VERSION = 1`, `#[serde(default)]`, `deserialize_forgiving_opt` on `EntitySave::intent` and `SaveGame::replay`. `sanitize_entities_for_load` gracefully prunes missing modded items/mutations/physiques, preserves player-crafted `CustomArtsRegistry` techniques, and remaps deleted creature/root/biome IDs instead of crashing on load.
  - Separate `autosave.json` triggered on floor/tile/overworld travel (skipped during Tutorial Academy). Unlimited named save slots, duplicate copies, `[LOCKED]` write/delete protection, JSON import/export, and `SaveSummary` displaying character name, realm, zone, day/turn, seed, and `game_version`.
  - Unified `user://saves/` across Windows, Linux, macOS, Android, and iOS; desktop automatically migrates legacy portable `saves/*.json`.
  - Deterministic `ReplayLog` for regression testing exact action histories.
- **Limitations / Expansion Hooks:**
  - Replay format breaks only on fundamental command-enum removals (forgivingly dropped via `deserialize_forgiving_opt`).
  - Multi-floor / multi-tile active simulation still ticks one active chunk + lightweight abstract `world_sim` background ticks.

---

## 2. Continental Worldgen, Regional Biomes & Historical World Weaver

- **Depth Rating:** `[DEEP]`
- **Primary Files:** `crates/sim_core/src/overworld_map.rs`, `worldgen.rs`, `world_history.rs`, `world_sim.rs`, `mapgen.rs`, `dungeon.rs`, `mods/core/biomes.toml`, `worldgen.toml`, `worlds.toml`, `godot/xianlu/atlas_compendium_ui.gd`
- **What Exists & Exact Mechanics Today:**
  - Overworld map sizes: `80×50`, `220×140`, and `300×180` tiles with continental elevation, rivers, coastlines, and **6 Climate Provinces** (wind/humidity/temperature).
  - Players can enter **any** random wild tile on the overworld, not just named settlements.
  - **Regional Town & Sect Architectures:** Distinct layout plans per region/biome; Sect compounds and the Jade Imperial Capital scale multi-tile footprints proportionally with world size.
  - **Pre-Embark History Weaver (`world_history.rs`):** Generates `150–1,000` years of wars, sect rises/falls, betrayals, patriarch deaths, and relic losses before spawn. Fallen sects leave physical **Causal Fallen Ruins** (`fallen_immortal_ruins` / era ruins) housing patriarch remnants/lost manuals. Players can step `+10 Yrs`, `+50 Yrs`, `Play`, or `Reset History` back to Year 0 without rerolling their customized portrait.
  - **Dungeon Refresh (`dungeon.rs`):** Village/local dungeons repopulate once their boss monster is cleared or after a set turn cooldown so players don't permanently exhaust local content.
  - **Interactive World Atlas (`atlas_compendium_ui.gd`):** 4 overlays (*Terrain & Provinces*, *Faction Territory*, *Spirit-Vein Density*, *Landmarks & Fog*), `1x/2x/3x` zoom, Provincial Teleport Arrays, and Safe 2-Tap travel confirmation on touch.
- **Shipped in `v0.5.20`:**
  - **Custom Year-0 / Scheduled Sect Architect**, **Mythic `420×260` continent size**, **3 World Density sliders (`60%–220%`)**, and vibrant province atlas colors are all live inside Stage 5 of `char_wizard_ui.gd` (`ProtectedAnchor` vs. `OrganicHistory` causal ruins).
- **Limitations / Next Targets:**
  - Weather-driven Spirit-Skiff sailing speeds, cartographer fog-scroll merchants, animated caravan icons on the Atlas, and custom era-stratified tilesets remain roadmap items.
  - World map movement still uses discrete tile-enter transitions rather than seamless infinite chunk streaming.

---

## 3. Qi Cultivation Ladder, 14 Meridians, Tribulations & Mishaps

- **Depth Rating:** `[DEEP]` *(v0.5.30: exponential tribulation scaling + 9-wave Celestial Gate)*
- **Primary Files:** `crates/sim_core/src/cultivation/{mod,tribulation,techniques,views}.rs`, `weiya.rs`, `meridians.rs`, `mishaps.rs`, `scene_popups.rs`, `mods/core/realms.toml`, `cultivation.toml`, `daos.toml`, `spirit_roots.toml`, `physiques.toml`, `godot/xianlu/cultivation_studio_ui.gd`
- **What Exists & Exact Mechanics Today:**
  - **19 Realms (`realms.toml`):** Mortal (`order 0`) → Body Tempering (`1`, 9 layers) → Qi Condensation (`2`, 9 layers) → Foundation Establishment (`3`, 4 stages) → Core Formation (`4`) → Nascent Soul (`5`) → Soul Transformation (`6`) → Void Refinement (`7`) → Body Integration (`8`) → Mahayana (`9`) → Tribulation Transcendence (`10`) → **8 Immortal Realms** (`True Immortal` → `Earth` → `Heaven` → `Mystic` → `Golden` → `Taiyi` → `Daluo` → `Immortal Monarch`).
  - **21 Spirit Roots (`spirit_roots.toml`):** `no_root` (`0%`), pseudo/quad/triple/dual, mutated (`thunder`, `ice`, `wind`, `storm`, `void`), and 6 pure Heavenly roots (`160%`). Note: `heavenly_root` & `metal_heavenly_root` share display name `"Heavenly Metal Root"` (deduplicated in UI, both kept in TOML for save compatibility).
  - **18 Innate Physiques & Bloodlines (`physiques.toml`):** Weighted birth rolls, heritable traits (`heritable = true`), stat modifiers, `qi_percent`, `lifespan_bonus`, and `heart_demon_percent`.
  - **14 Internal Meridians + External Limbs (`meridians.rs`):** Individual meridian health/blockage/damage state affecting Qi Flow % and Tribulation Readiness; external limbs suffer combat penalties until healed.
  - **Golden Core Grades (`1..9`):** At Core Formation, grade scales bonus HP (`(9-g)*4`), Accuracy (`(9-g)*2`), and Max Qi (`+8%` per tier).
  - **Weather Elemental Resonance:** Current province weather modifies meditation rates for matching affinities.
  - **Chunked Meditation & Option B Split-Seal Breakthrough Ceremony:** `1 Turn / 1 Day / 7 Days / Until Bottleneck` stops cleanly on hostile threat or bottleneck (`validate_breakthrough().is_ok()` check fixed in `v0.5.12`). Breakthroughs launch a landscape Split-Seal ceremony popup with `48×48` pixel medallion emblem, flavor prose, and stat diff readout.
  - **Multi-Wave Heavenly Tribulations & Qi Mishaps (`mishaps.rs`):** Lightning/demon waves scaled by realm (`1..5` waves); failed breakthroughs drain Qi, wound HP, halve stage progress, and roll `deviation_chance` into permanent mutations (`extra_arm`, `bronze_skin`, `cracked_meridians`, `qi_leak`, `heaven_glimpse`, etc.).
- **Shipped in `v0.5.20`:** Exponential `1.8×–2.4×` major realm leaps up to *Immortal Monarch* (with natural Qi-armor `DEF` & `ATK`) and ***Weiya*** aura suppression/pierce stances (`weiya.rs`).
- **Remaining `v0.5.30` Balance Gap:**
  - `tribulation.rs` bolt damage is still flat (`6 + (order-3)*4 + wave*3`), `ascend_to_immortal_realm` uses flat `180` damage, and `heart_demon_shadow` / `tribulation_lightning_spirit` don't scale to exponential realms. Phase 4 replaces this with realm-scaled bolts (`~32%–52%` baseline Max HP), stat-mirroring Heart-Demon clones, and a unified **9-Wave Nine-Heavens Ascension Storm** opening a physical `golden_celestial_gate`.

---

## 4. Alternate Ascension Paths & Playable Non-Human Species

- **Depth Rating:** `[DEEP]`
- **What Exists & Exact Mechanics Today:**
  - **Body-Tempering (*Ti Xiu*) Track (`TiXiuTrack`):** 9 realms (`Sinew & Skin` → `Bronze Bones` → `Iron-Clad Viscera` → `Visceral Blood-Furnace` → `Golden Jade Marrow` → `Diamond Vajra Sovereign` → `Dragon-Elephant Body Saint` → `Undying Martial Saint` → `Shatter-Void Body God`), `blood_vitality`, `crucible_progress`, weighted iron shackles, `FeastBeastMeat`, `BoilingYaoBloodBath`, `Lava/Glacier/Gravity` crucible tempering, and `PunchAscensionThunder`.
  - **Pure Soul Sovereign Track (`PureSoulTrack`):** 6 tiers, `RefineSoulSense`, `AstralNightProjection`, `CastIllusionDomain`, and `FormTelekineticBladeArray`.
  - **Unified Three-Paths Studio (`cultivation_studio_ui.gd`):** Dynamic `88×104` pixel-art scrolls for Qi, Body (*Ti Xiu*), and Soul, chunked cultivation buttons on all 3 paths, inline alert boxes inside panels (no hidden floating toast behind modals), and Option B Split-Seal ceremonies (`qi`, `body`, `soul`, `sect` emblems).
  - **6 Playable Non-Human Species (`species.rs`):** `Human`, `Spirit Beast` (*Huaxing* disguise/pills), `Sword Spirit` (devour metals, fly early, companion wielder), `Plant Spirit` (lotus deity rooting into spirit soil), `Yin Ghost / Jiangshi` (wall phasing, sunlight hazard), `Four-Arm Bronze Automaton` (stone-fueled, poison immune), plus **`Heart Demon (Xinmo)`**.
  - **Parasitic *Xinmo* Possession (`possession.rs`, `ascension_paths.rs`):** Whisper host flaws, enter Mind-Sea, duel host's Natal Soul, masquerade, plant Demon Seeds, and body-hop into new vessels.
- **Shipped in `v0.5.20`:** Exclusive **`no_root` / abandoned shattered-dantian** gate on post-9th-Layer **Unbound Body-God** limit-break, Zero-Qi Fist martial arts (`Star-Plucking Suplex`, `Indestructible Vajra Bell`), Limit-Break Ceremony popup, and mid-run Dantian Reconstruction fork.
- **Limitations / Expansion Hooks:**
  - `PunchAscensionThunder` still ascends instantly without a storm (`v0.5.30` Phase 4 upgrades it to the unified 9-Wave Celestial Gate Ascension!).
  - `Xinmo` lacks an interactive NPC day-cycle puppet dialogue view where you whisper mid-conversation with the host's lovers/elders.
  - Environmental lava/glacier/gravity tiles on local cavern floors aren't all directly interactive tempering stations yet.

---

## 5. 38 Skills (`Lv.1..100`), 8 XP Boosters, Custom Dao Art Synthesis & Steles

- **Depth Rating:** `[DEEP]`
- **Primary Files:** `crates/sim_core/src/skills.rs`, `dao_creation.rs`, `knowledge.rs`, `mods/core/daos.toml`, `cultivation.toml`
- **What Exists & Exact Mechanics Today:**
  - **38 Core Proficiencies (`SkillId::ALL`):** Split across `Martial`, `Footwork`, `Cultivation`, and `Crafts` — including all **12 Life & Gathering skills** (*Herbalism, Mining, Logging, Fishing, Cooking, Appraisal, Farming & Herb Gardening, Guqin Music, Pickpocketing, Weightlifting, Shrine Faith, & Dream-Cultivation*).
  - **Reachable `Lv.1..100` Cap & 8 Stackable XP Boosters:** `MAX_SKILL_LEVEL = 100` with milestone perks (`Lv.25` Expert / `Lv.50` Master / `Lv.75` Grandmaster / `Lv.100` Peerless Dao Saint) boosted by Wit, Affinity, Tool Grade, Tea/Wine/Incense, Feng Shui/Peak, Mentor Guided Insight, Manuals/Dreams, and Boons.
  - **Skill Acquisition:** Organic awakening, NPC tuition (silver, bond, or extortion), Divine-Sense combat observation, and *Qiyu* encounters. Plus procedural unique NPC signature styles (`SkillRegistry`).
  - **Custom Dao Art Synthesis (`dao_creation.rs`):** Foundation+ custom martial arts & cultivation methods (`CustomArtsRegistry` preserved across save sanitization).
  - **Knowledge & Sword-Scar Steles (`knowledge.rs`):** Ancient steles grant technique enlightenment and Dao points.
- **Limitations / Expansion Hooks:**
  - Skill UI lives inside a Profile tab rather than a dedicated graphical skill tree / mastery radar.
  - Fishing/Cooking currently use quick interactions rather than minigame/recipe synergy windows.

---

## 6. Inventory Stacking, Spatial Storage Rings, Two-Stage Crafting & Emergent Alchemy

- **Depth Rating:** `[DEEP]`
- **Primary Files:** `crates/sim_core/src/storage_stacking.rs`, `inventory_view.rs`, `items.rs`, `crafts.rs`, `natal_alchemy.rs`, `mods/core/items.toml`, `materials.toml`, `recipes.toml`, `grades.toml`, `enchantments.toml`, `autocollect.toml`, `godot/xianlu/inventory_bar_ui.gd`, `crafting_studio_ui.gd`
- **What Exists & Exact Mechanics Today:**
  - **Exact-Variant Stacking & Locking (`storage_stacking.rs`):** Identical items stack cleanly ONLY when base ID, quality, grade, and modifier state match (materials stack cleanly); players can lock `[L]` prized items against accidental sale/drop/consume.
  - **Spatial Storage Rings & Cosmos Pouches:** Extradimensional capacity scaled by Cultivation Realm & Divine Sense; defeated elders and rivals can drop lootable enemy Storage Rings.
  - **Auto-Sorting Sub-Containers:** One-tap `Auto-Bag` routes herbs, pills, ores, manuals, etc. into specialty pouches (Herb Satchels, Pill Gourds, Ore Pouches, Sword Boxes).
  - **Keep-Open Inventory Drawer (`inventory_bar_ui.gd`):** Non-blocking dockable drawer with `Slim/Wide` toggle, category tabs (`All / Gear / Pills / Mats / Bags`), sort cycling, and **4-slot Item Quickbar (`Q1..Q4`)** separated from the Technique bar (`[1]..[8]`). Loot tiles also support **`Pick Up All`** and keep loot menus open until empty or dismissed.
  - **Two-Stage Material-Inheriting Crafting (`crafts.rs`, `crafting_studio_ui.gd`):** Split-pane Crafting & Refinement Studio detects live nearby Workstations (Anvil, Carpentry Bench, Kiln, Loom, Pill Cauldron, Inscription Desk, Spirit Furnace), wraps material requirement labels cleanly, previews Five-Element material inheritance, supports batch crafting, and never auto-closes on missing materials. Equipment upgrades `+1..+9` via whetstones.
  - **Emergent Cauldron Alchemy (`natal_alchemy.rs`):** 4 flame tiers, pill toxicity/poison buildup, cauldron overdrive explosions, **9-tier *Benming* Natal Fabao** bonding, Gu venom jars, and bronze puppet crafting.
- **Limitations / Expansion Hooks:**
  - Alchemy Cauldron elemental synergy matrix (freeform 3-slot pill synthesis + recipe discovery notebook) and physical manifested Artifact Spirit companions (`ProjectArtifactSpiritAvatar`) are planned extensions.
  - Artifact stele rubbing / counterfeit relic forging with Scholar appraisal checks not yet added.
  - Inventory drag-and-drop between pouches and visual icon grid thumbnails remain future polish.

---

## 7. Dongfu Architect Mode, Furniture, Traps, Secret Basements, Swimming & Feng Shui

- **Depth Rating:** `[MEDIUM-DEEP]`
- **Primary Files:** `crates/sim_core/src/dongfu.rs`, `furniture.rs`, `swimming.rs`, `surfaces.rs`, `mods/core/furniture.toml`, `formations.toml`
- **What Exists & Exact Mechanics Today:**
  - **Architect / Building Mode (`dongfu.rs`):** Validates and consumes `BuildKind::required_materials()`, blocks placement on stairs, water, map boundaries, and duplicate stacked structures.
  - **Furniture & Traps (`furniture.rs`):** Beds, pill racks, weapon stands, bath tubs, shrines, booby-trapped chests, and concealed trapdoor basements.
  - **Bathhouse & River Swimming (`swimming.rs`):** Bathing restores hygiene and grants temporary buffs (speed/vitality/beauty poise). Without Sword-Flight or Qinggong, characters can swim canals/wilderness rivers at risk of stamina drain, currents sweeping them downstream, and drowning.
  - **Live Five-Element Feng Shui (`Shift+F`):** Evaluates rooms on Five-Element balance, exits, filth/corpses, and auspicious placement; good rooms passively buff cultivation, while ominous *Sha-Qi* rooms inflict sickness/injury/death risk over prolonged stays.
- **Limitations / Expansion Hooks:**
  - Architect Mode uses a popup menu instead of a compact side-docked RimWorld/Sims-style brush palette that stays open while clicking tiles.
  - Indoor room visibility works via FOV, but multi-tile furniture sprite art and aged wine-cellar burying potency bonuses are still basic.

---

## 8. Tactical Combat, Five-Phase Tile Chemistry, Acupoints & Spirit-Ice

- **Depth Rating:** `[MEDIUM-DEEP]`
- **Primary Files:** `crates/sim_core/src/martial_medicine.rs`, `duels.rs`, `surfaces.rs`, `mods/core/formations.toml`, `mutations.toml`
- **What Exists & Exact Mechanics Today:**
  - Aimed body-part attacks, bleed/cripple limb injuries (`meridians.rs`), knockback, stealth/ambush multipliers, and ranged Sword Qi / hidden weapons.
  - **Surface Chemistry (`surfaces.rs`):** Oil + Fire ignition, Water + Lightning conduction, Blood, Poison mist, and `SteamFog` (integrated into FOV opacity checks!).
  - **Wuxia Medicine & Tricks (`martial_medicine.rs`):** *Dianxue* acupoint sealing, control poison leash pills, martial combo chains, and multi-decade **Spirit-Ice Entombment** hibernation.
  - **Formal Duels (`duels.rs`):** Honor/spar/life-or-death challenge framework.
- **Limitations / Expansion Hooks:**
  - Visual turn-by-turn AoE choreography for placed formation glyphs during sieges and live heir distress-call wakeups during Spirit-Ice hibernation are not yet wired.
  - `Arts (P)` is currently a text modal rather than a visual acupoint/combo builder studio.

---

## 9. Persona Stats, Beauty Reactions, Bone-Sculpting & `"Mad Daoist"` Psychosis

- **Depth Rating:** `[MEDIUM-DEEP]`
- **Primary Files:** `crates/sim_core/src/persona_stats.rs`, `mods/core/traits.toml`, `portraits.toml`
- **What Exists & Exact Mechanics Today:**
  - 8 tracked attributes: **`Beauty`**, **`Presence`**, **`Wit`**, **`Constitution`**, **`Willpower`**, **`Fortune`**, **`Hygiene`**, and **`Sanity`** (plus `sculpt_botches`).
  - **Beauty System:** Extreme ugliness provokes nausea, insults, or hostile mob beatings unless concealed behind a mask/veil (`silk_face_veil`, `bamboo_hat`, `veil_cloak_talisman`); Immortal Realm residents treat beauty as mundane since nearly everyone there is beautiful.
  - **Bone-Sculpting:** Starting at Foundation Establishment, cultivators can reshape their face (risking botch scars!).
  - **Sanity & Psychosis:** Low sanity triggers hallucinations and risks the `"Mad Daoist"` psychotic state (dangerous social penalties paired with weird insight sparks).
- **Shipped in `v0.5.20`:** Deed-based organic **Persona Stat Growth** (`grow_persona_stat`) wired into breakthroughs, tribulations, crucibles, baths, duels, and social deeds.

---

## 10. Social Bonds, Romance, Oaths, Clan Bloodlines & NPC Schedules

- **Depth Rating:** `[DEEP]`
- **Primary Files:** `crates/sim_core/src/social.rs`, `oaths.rs`, `family.rs`, `portrait.rs`, `names.rs`, `mods/core/dialogue.toml`, `names.toml`, `portraits.toml`, `traits.toml`
- **What Exists & Exact Mechanics Today:**
  - **Multi-Axis Social Graph (`social.rs`):** Tracks goodwill, romance, trust, rivalry, and obsession per entity pair; supports gift-giving, tutoring, recruiting, Dual Cultivation, and 4-phase NPC daily schedules (dawn/day/dusk/night patrols & sleep).
  - **Sworn Oaths (`oaths.rs`):** Sworn Sibling, Master-Disciple, and Dao-Partner vows; breaking an oath inflicts severe Heart-Demon & karma backlash.
  - **Clan Bloodlines & Succession (`family.rs`):** Marriage, children inheriting `heritable` physiques/bloodlines, **Clan Spirit-Tablets**, and playing on as your heir after death. Custom Family Designer supported during Character Creation.
  - **19-Layer Procedural Pixel Portraits (`portrait.rs`):** Decoupled from `world_seed` so rerolling the world keeps your portrait intact; reflects species, robes, scars, hair, crowns, veils, and aura.
- **Limitations / Expansion Hooks:**
  - Dialogue system (`dialogue.toml`) could be far richer with mood-reactive branching conversations, eavesdropping, and gossip chains (planned alongside the Beggar Sect revamp!).
  - Clan family tree and sworn oaths currently display in text modals (`t`) rather than a visual lineage chart inside `Status`.

---

## 11. Sects (Colony Mode vs. Disciple Career), Entrance Trials, Peak Politics & Faction Wars

- **Depth Rating:** `[DEEP]`
- **Primary Files:** `crates/sim_core/src/sect.rs`, `sect_politics.rs`, `sect_trials.rs`, `faction_wars.rs`, `mods/core/factions.toml`, `offices.toml`
- **What Exists & Exact Mechanics Today:**
  - **Dual Playstyle:** Founding a sect unlocks Colony Commander mode (`CommanderCursor` + `SettlementJobBoard` + `ColonistAI`), OR players can join existing sects across **4 Traditions** (*Orthodox*, *Unorthodox / Demonic*, *Golden Bell Monastery / Fomen*, *Nine-Knot Beggars' Sect / Gaibang*).
  - **Playable Quest-Based Sect Entrance Trials (`sect_trials.rs`):** Registered and turned in through badged **Gate Examiners** (plus **Town Envoy Recruiters** handing out Trial Invitation Writs pinned to the Atlas & `Quests (J)`), with live gold tile pulses across physical courtyard stages: Orthodox 3-Gate (*Heart-Mirror, Spirit Pillar, 1v1 Spar*), Demonic Blood-Pit (*2 Initiates, 1 HP haul-out retry, Iron Tally & rival fate*), Golden Bell Monastery (*Lotus Basin & Bell, Arhat Spar, 3 Incense Vows*), Beggars' Sect (*Beg 2 passersby, Eavesdrop, Three-Stick Bout*), and `35c` Sweeper Chores (3 debris tiles). Prodigies earn direct **Inner Disciple** rank (or **2-Knot Pouch**), with full World Forge Custom Sect support.
  - **Sect Founding & Breakaway Balance Gates:** Both `found_sect_midrun` and `Defect & Found Breakaway Sect` enforce Foundation+ realm (or Body/Soul Tier 2+), non-HQ parcel, `+15` Jianghu Fame or Land Deed, and silver cost (`100c`). Facility designations cost Spirit Stones/silver on valid dry tiles.
  - **Peak Politics & Faction Wars (`faction_wars.rs`):** 6 Peaks, Elder Council voting, Merit Hall tasks, dynamic off-screen Faction Wars, Supply Caravans, and 3-wave Sect Gate Sieges.
- **Limitations / Expansion Hooks:**
  - Entrance trial is currently resolved via action check + prose popup rather than a playable 1v1 courtyard arena ring or 3-Gate Illusion/Pillar/Spar sequence.
  - Playable 7-Year Sect Tournament brackets, distinct physical peak architecture maps (Sword Peak cliffside sparring ring, 5-story Scripture Tower), and a Monastic/Buddhist Sect + Beggar Sect (beg/eavesdrop) are roadmap expansions.
  - `Sect (F6)` and `Wars (W)` use separate popup/text modals rather than a unified Sect Hall & War Table studio.

---

## 12. 4-Stream Quests, Tianji Pavilion Scrolls, Auctions, Nemesis, Sealing & Organ Alchemy

- **Depth Rating:** `[MEDIUM-DEEP]`
- **Primary Files:** `crates/sim_core/src/quests.rs`, `tianji_scrolls.rs`, `commerce.rs`, `nemesis.rs`, `sealing.rs`, `captivity.rs`, `organs.rs`
- **What Exists & Exact Mechanics Today:**
  - **4-Stream Quests (`quests.rs`):** Quest Boards, Tavern rumors, direct NPC requests, and Mercenary contracts (press `j` to track active/completed contracts).
  - **Tianji Pavilion Scrolls (`tianji_scrolls.rs`):** Dynamic Top-10 leaderboards (Young Dragons, Monsters, Beauties, Divine Artifacts), masked alias anonymity, exposed bounties, and face-value merchant reputation hooks.
  - **Commerce & Black-Market Auctions (`commerce.rs`):** Regional merchants with restocking tables + 3-round bidding auctions that trigger grudges/ambushes from outbid rivals.
  - **Nemesis Board (`nemesis.rs`):** Shadow-of-Mordor style recurring rivals who track grudges, survive escapes, level up, and get promoted.
  - **Sealing Arrays (`sealing.rs`):** 4-pillar containment formations to seal powerful cultivators/beasts in place.
  - **Captivity & Prisons (`captivity.rs`):** Subdue, imprison in dungeon cells, interrogate, ransom, enslave, or mind-wipe captives.
  - **Organ Alchemy & Corpse Harvesting (`organs.rs`):** Harvest organs/beast cores from fallen bodies for alchemy or chimera grafting with mutation/sanity trade-offs.
- **Shipped in `v0.5.20`:** Split-pane **`TradeStudioUI`** (cart + haggle + 3-round Auctions), **`DialogueStudioUI`**, and consolidated **`Quests / Jianghu` Hub Studios** are live.
- **Limitations / `v0.5.30` Targets:**
  - `QuestLog::default()` still pre-seeds Turn-1 commissions; `v0.5.30` Phase 2 removes thin-air quests in favor of physical **Town Bulletin Boards**, **Sect Task Steles**, **Teahouse Rumor Tables**, and tactical ***Biaoju* caravan skirmishes**.
  - Printable physical `tianji_jade_scroll` pamphlets decrypting `???` slots on read & broker alias-erasing fees are planned polish.

---

## 13. Beast Ecology, Yao-King Tides, Mounts, Herb Breeding, Heavenly Flames & Mijing

- **Depth Rating:** `[MEDIUM-DEEP]`
- **Primary Files:** `crates/sim_core/src/ecology_phenomena.rs`, `mods/core/creatures.toml`
- **What Exists & Exact Mechanics Today:**
  - Living monster evolution, province-wide Beast Tide waves, spirit-beast taming & combat mounts, 5-element spirit-soil herb cross-breeding, collectible sentient Heavenly Flames, collapsing *Mijing* pocket realms, and *Weiya* aura probing.
- **Limitations / Expansion Hooks:**
  - Physical multi-tile Yao-King Herald boss spawns on local chunks during Beast Tides and a visual mount stable / herb garden plot UI remain roadmap upgrades.
  - Currently accessed through a single text modal (`World (E)`).

---

## 14. Mortal Emperor, Jade Capital Politics & Imperial *Longqi*

- **Depth Rating:** `[FOUNDATION / MEDIUM-DEEP]`
- **Primary Files:** `crates/sim_core/src/mortal_empire.rs`, `mods/core/offices.toml`, `factions.toml`
- **What Exists & Exact Mechanics Today:**
  - 9 civil/military court ranks in the Jade Imperial Capital, *Jinshi* exams, Six Ministries vs. Eunuch Cabal vs. Royal Clan faction balance, **Imperial Dragon-Qi (*Longqi*)** suppressing cultivator Qi spells inside the capital, plus puppet-emperor vs. Dragon-Slaying Coup tracks.
- **Limitations / Expansion Hooks:**
  - Interactive poetry/law/stratagem exam trivia, dedicated physical Dragon-Throne Hall interior floor, and Emperor decree broadcasts (taxes, levies, censors) are future depth passes.
  - Currently surfaced only in the `Empire (I)` text modal.

---

## 15. 4-Plane Immortal Overworlds, 33-Heaven Celestial Court & Ten-Hall Diyu

- **Depth Rating:** `[FOUNDATION / MEDIUM-DEEP]`
- **Primary Files:** `crates/sim_core/src/immortal.rs`, `diyu_celestial.rs`, `mods/core/worlds.toml`, `offices.toml`, `realms.toml`
- **What Exists & Exact Mechanics Today:**
  - **4 Immortal Planes (`worlds.toml`):** *Jade Cloud Lower Heaven*, *Crimson Firmament*, *Void-Astral Sea*, and *Empyrean Court Capital*.
  - **Time Dilation:** `1:12` up to `1:60` mortal-to-immortal time gap; mortal clans age decades while you spend months upstairs.
  - **Heavenly Court Offices (`diyu_celestial.rs`):** Official seats (e.g., *Thunder Patrol Envoy*), mortal shrine faith/incense economy, Censorate corruption audits & Lightning-Whip punishments.
  - **Endgame Heists & Underworld:** *Yaochi Peach Orchard & Pill Furnace* heist triggers, *Ten-Hall Diyu* Yellow Springs soul rescue, and Samsara reincarnation cycling with `awakened_memory_pct`.
- **Limitations / `v0.5.30` Targets:**
  - **Phase 5 Studio Upgrade:** Replace legacy `]` / `U` text popups with a **Native Heavenly Court & Immortal Planes Studio UI** featuring **left-pane pixel-art layout diagrams (`heavenly_court_map_ui.gd`)** vaguely depicting the **4 Immortal Planes cosmology above the Mortal Jianghu & *Diyu***, the **Heavenly Court palace layout** (*Nantianmen*, Six Ministries, Censorate Audit Tower & *Lingxiao* Hall), and a **Ten-Hall *Diyu* sketch**.
  - Physical navigable Diyu floor map, stealth patrol map for Yaochi Peach Heist, cross-world shrine decree broadcasting on descent, and auto-restoring 1 past-life signature Dao art at `50%/100%` reincarnation memory remain future V5+ expansions.

---

## 16. Frontend & Godot 4.8 Multi-Platform UI Architecture

- **Depth Rating:** `[DEEP]`
- **Primary Files:** `crates/frontend/src/game.rs`, `input.rs`, `sprites.rs`, `ui/mod.rs`, `ui/studios.rs`, `ui/studios_phase5.rs`, `ui/status.rs`, `ui/modals.rs`, `ui/menus/{mod,execute,execute_jianghu}.rs`; `crates/godot_bridge/src/{lib,char_weaver,saves_mods,snapshots_atlas,view_models}.rs`; `godot/xianlu/{main,ui_theme,title_char_ui,char_wizard_ui,settings_ui,status_modal_ui,save_manager_ui,atlas_compendium_ui,inventory_bar_ui,crafting_studio_ui,cultivation_studio_ui,three_paths_scroll_ui,ceremony_scene_popup_ui,trade_studio_ui,dialogue_studio_ui,studio_hub_ui,map_renderer,sfx}.gd`, `palette.gdshader`
- **What Exists & Exact Mechanics Today:**
  - **Visual Pipeline:** 32-color biome-palette GLSL shader (`palette.gdshader`), **320+ revamped pixel-art sprites** (incl. trial props, Black Wind Scouting Pack, Azure Cloud Sword Patrol & Nemesis Hunter; deduplicated embedded core load + quantize cache), floating damage/feedback text, procedural Web/PCM SFX (`sfx.gd`).
  - **10 Consolidated Studios & Wizard (`v0.5.20`):** Keep-Open Inventory Drawer (`Slim/Wide`, `Q1..Q4`), Split-Pane Crafting Studio, Unified Three-Paths Cultivation Studio (`88×104` dynamic scrolls + Limit-Break/Dantian Fork), Split-Seal Ceremony Popup (`48×48` emblems), Adaptive Stall Trade & Haggle Cart (`trade_studio_ui.gd`), Mood-Reactive Dialogue (`dialogue_studio_ui.gd` with Examiner/Recruiter trial registration & turn-in), Consolidated Hub Studios (`studio_hub_ui.gd`), and **5-Stage Character Creation & World Forge Wizard (`char_wizard_ui.gd`)**.
  - **Performance & Modularization:** `item_quickbar_json`, O(1) `player_hud_summary`, revision-gated portrait/minimap/layout/panel caches, pre-filtered `world_atlas_data_impl`, and split Rust submodules (`cultivation/{mod,tribulation,techniques,views}.rs`, `sim/{mod,spec,views}.rs`, `commerce/{mod,auctions}.rs`).
  - **Desktop & Mobile Parity:** Draggable windows with clamped z-index tiers (`0/10/25/35/45`), scalable Technique Bar (`70–160%`), UI Scale (`100–200%`), independent D-Pad Size (`60–160%`), `DEVICE_ID_EMULATION` touch-event guard, Safe 2-Tap Confirm + `✓ Proceed` pill, Look `🔍` Cursor Mode, touch-drag `ScrollContainer` helper (`configure_touch_scroll`), floating `☰` fallback when hiding menu bar, collapsible Chronicle log with resize toggle, 6-tab Elin-style Character Profile, **12-Chapter Tutorial Academy (`Ch. 7–12` Masterclasses)**, and searchable Dao Compendium.
  - **Multiplatform Builds & Distribution:** Automated GitHub Actions (`multiplatform-release.yml`) shipping Windows x64, Linux x64, macOS Universal, and signed Android ARM64 APK (`v0520`; permanent keystore outside repo; browser builds retired). External `.toml` modding supported from Android `user://` and desktop `mods/`.
- **Limitations / Next Targets:**
  - Deepening handcrafted cosmology & lore lexicon inside `Dao Compendium` / `Legends Encyclopedia`.
  - Optional batch alchemy/disassembly presets, auto-loot filters, companion tactics, and selective province/era rerolls.
  - Optional iOS `.xcframework` packaging.

---

## Complete Module Inventory (`crates/sim_core/src/`)

`ascension_paths.rs` · `captivity.rs` · `commerce/{mod,auctions}.rs` · `components.rs` · `content.rs` · `crafts.rs` · `cultivation/{mod,tribulation,techniques,views}.rs` · `dao_creation.rs` · `destiny.rs` · `diyu_celestial.rs` · `dongfu.rs` · `duels.rs` · `dungeon.rs` · `ecology_phenomena.rs` · `events.rs` · `explore.rs` · `faction_wars.rs` · `family.rs` · `fov.rs` · `furniture.rs` · `grid.rs` · `immortal.rs` · `interact.rs` · `inventory_view.rs` · `items.rs` · `knowledge.rs` · `lib.rs` · `mapgen.rs` · `martial_medicine.rs` · `meridians.rs` · `mishaps.rs` · `mortal_empire.rs` · `names.rs` · `natal_alchemy.rs` · `nemesis.rs` · `oaths.rs` · `organs.rs` · `overworld_map.rs` · `persona_stats.rs` · `portrait.rs` · `possession.rs` · `profile.rs` · `quests.rs` · `rng.rs` · `save.rs` · `scenarios.rs` · `scene_popups.rs` · `sealing.rs` · `sect.rs` · `sect_politics.rs` · `sect_trials.rs` · `sim/{mod,spec,views}.rs` · `skills.rs` · `social.rs` · `spatial.rs` · `species.rs` · `storage_stacking.rs` · `surfaces.rs` · `swimming.rs` · `systems.rs` · `tianji_scrolls.rs` · `tutorial.rs` · `weiya.rs` · `world_history.rs` · `world_sim.rs` · `worldgen.rs`

## Complete Data Inventory (`mods/core/` — 28 Files)

`autocollect.toml` · `biomes.toml` · `bodies.toml` · `creatures.toml` · `cultivation.toml` · `daos.toml` · `dialogue.toml` · `enchantments.toml` · `factions.toml` · `formations.toml` · `furniture.toml` · `grades.toml` · `items.toml` · `materials.toml` · `mod.toml` · `mutations.toml` · `names.toml` · `offices.toml` · `palettes.toml` · `physiques.toml` · `portraits.toml` · `realms.toml` · `recipes.toml` · `scenarios.toml` · `spirit_roots.toml` · `traits.toml` · `worldgen.toml` · `worlds.toml`
