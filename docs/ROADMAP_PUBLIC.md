# Xianlu (仙路) — Public Development Roadmap

Welcome! This roadmap shows what is **playable right now (`v0.5.12`)** alongside **freeform upcoming guidelines** that may be reordered, expanded, or reshaped as player feedback comes in. Follow progress or share ideas and bug reports in the **itch.io comments**!

---

## Playable Right Now (`v0.5.12`)

- **Split-Pane Studios, Keep-Open Inventory & Spatial Storage Rings (`v0.5.12`)**:
  - **Keep-Open Non-Blocking Inventory Drawer (`i`)**: Stays docked on the right while moving, fighting, or using the D-Pad (`Slim/Wide` toggle, category tabs, sort, exact-variant **Stacking (`×N`)**, **Item Lock (`🔒`)**, gear comparison deltas, zero page truncation).
  - **Spatial Storage Rings & Specialty Sub-Containers**: `Cosmos Storage Ring`, `Herb Satchel`, `Jade Pill Gourd`, `Spirit-Beast Bag`, and `Sword Box` with Realm/Divine-Sense capacity scaling, **Auto-Bag** sorting, and lootable Elder rings on Realm Guardians.
  - **Split-Pane Crafting (`r`) & Cultivation / 14-Meridian (`v`) Studios**: Live workstation strip, wrapped ingredient checklists, Five-Element material choices, batch crafting (`×1/×5/Max`), custom 14-meridian silhouette chart, Tribulation readiness bar, chunked meditation (`1t / 1d / 7d / Until Bottleneck`), and centered **Breakthrough & Sect Induction** scene popups.
  - **Separate Quickbars, `Pick Up All`, Resizable Chronicle & `999` Skill Cap**: 3-row split bottom-right bars (`Item Quickbar Q1..Q4`, `Technique Bar`, fixed `Action Strip`), persistent stacked loot window, independent **Context Pills Size (`70%–140%`)**, wider resizable Chronicle (`↔/↕`), Toast banner & floating map labels, **`999` exponential skill cap** + 6 soft-launched skills (*Herbalism, Mining, Logging, Fishing, Cooking, Appraisal*), denser harvestables, dungeon refresh (`3d` clear / `7d` stale), **Earned Sect Entrance Trials**, gated Breakaway Sects, harder *Ti Xiu* / *Pure Soul* pacing, PC Zoom/Fullscreen fix, and `⠿` drag-grip fix.

- **Multi-Slot Save Manager, Cross-Version Compatibility & Protected Copies**:
  - **Load Any Save on All Platforms**: Open **Load & Manage Saves** right from the Main Menu (or **`Saves`** in-game) to browse Quicksaves, separate Region-Travel **Autosaves**, and **`[LOCKED]` Protected Copies**—each labeled with Character, Realm, Location, Day/Turn, Timestamp, and **Game Version (`[v0.5.12]` / `[v0.5.11]` or `[Legacy <=v0.5.10]`)**.
  - **Protect Important Runs**: Lock any save copy so `F2` Quicksave, Autosave, or accidental Delete can never overwrite it unless you explicitly unlock it.
  - **Cross-Version Migration & Android Update Persistence**: Backward-compatible save deserialization gracefully preserves older runs across updates (even if mods change), unified `user://saves/` storage auto-imports older PC saves, and permanent APK signing keeps mobile saves intact across Android updates.
- **Universal Draggable Windows, Scalable Technique Bar, Tutorial Fix & 5-Tab Settings**:
  - **Scalable Technique & Action Bar (`70%–160%`)**: Resize the bottom-right Technique Hotbar & Menus drawer across both Desktop and Mobile via Settings or the compact `- / 100% / +` controls inside the expanded `☰ Menus` bar.
  - **Fixed Tutorial Academy**: Repaired chapter selection and right-hand lesson detail rendering across all platforms.
  - **Cross-Platform Movable Chrome (`⠿`)**: Drag Crafting, Action Menus, Inventory, Status Profile, Save Manager, Settings, World Atlas, Dao Compendium, Tutorial Banner (plus minimize `▾`), and HUD plaques smoothly with mouse or 1-finger touch, save window offsets automatically, and reset anytime in Settings.
  - **Separate Default Window Placement**: Crafting (`r`) opens on Left-Middle completely clear of the top Academy Tutorial Help banner, Inventory (`i`) opens on Right-Middle, and Action Menus/Profile/Modals stagger cleanly without stacking on top of each other.
  - **5-Tab Settings & Mobile D-Pad Sizing**: Separate **Virtual D-Pad Size (`60%–160%`)**, Opacity (`35%–100%`), Left/Right-Handed side swap, Long-Press delay (`200–600 ms`), Touch Haptics, `100%–200%` Overall UI Scale, HUD Opacity, Chronicle Log height, Map Tile Grid, Combat Flash toggle, and Auto-Explore pause rules (`Harvestables / Neutral NPCs`) + Turbo speed.
