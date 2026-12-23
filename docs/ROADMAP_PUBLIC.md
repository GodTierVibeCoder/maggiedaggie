# Xianlu (仙路) Public Development Roadmap

Welcome! This roadmap shows **everything playable right now (`v0.5.30`)**, **what comes next**, and **freeform upcoming guidelines**. Share feedback, bug reports, or wild cultivation ideas in the itch.io comments or on [the Xianlu Discord](https://discord.gg/2wW9WBNRtT)!

**Contents:** [1. Playable Right Now (`v0.5.30`)](#1-playable-right-now-v0530) · [2. Up Next (Post-`v0.5.30`)](#2-up-next-post-v0530) · [3. Freeform Upcoming Ideas](#3-freeform-upcoming-ideas--guidelines)

---

## 1. Playable Right Now (`v0.5.30`)

> *`v0.5.30` delivers the full Living Jianghu overhaul: `96x96` true-pixel portraits, zero legacy `1-9` modals, crime & 4-stage alarms, playable Ten-Hall *Diyu* revival, detailed 3-tier fog-of-intel World Atlas, deepened *Ti Xiu* / Pure Soul / Alchemy / Physician studios, Continent-sized Immortal Planes with 16 mystical clans, pixel-art Heavenly Court & *Diyu* scrolls, and `96x96` `2x2` apex boss sprites.*

### Living Jianghu, Fog-Gated Directory, `Biaoju` & Detailed Atlas
- **Fog-Gated NPC & POI Directory (`Backspace` / `Find`) + Town Gate Signposts**: Searchable *Caves of Qud*-style directory (`People & Shops`, `Quests & Trials`, `Stations & Shrines`, `Stairs & Nodes`, no loose floor clutter) revealed across peaceful towns/sects by reading a physical **Town / Sect Gate Directory Signpost** (or swept through walls at high **Divine Sense**), with live moving-NPC pursuit and World Atlas route charting.
- **Physical Town Bulletin Boards, *Biaoju* Caravan Skirmishes & 3-Tier Fog-of-Intel World Atlas**: Contracts come strictly in-world from **Town Bulletin Boards**, **Sect Task Steles**, **Teahouse Rumor Tables**, and ranked ***Biaoju* Escort Bureaus** with tactical skirmishes defending a physical **Spirit-Ox Caravan Cart**. The World Atlas uses `1x-4x` zoom LOD, terrain-hugging geodesic borders, 24 auto-generated regional minor factions, road-linked branches, 7 layer chips, clickable Live Event/Rumor Ticker, and 3-tier intel (`Unknown` -> `? Rumor` -> `Verified`).
- **Living-World Continuity, Playable *Diyu* Corpse-Run Revival & Smarter Companions (`Shift+C` / `F4`)**: Same-world continuation on death via **Living Heir Succession**, **Age-16 *Meng Po* Reincarnation**, or a **New Wanderer** (leaving graves, relics & Nemesis intact), plus permanent one-way **Retirement**. Even on Permadeath, refuse to give up and fight a 3-stage **Ten-Hall *Diyu* Underworld Trial** to wake at `25% HP` (`Yin-Chilled`) for a corpse-run recovery. Companions scale `1..=4` with Presence/Leadership, 4 doctrines, auto-pill healing, Tribulation evasion, and a split-pane **Party Studio**.
- **Jianghu Crime, 4-Stage Alarms, *Dianxue* Acupoints & Deepened Craft Studios**: Real NPC pickpocketing, 4 alert stages (`Calm -> Suspicious -> Gong Alarm -> Martial Lockdown & Bounty`), sabotagable **Alarm Gongs**, 4 constable tiers, arrest/bribe/brig/resist flow, `[Stolen]` fencing, finite-moss 3-slot emergent cauldron with recipe notebook, *Gu* feeding/cracking, timed **Physician *Dianxue* pixel-art acupoints**, and find/craft-gated **Thousand Faces Mask**.

### `96x96` True-Pixel Portraits, Zero `1-9` Modals & Dynamic Titles
- **Expansive `96x96` Portraits & 3-State Identity Engine**: `64`-color earthy pixel-art portraits (`24` layer slots, `8` recolor ramps, nudge/flip, presets, share codes, `bronze_vanity_mirror`). Across **Nemeses (`F8`)**, ***Tianji* Scrolls (`L`)**, and **Factions**, known characters show their face, masked aliases wear real masks, and unmet rumors stay ink-wash silhouettes.
- **Zero Legacy `1-9` Modals**: Every numbered popup replaced by interactive split-pane studios (`Benming Fabao`, `Physician / Dianxue`, `Nemesis Pyramid (F8)`, `Tianji Scrolls (L)`, `Clan Tree (t)`, `Sect Hall & 1v1 Bracket (F6)`, `Dongfu Architect (F9)`, `Faction Wars (W)`, `Imperial Court & Jinshi Exam (I)`, `Beast Ecology (E)`, and `Heavenly Court & Diyu (U / ])`).
- **Dynamic Titles & Sticky Street Epithets**: Formal *Minghao* and witness-coined *Waihao* street epithets with subtle live social, trade, suspicion, and *Weiya* modifiers across player, companions, rivals, and retired NPCs.

### Continent-Sized Immortal Planes, Heavenly Court & `96x96` `2x2` Bosses
- **Full `ContinentSize` Immortal Realms & 16 Mystical Clans**: Ascending to the Immortal Realm generates full continental maps matching your starting continent size, populated by 16 mystical bloodline clans, **Feisheng** quotas, **Ascension Pool** arrivals, and `2x2` apex bosses (`Primordial Jade-Horn Dragon`, `Nine-Plume Astral Roc`, `Star-Iron Void Behemoth`, `Abyssal Nether Qilin`).
- **Heavenly Court, *Fengshen* Investiture & High-Detail Pixel-Art Scrolls (`U` / `]`)**: Interactive 2-Stage **Celestial Exam**, Censorate dossiers, *Fengshen* kin appointments, Mortal **Faith Shrines (*Xianghuo*)**, Avatar vs True-Body Descent, playable **Yaochi / Bagua Heist** and **Lingxiao Gauntlet** maps, all navigated via three `136x152` pixel-art scrolls (Five-Plane Cosmology, 33rd Empyrean Court, Ten-Hall *Diyu*).
- **New `48x48` & `96x96` `2x2` Sprites & Clean Production Release**: 11 newly compiled 32-color `REFERENCE_PALETTE` sprites (`furn_celestial_gate`, `furn_ascension_pool`, `furn_yaochi_peach_tree`, `furn_bagua_pill_furnace`, `tianbing_soldier`, `jade_sovereign_haotian`, 4 apex bosses, and `yao_king_herald`) with native `2x2` boss footprint rendering, plus `F12` Dev Playtest Sandbox gated behind `--dev-sandbox`.

---

## 2. Up Next (Post-`v0.5.30`)

> *Priorities after `v0.5.30` focus on deeper world choreography, combat feel, and endgame polish.*

- **Visible Equipment Paperdoll Overlays**: Layer equipped hats, cloaks, blades, masks, prosthetics, and mutations directly onto `48x48` map sprites.
- **Elemental Terrain Combos & Knockback Physics**: Palm/body knockback into walls, furniture, or rivers; lightning arcing across rain/wet tiles; fire igniting bamboo groves and spilled wine.
- **Real-Time World Atlas Caravans & Siege Array Bolts**: Marching caravans visible across the continental Atlas and formation AoE volley choreography during sect sieges.
- **Cozy *Dongfu* Homesteading & Autonomous Disciples**: Multi-day herb garden beds, fish ponds, relic racks, and outer disciples running routine chores and pill brewing.
- **Regional Weather, Monsoon Sailing & Checkpoint Contraband**: Wind/humidity sailing speeds, desert sandstorms, Cartographer partial map sales, and border bounty inspections.
- **Sentient Creations & *Caves of Qud*-Grade Oddities**: Escaping sovereign alchemy pills, jealous *Benming* sword spirits, pocket-dimension gourds, and cursed/haunted prosthetic limbs.

---

## 3. Freeform Upcoming Ideas & Guidelines

> *Freeform design backlog rather than locked promises, features may be reordered, combined, or reshaped based on player feedback.*

### Expanded Handcrafted & Procedural Xianxia Lore & Terminology
- **Deeper Ancient World Cosmology & Authentic Daoist/Wuxia Lexicon**: Expand handcrafted myths (the Sundered Heaven War, Primordial Eras, Fallen Immortals, regional folk tales, founding sutras) alongside richer procedural naming and chronicle prose (poetic manual/relic/era titles, realm bottleneck idioms, and regional storytelling) woven into the **Dao Compendium** and **Legends Encyclopedia**.

### Combat Feel, Homesteading, QoL & Visual Polish
- **Elemental Terrain Combos & Knockback Physics**: Palm/body strikes that knock enemies into walls, furniture, or rivers; lightning arts arcing across wet/rain tiles; and fire arts igniting bamboo groves and spilled oil/wine.
- **Cozy *Dongfu* Multi-Day Herb Homesteading & Disciple Chores**: Multi-day spirit-herb garden beds, fish ponds, legendary relic display racks, and outer disciples tending crops or brewing basic pills while you delve.
- **Visible Paperdoll Overlays, Batch Presets & Faster Builds**: Show equipped hats, cloaks, swords, broadsabers, staffs, masks, prosthetics, and mutation layers directly on `48×48` sprites; add batch alchemy/disassembly presets, auto-loot filters, animated weather & Spirit-Qi tile swirls, selective Province/Era rerolls, and Year-0 custom sect rivalries.

### Wacky Cultivation Chaos & Emergent Shenanigans
- **Sentient Creations Gone Wild**: High-tier Sovereign Alchemy Pills that sprout tiny legs and bolt out of an unwatched cauldron until netted; gossiping, jealous, or traitorous *Benming* Sword Spirits; and spatial Spirit Gourds & Painted Landscape Scrolls for sealing defeated rivals inside pocket dimensions.
- **Weird Qi-Deviations, Haunted Limbs & Tribulation Scams**: *Caves of Qud*-grade bizarre cultivation mutations (crystallized skin, third-eye astral leaks, extra spirit-arms); cursed or sentient prosthetic limbs that hijack idle turns or bear old grudges; and rigging copper/jade **Lightning-Rod Formations** to lure your own Heavenly Tribulation onto an enemy sect's elder hall.
- **Jianghu Underworld & Living Ecology**: Underground Spirit-Beast fighting & racing dens, teahouse rumor & sect-tournament bracket betting, disguised Old Monsters testing mortals in back alleys, and denser clustered foraging (`45–80+` seasonal nodes/map) with ambient hunting wildlife.

### Deeper World Mechanics, War Choreography & Planar Exploration
- **Regional Weather, Monsoon Sailing & Provincial Customs**: Wind/humidity-driven Spirit-Skiff sailing speeds & desert sandstorm visibility penalties, Cartographers selling partial World Atlas charts, and border checkpoints checking contraband & bounties.
- **Counterfeit Relics, Era-Stratified Ruins, Palace *Jinshi* Trivia & Host-Cycle *Xinmo***: Stele rubbings & fake `ItemHistory` scams vs. Scholar appraisals; distinct causal ruin architects; interactive *Jinshi* exams & playable Dragon-Throne decrees; and contextual *Xinmo* temptation whispers during an unwitting NPC host's daily patrol.
- **Real-Time Atlas Caravans, Array Bolt Choreography, Embodied Companions & Planetary Raids**: Marching World Atlas caravans, visible formation AoE bolts during sect sieges, orbiting physical `natal_fabao` companions, navigable multi-room **Ten-Hall *Diyu*** maps, stealth **Yaochi Peach & Pill Vault Heists**, *Tianji* broker alias erasure, and **Yao-King Beast Tides**.
- **Optional iOS/iPadOS `.xcframework` Packaging**: Extend touch-friendly native packaging to iOS/iPadOS alongside Windows, Linux/Steam Deck, macOS, and Android.

---

## 4. Legacy Foundation (`v0.5.20` Features Still Included)

### 10 Split-Pane Studios, Keep-Open Inventory & Controls
- **Keep-Open Non-Blocking Inventory Drawer (`i`)**: Docked draggable right-side drawer (`Slim/Wide`, category tabs, sort, exact-variant **Stacking (`×N`)**, **Item Lock (`🔒`)**, gear comparison deltas, zero page truncation) + **Spatial Storage Rings** (`Cosmos Storage Ring`, `Herb Satchel`, `Jade Pill Gourd`, `Spirit-Beast Bag`, `Sword Box`) with Realm/Divine-Sense scaling, **Auto-Bag**, and lootable Elder rings on Realm Guardians.
- **Crafting (`r`), Three-Paths Cultivation (`v` / `Shift+B`), Trade & Dialogue Studios**: Live workstation strip, wrapped requirements, Five-Element material choices, batch crafting (`×1/×5/Max`), dynamic `88×104` pixel-art Qi/Body/Soul scrolls, chunked training (`1t / 1d / 7d / Until Bottleneck`), **Split-Seal Breakthrough / Limit-Break / Sect Induction** ceremonies (`48×48` pixel medallions), adaptive **Stall Trade & Haggle Cart** (with 3-Round Broker Auctions), **Mood-Reactive Dialogue** with quick-action chips, and consolidated **Quests / Sect / Jianghu / World / System** hubs.
- **Quickbars, Draggable Chrome & Full Settings**: 3-row quickbars (`Q1..Q4` auto-prune/unpin, scalable `70%–160%` Technique Bar, Action Strip), **`Pick Up All`** persistent loot, decoupled **Context Pills Size (`70%–140%`)**, resizable Chronicle (`↔/↕`), top-center Toast banner, floating map text, universal draggable windows (`⠿` idempotent grip bars + saved offsets), PC zoom/fullscreen fix (`F11`/`Alt+Enter`), `1×` World Atlas fit, and **5-Tab Settings**.

### 5-Stage Character Creation & World Forge Wizard
- **Strict `5`-Point Destiny Economy & 27 Scenarios**: Progressive 5-stage wizard across Desktop and Mobile (`800×360` 3-tab view) with `Unbound Sandbox` OFF by default, **22 Auspicious Boons & 22 Karmic Flaws** with real gameplay hooks, `Roll Random Fate`, `Randomize All`, 18-layer pixel portraits (incl. heterochromia, portrait-safe `Reroll World`), *Golden Bell Novice Monk* & *Nine-Knot Beggar Urchin* origins, and **Clan Family fate tiers** (`Mortal` → `Golden Core Elder [-4]`, `Poisoned [+2]`, `Blood-Rival [+2]`).
- **Mythic `420×260` Continent, 3 Density Sliders & Custom Sect Architect**: Choose `80×50`, `220×140`, `300×180`, or **`420×260`**; tune **Settlements & Markets**, **NPCs & Caravans**, and **Secret Realms & `7★–9★` Forbidden Grounds** (`60%–220%`); watch 150–1,000 years of dynamic history unfold (`Reset History` supported); and plant up to **8 Year-0 / scheduled Custom Sects** (*Protected Anchor* `4T` Grand Sects vs. *Organic History* explorable ruins).

### Exponential Realms, Three Paths & 38 Skills (`Lv.100`)
- **Brutal `1.8×–2.4×` Realm Leaps & *Weiya* Suppression**: Exponential scaling from *Mortal* through *Immortal Monarch* with natural Qi-armor, *Weiya* aura stances (`Unleashed / Restrained / Concealed`, `-45% / -85% / 0-dmg` deflection tiers & pierce trump cards), and deed-based **Persona Stat Growth**.
- **Exclusive Rootless 9-Realm Body-God, Pure Soul & 6 Non-Human Paths**: `no_root` mortals (or abandoned shattered-dantian cultivators at Body Tempering 9th Layer) climb *Bronze Bones → Shatter-Void Body God* with Zero-Qi Fist arts (`Star-Plucking Suplex`, `Indestructible Vajra Bell`) or pursue Dantian Reconstruction; plus **Pure Soul Sovereign**, **Parasitic *Xinmo***, and 5 non-human species (`Shift+B`).
- **`Lv.100` Skill Cap, 8 XP Boosters & 12 Life Skills (`38` Total)**: Reachable `Lv.25 / 50 / 75 / 100` milestones, 8 stackable XP boosters, Custom Dao Art synthesis, and *Herbalism, Mining, Logging, Fishing, Cooking, Appraisal, Farming & Gardening, Guqin Music, Pickpocketing, Weightlifting, Shrine Faith, & Dream-Cultivation*.

### Playable Sect Trials, Empires, Immortal Planes & Lineage
- **Playable Quest-Based Sect Entrance Trials (`Quests (J)` + Live Gold Tile Pulse)**: Talk to badged Gate Examiners (or claim **Town Envoy Recruiter Invitation Writs** pinned on the World Atlas) to play **Orthodox 3-Gate**, **Unorthodox Blood-Pit**, **Golden Bell Monastery (*Fomen*)**, **Nine-Knot Beggars' Sect (*Gaibang*)**, and **`35c` Sweeper Chores** (prodigies earn direct **Inner Disciple**!). Includes gated Sect Founding / Breakaway Sects, Colony Commander mode (`F6`), multi-tile expanding sects, gated proportional **Imperial Capitals**, villager retaliation, and `1★–9★` auto-refreshing dungeons (`3d` boss clear / `7d` stale).
- **Imperial Court, *Tianji* Scrolls, Immortal Realms & Lineage**: Mortal Emperor / Heavenly Court (`Shift+I` / `]`), 4 Immortal Planes & Ten-Hall *Diyu*, *Tianji* Leaderboards (`Shift+L`), Faction Wars & Sieges (`Shift+W`), Aimed Limbs & Prosthetics, Emergent Alchemy, *Benming Fabao*, Organ Grafting, Black-Market Auctions, Nemesis hierarchies (`F8`), Romance/Marriage/Heirs (`t`), and 33 NPC Personalities with Obsession stalking.

### Regional Worlds, 320+ Pixel Sprites, Crafting, Architect & Feng Shui
- **Tiered Large Maps & 6 Province-Unique Town Styles**: `104×68` villages through `144×96` capitals with *Jiangnan Canal*, *Salt-Desert Oasis*, *Frozen-Peak Hot-Spring*, *Rainforest Stilt*, *Badlands Quarry*, and *Dragon-Sea Harbor* architectures, windows with indoor LOS, bridges, swimming/river-sweep hazards, hot-spring bathhouses, booby-trapped chests, concealed basements, and 4-phase living **NPC Daily Schedules**.
- **Full 320+ Sprite Pixel-Art Revamp & Profession Visibility**: Revamped humanoids, beasts, bosses (incl. *Bronze Puppet* v2), gear, rings, furniture, architectural tiles, trial props/items, 26 transparent overworld landmarks + 10 terrain tiles (incl. revamped *Black Wind Scouting Pack* & *Azure Cloud Sword Patrol*), overhead **NPC profession & Examiner/Recruiter badges**, physical Market Stall Counters, minimap vendor markers, and tactical skill-range ground highlights.
- **Two-Stage Crafting, Architect Mode (`F9`) & Feng Shui (`Shift+F`)**: Material-inherited crafting & furniture, live Five-Element room aura harmony (*Supreme Grotto-Heaven* vs. *Baleful Yin Lair*), and dry/material-checked Architect placement.

### Cross-Version Saves, 12-Chapter Academy, Android Touch HUD & Modding
- **Multi-Slot Save Manager & Cross-Version Compatibility**: Browse Quicksaves, separate Region-Travel **Autosaves**, and **`[LOCKED]` Protected Copies** from the Title Screen or in-game (`Saves`), each tagged with game version; resilient migration across updates via unified `user://saves/` storage and permanent Android APK signing.
- **Tabbed 12-Chapter Tutorial Academy & Dao Compendium (`?` / `F1`)**: Beginner (`Ch. 1–6`) & Advanced Masterclasses (`Ch. 7–12`) with revamped **Ch. 5 & Ch. 9** sect trials, **all tutorial NPCs kept stationary**, Safe Practice mode, live comparison chambers, glowing tile/button pulses, mobile-adaptive wording, and a 7-tab searchable encyclopedia.
- **Android Touch HUD, External `.toml` Modding & Native Builds**: 8-way Virtual D-Pad (`60%–160%`), decoupled context pills (`Talk`, `NPC ☰`, `Get`, `Stairs`, `Here ☰`, `Look 🔍`, `✓ Proceed`), Safe 2-Tap Confirm (map & World Atlas), scrollable touch menus with `220 ms` debounce, HUD portrait tap, `100%–200%` UI scale, Hide Keybinds, floating `☰` fallback, and in-game `.toml` modding (`MODDING.md`).
- **4 Native Platforms**: **Windows `x86_64`**, **Linux / Steam Deck `x86_64`**, **macOS Desktop Universal (`.app`)**, and signed **Android `arm64`/`x86_64` APK**. *(iPhone/iPad iOS cannot install `.app` downloads from Files; mobile play is on Android `.apk`.)*