- **Tutorials, Dao Compendium & Android / Touch Experience**:
  - **6-Chapter Tutorial Academy**: Title-screen interactive lessons playable in any order with `[OK]` badges, Safe Practice protection, side-by-side live comparison chambers (*Spirit Vein vs. Barren stone*, *Steady vs. Overdrive Cauldron*, *Supreme Grotto-Heaven vs. Baleful Yin Feng Shui*), glowing tile/button pulses, mobile-adaptive wording, and seamless Chapter 1 continuation into the full world.
  - **Searchable Dao Compendium (`?` / `F1`)**: 7-tab encyclopedia with keyword search, worked examples, and full controls reference.
  - **Android Touch HUD & External `.toml` Modding**: Bottom-left/right 8-way Virtual D-Pad (`60%–160%`) with center Wait/Confirm, smart context pills (`Talk`, `NPC ☰`, `Get`, `Stairs`, `Here ☰`, `Look 🔍`), Safe 2-Tap Confirm & adjacent NPC/prop interaction taps, pinch-to-zoom, collapsible `☰ Menus` drawer (plus floating `☰` toggle fallback), Hide Keybinds toggle, and in-game external `.toml` mod importing into `user://mods` (plus `Android/data/com.nubyll.xianlu/files/mods` sync).
- **Touch HUD, Scrollable Context Menus, Discord & Balance Polish**:
  - **Scrollable Touch Context Menus & Windows**: Smooth 1-finger touch scrolling across Settings, Save Manager, Character Creation, Profile, and full-list Context/Sub-Menus (`▸`) with a `220 ms` debounce guard against accidental click-through or Cancel loops.
  - **Touch `Look 🔍` Cursor, HUD Portrait Tap & World Atlas 2-Tap**: Toggle `Look 🔍` to steer the yellow inspection cursor via the 8-way D-Pad (`✓` confirm / `Inspect ☰` menu), tap the top-left HUD portrait plaque directly for Status Profile (`f`), and enjoy Safe 2-Tap Confirm on both local tiles and the World Atlas map.
  - **Weaver `Reset History`, Portrait-Safe Reroll & Progression Gates**: Rewind World History cleanly to Year 0 without rerolling your world seed, `Reroll World` preserves customized portraits, Title Screen links directly to **Discord (`https://discord.gg/2wW9WBNRtT`)**, mid-run Sect Founding enforces Realm/Deed/Rep/Silver requirements, and Architect Mode structures require materials and valid terrain.
- **Large Regional Worlds, Towns, Two-Stage Crafting & Living Feng Shui**:
  - **Tiered Large Maps & Architectural Terrain**: `104×68` villages/wilds through `144×96` Imperial Capitals with multi-surface roads, wood/jade floors, lattice windows with indoor line-of-sight, bridges, swimming/river-sweep hazards & hot-spring bathhouses.
  - **6 Province-Unique Town Styles & Pre-Furnished Buildings**: *Jiangnan Canal Water-Towns*, *Salt-Desert Oasis Souks*, *Frozen-Peak Hot-Spring Strongholds*, *Rainforest Stilt Villages*, *Badlands Quarry Towns*, and *Dragon-Sea Harbor Ports*, complete with **Booby-Trapped Chests**, **Concealed Basement Trapdoors**, Town Furniture Tickets, and witnessed stealth theft.
  - **Two-Stage Crafting, Architect Mode (`F9`) & Feng Shui Overlay (`Shift+F`)**: Harvest trees/bamboo/stone/ores -> refine planks, blocks, ingots, silk & jade -> craft material-inherited furniture & gear; inspect room Five-Element harmony (*Supreme Grotto-Heaven* buffs vs. chronic *Baleful Yin Lair* hazards); and watch 4-phase living **NPC Daily Schedules**.
- **Living World History, Family Designer & Continental Overworld**:
  - **Configurable Continental Overworld & Interactive World Atlas (`Tab` / `Shift+M`)**: Choose `80×50`, `220×140`, or `300×180` across 6 climate macro-provinces; walk seamlessly off map borders; ride Mounts/Spirit-Skiffs or warp via Ancient Teleport Arrays; switch overlays & click to travel.
  - ***Dwarf Fortress*-Style World-History Weaver (`F7`) & `ItemHistory` Provenance**: Watch 150–1,000 years of dynamic eras, sect destructions, sword-scar canyons, and legendary artifact lineages unfold live before embarking, then visit those causal ruins on the map.
  - **Expanded Character & Family Designer**: Customize 18 portrait layers (including Left/Right Heterochromia), species, origins, Spirit Roots, Physiques, scenarios, and starting spouses/relatives/rivals/ancestral tablets in **Family & Clan**.
- **Cross-Platform Builds (Windows, Linux/Steam Deck, macOS Desktop, Android)**: Native desktop builds + signed ARM64 Android APK. *(Note: `xianlu-macos-universal-*.zip` / `Xianlu.app` is for **macOS Desktop computers** only — iPhone/iPad iOS cannot run `.app` downloads directly from Files; mobile support is currently Android `.apk`.)*
- **Deep Sect Politics, Imperial Court, Tianji Scrolls, Alternate Dao Paths & Social Simulation**:
  - 7-Tier Sect Career & 6 Peaks (`F6`), Mortal Emperor / Heavenly Court (`Shift+I` / `]`), Four Immortal Planes & Ten-Hall *Diyu*, *Tianji* Leaderboards (`Shift+L`) & Faction Sieges (`Shift+W`), 6 Non-Human/Unorthodox Playable Paths (`Shift+B` including *Ti Xiu*, Pure Soul & Parasitic *Xinmo*), `48×48` Pixel Art, Aimed Limbs & Prosthetics, Custom Dao Arts, Emergent Alchemy, *Benming Fabao*, Organ Grafting, Black-Market Auctions, 33 NPC Personalities with Obsession stalking, Nemesis hierarchies (`F8`), and open `.toml` modding (`MODDING.md`).

---

## Upcoming Ideas & Freeform Development Guidelines

> *Note: This roadmap is a freeform set of design guidelines rather than rigid version numbers or locked release milestones — features may be reordered, combined, or reshaped anytime based on player feedback!*

### Next Major Focus — Remaining Dedicated Studios & Expanded Life Skills
- **Split-Pane Alchemy Cauldron (`Shift+N`), Trade Ledger, Visual Bulletin Boards & Dongfu Architect Palette (`F9`)**: Multi-slot Five-Element reagent cauldron with flame stability gauge & recipe notebook; dual-pane Player Bag vs. Shop Stock commerce screen; visual parchment Town/Tavern Bulletin Boards; and a movable Architect & Feng Shui brush palette.
- **Remaining *Elin*-Style Everyday, Utility & Wacky Life Skills**: Building on the `v0.5.12` `999` skill cap and 6 soft-launched skills (*Herbalism, Mining, Logging, Fishing, Cooking, Appraisal*)—adding **Farming & Herb Gardening**, **Music / *Guqin* Performance**, **Pickpocketing**, **Weightlifting / Carry Capacity**, **Faith / Shrine Offerings**, and **Sleep / Dream-Cultivation**.

### Multi-Tile Overworld Sects, Proportional Capitals & Mega-World Preset
- **Dynamic Multi-Tile Sects & Facilities**: As a sect grows in strength and disciples, expand its footprint across multiple neighboring overworld tiles with dedicated Outer & Inner Disciple quarters, Elder Halls, Grand Medicine Halls, and specialty peaks matching the sect's values (or just a single modest building for small sects).
- **Proportional Imperial Capital & Mega-World Generation**: Keep the Imperial Capital genuinely humongous on large worlds while proportionally scaling sect and capital footprints down on smaller world sizes—paired with a new **Mega-World** continent generation preset for massive empires and sprawling realms.

### Monastic / Monk (*Fomen*) Tradition & Precepts
- **Joinable Monastic Orders & Temple Paths**: Add Buddhist/monastic temples with distinct Precept vows, karma/mercy tension, ring-scar ordination, Vajra body-tempering arts, monastic staff & palm scriptures, and temple politics separate from standard Daoist sects and demonic strongholds.

### Tiered `1★–9★` Dungeons & Endgame Forbidden Grounds
- **Wide Dungeon Difficulty Spectrum**: Expand beyond refreshed village/local dungeons with clear `1★–9★` threat tiers—from starter beast lairs up to brutal multi-floor **Endgame Forbidden Grounds** and ancient calamity vaults packed with high-grade relics and lootable Elder Storage Rings.

### Additional QoL & Polish
- **Batch Alchemy/Disassembly Presets, Auto-Loot Filters & Companion Tactics**: Quick presets for salvaging junk loot, smarter companion aggression/retreat rules, deeper environmental crucible interactions, and expanded audio/visual cues.

### Updated Pixel Art & Visual Polish
- **Upgraded Character, Spirit Beast, Monster & Item Sprites**: Higher-detail shaded sprites across cultivators, bosses, Yao beasts, furniture, and relics, plus richer Overworld continent landmarks and province-unique wall/roof/water/terrain tilesets.
- **Expanded Paperdoll, Mutation & Environmental VFX**: Additional robe, cloak, mask, severed/prosthetic limb, and bizarre Qi-mutation sprite layers alongside animated weather, Spirit-Qi swirls, and elemental tile surfaces.

### Multi-Stage Character Creation Wizard, Strict Destiny Points & Karmic Flaws
- **6-Screen Guided Character & World Creation Wizard**: Replace the single crowded creation menu with a clean, step-by-step flow across all screen sizes:
  1. *Screen 1: Origin, Starting Scenario & Playable Species*
  2. *Screen 2: Spirit Roots, Martial/Craft Aptitudes & Innate Physique*
  3. *Screen 3: Destiny Boons, Karmic Flaws & Dice-Roll Initial Destinies*
  4. *Screen 4: Paperdoll & `48×48` Portrait Studio*
  5. *Screen 5: Family, Clan & Lineage Designer*
  6. *Screen 6: Pre-Embark World Forge, Custom Sects & History Weaver*
- **Strict Destiny Point Cap by Default + Opt-In Cheat Mode**: Move `Unbound Sandbox` into an explicit opt-in Cheat toggle (**OFF by default**) so you can no longer stack every top-tier gift for free—balancing peerless roots and physiques demands hard choices.
- **Karmic Flaws & Dice-Reroll Initial Destinies**: Compensate for extra Destiny Points by taking real playable burdens (*Meridian Frost-Sickness*, *Shortened Lifespan*, *Missing Limb*, *Sworn Blood-Feud Nemesis*, *Heart-Demon Magnet*, *Yin-Poisoned Blood*, *Crippling Sect Debt*), paired with optional dice-rerolled Destiny cards inspired by classic cultivation sandboxes.
- **Categorized Live Derived-Stat Readout**: Inspect live starting aptitudes organized clearly into **General & PersonaStats**, **Combat & Defense**, **Martial & Weapon Styles**, **Five-Element & Mutant Spirit Roots**, and **Jianghu Craft Specializations** before embarking.

### In-Depth Pre-Embark World & History Creation (*World Forge*)
- **Custom Sects at Year 0 or Scheduled Historical Intervals**: Design your own custom sects (name, Righteous/Demonic/Neutral alignment, home Climate Province, Peak specialty, founder patriarch, and signature manual/heirloom) and plant them at **Year 0** OR schedule them to rise at specific historical years/intervals (e.g., Year 150 or Year 300), watching the History Weaver elevate, split, corrupt, or topple them.
- **Optional `'Survives Until Embark'` Fate & Year-0 Rivalries**: Toggle whether a custom sect is protected until Turn 1 or allowed to fall in simulated history—turning fallen creations into multi-floor **Causal Ruins** holding your founder's spirit tablet and lost heirloom art—plus link Year-0 blood-feuds, vassalage, and marriage alliances between custom and canon sects.
- **Bigger Continents & Granular World-Density Sliders**: Scale up continent presets and independently tune **NPC Population & Street Crowd Density**, **Town/City & Sect Frequency**, **Ancient Ruin & Secret-Realm Frequency**, and **Wilderness Flora/Mineral Harvest Density**, plus selectively reroll provinces and history eras while weaving in your starting clan lineage.

### Stateful Conversational Dialogue Revamp, Beggars' Sect (*Gaibang*) & Street Eavesdropping
- **Branching Conversational Dialogue Window**: Overhaul one-line interactions into multi-turn NPC conversations (ask about local troubles/contracts, Jianghu rumors, sect politics, Dao insights, personal history, trade/bribes, courtship) where answers and hidden secrets shift dynamically with **Mood, Sanity, 33 Personality Traits, Favor, *Tianji* Fame/Infamy, Beauty/Mask Disguise, Time of Day, and hidden Yandere Obsession**.
- **The Beggars' Sect (*Gaibang*) & 1–9 Knot Hemp Pouch Career**: Start as a street urchin or join the realm-spanning Beggars' Sect—climbing from 1-Knot to 9-Knot Pouch rank with **Street Begging** (alms, turf intelligence, karmic tests from disguised Old Monsters vs. arrogant young masters), **Filthy-Rags Overlook Stealth** (proud elders ignore you as beneath notice), **Dog-Beating Staff (*Dagou Bangfa*)**, and **Drunken Dragon Palm** arts.
- **Active Street Eavesdropping & Bustling Crowd Intelligence**: Dedicated **Eavesdrop** option in crowded teahouses, markets, brothels, docks, and sect gates—turning denser NPC populations into a living rumor engine for secret realms, sect coups, blackmail dirt, and caravan ambush routes.

### Expanded Handcrafted & Procedural Xianxia Lore & Terminology
- **Deeper Ancient World Cosmology & Authentic Daoist/Wuxia Lexicon**: Expand handcrafted myths (the Sundered Heaven War, Primordial Eras, Fallen Immortals, regional folk tales, founding sutras) alongside richer procedural naming and chronicle prose (poetic manual/relic/era titles, realm bottleneck idioms, and regional storytelling) woven directly into the **Dao Compendium** and **Legends Encyclopedia**.

### Wacky Cultivation Chaos & Emergent Shenanigans
- **Sentient Creations Gone Wild**: High-tier Sovereign Alchemy Pills that sprout tiny legs and bolt out of an unwatched cauldron across the map until netted; gossiping, jealous, or traitorous *Benming* Sword Spirits; and spatial Spirit Gourds & Painted Landscape Scrolls for sealing defeated rivals inside pocket dimensions.
- **Weird Qi-Deviations, Haunted Limbs & Tribulation Scams**: *Caves of Qud*-grade bizarre cultivation mutations (crystallized skin, third-eye astral leaks, extra spirit-arms); cursed or sentient prosthetic limbs that hijack idle turns or bear old grudges; and rigging copper/jade **Lightning-Rod Formations** to lure your own Heavenly Tribulation onto an enemy sect's elder hall.
- **Jianghu Underworld & Living Ecology**: Underground Spirit-Beast fighting & racing dens, teahouse rumor & sect-tournament bracket betting, disguised Old Monsters testing mortals in back alleys, denser clustered foraging (`45–80+` seasonal nodes/map) with axes/pickaxes/sickles & ambient hunting wildlife, and the ranked ***Biaoju* Mercenary Escort Guild** alongside purely in-world Quest Boards.

### Deeper World Mechanics, War Choreography & Planar Exploration
- **Regional Weather, Monsoon Sailing & Provincial Customs**: Wind/humidity-driven Spirit-Skiff sailing speeds & desert sandstorm visibility penalties, Cartographers selling partial World Atlas charts, and border checkpoints checking contraband & bounties.
- **Counterfeit Relics, Era-Stratified Ruins, Palace *Jinshi* Trivia & Host-Cycle *Xinmo***: Stele rubbings & fake `ItemHistory` scams vs. Scholar appraisals; distinct causal ruin architects; interactive *Jinshi* exams & playable Dragon-Throne decrees; and contextual *Xinmo* temptation whispers during an unwitting NPC host's daily patrol.
- **Real-Time Atlas Caravans, Array Bolt Choreography, Embodied Companions & Planetary Raids**: Marching World Atlas caravans, visible formation AoE bolts during sect sieges, orbiting physical `natal_fabao` companions, multi-room **Ten-Hall *Diyu*** maps, stealth **Yaochi Peach & Pill Vault Heists**, *Tianji* broker alias erasure, and **Yao-King Beast Tides**.
- **Optional iOS/iPadOS `.xcframework` Packaging**: Extend touch-friendly native packaging to iOS/iPadOS alongside Windows, Linux/Steam Deck, macOS, and Android.

Share your ideas and bug reports in the **itch.io comments**!
