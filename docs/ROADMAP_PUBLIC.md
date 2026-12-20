# Xianlu (仙路) — Public Development Roadmap

Welcome! This roadmap shows what is **playable right now (`v0.5.20`)** alongside **freeform upcoming guidelines** that may be reordered, expanded, or reshaped as player feedback comes in. Follow progress or share ideas and bug reports in the **itch.io comments**!

---

## Playable Right Now (`v0.5.20`)

- **10 Split-Pane Studios, Keep-Open Inventory & Storage Rings (`v0.5.20`)**:
  - **Keep-Open Non-Blocking Inventory Drawer (`i`)**: Stays docked on the right while moving, fighting, or using the D-Pad (`Slim/Wide` toggle, category tabs, sort, exact-variant **Stacking (`×N`)**, **Item Lock (`🔒`)**, gear comparison deltas, zero page truncation).
  - **Spatial Storage Rings & Specialty Sub-Containers**: `Cosmos Storage Ring`, `Herb Satchel`, `Jade Pill Gourd`, `Spirit-Beast Bag`, and `Sword Box` with Realm/Divine-Sense capacity scaling, **Auto-Bag** sorting, and lootable Elder rings on Realm Guardians.
  - **Crafting (`r`), Three-Paths Cultivation (`v` / `Shift+B`), Stall Trade & Dialogue Studios**: Live workstation strip, wrapped requirements, Five-Element material choices, batch crafting (`×1/×5/Max`), dynamic `88×104` pixel-art Qi/Body/Soul scrolls, chunked training (`1t / 1d / 7d / Until Bottleneck`), **Split-Seal Breakthrough / Limit-Break / Sect Induction** ceremonies (`48×48` pixel medallions), adaptive **Stall Trade & Haggle Cart** (with 3-Round Broker Auctions), **Mood-Reactive Dialogue** with quick-action chips, and consolidated **Quests / Sect / Jianghu / World / System** hub studios.
- **5-Stage Character Creation & World Forge Wizard (`v0.5.20`)**:
  - **Strict `5`-Point Destiny Economy & 27 Scenarios**: Progressive 5-stage wizard across Desktop and Mobile (`800×360` 3-tab compact view) with `Unbound Sandbox` OFF by default, **22 Auspicious Boons & 22 Karmic Flaws** with real gameplay hooks, `Roll Random Fate`, `Randomize All`, *Golden Bell Novice Monk* & *Nine-Knot Beggar Urchin* origins, and **Clan Family fate tiers** (`Mortal` → `Golden Core Elder [-4]`, `Poisoned [+2]`, `Blood-Rival [+2]`).
  - **Mythic `420×260` Continent, 3 Density Sliders & Custom Sect Architect**: Tune **Settlements & Markets**, **NPCs & Caravans**, and **Secret Realms & `7★–9★` Forbidden Grounds** (`60%–220%`), view vibrant per-province atlas colors, and place up to **8 Year-0 / scheduled Custom Sects** (*Protected Anchor* `4T` Grand Sects vs. *Organic History* explorable ruins).
- **Exponential Realms, *Weiya*, Rootless Body-God & `Lv.100` Life Skills (`v0.5.20`)**:
  - **Brutal `1.8×–2.4×` Realm Leaps & *Weiya* Suppression**: Exponential scaling up to *Immortal Monarch* with natural Qi-armor, *Weiya* aura stances (`Unleashed / Restrained / Concealed`, `-45% / -85% / 0-dmg` deflection tiers & pierce trump cards), and deed-based **Persona Stat Growth**.
  - **Exclusive Rootless 9-Realm Body-God & Shattered-Dantian Fork**: `no_root` mortals (or abandoned shattered-dantian cultivators at Body Tempering 9th Layer) climb *Bronze Bones → Shatter-Void Body God* with Zero-Qi Fist arts (`Star-Plucking Suplex`, `Indestructible Vajra Bell`) or seek miraculous Dantian Reconstruction.
  - **`Lv.100` Skill Cap, 8 XP Boosters & 12 Life Skills (`38` Total)**: Reachable `Lv.25 / 50 / 75 / 100` milestones, 8 stackable XP boosters, and *Herbalism, Mining, Logging, Fishing, Cooking, Appraisal, Farming & Gardening, Guqin Music, Pickpocketing, Weightlifting, Shrine Faith, & Dream-Cultivation*.
- **Playable Sect Trials, Monks, Beggars, Multi-Tile Worlds & `1★–9★` Dungeons (`v0.5.20`)**:
  - **Orthodox 3-Gate Trial & Unorthodox Blood-Pit Brawl**, **Golden Bell Monastery (*Fomen*)** precepts & Mad Asura tension, **Nine-Knot Beggars' Sect (*Gaibang*)** (*1–9 Knot ranks, Street Begging, Crowd Eavesdropping, Filthy-Rags Stealth*), gated Breakaway Sects, multi-tile expanding sects, gated proportional **Imperial Capitals**, villager retaliation, and `1★–9★` auto-refreshing dungeons (`3d` boss clear / `7d` stale).
- **320-Sprite Pixel-Art Revamp, 12-Chapter Academy & QoL (`v0.5.20`)**:
  - **Full 320-Sprite Revamp & Profession Visibility**: Revamped humanoids, beasts, bosses (incl. *Bronze Puppet* v2), gear, rings, furniture, architectural tiles, 26 transparent overworld landmarks + 10 opaque terrain tiles, overhead **NPC profession badges**, physical Market Stall Counters, minimap vendor markers, and tactical skill-range ground highlights.
  - **Tabbed 12-Chapter Tutorial Academy (`Ch. 7–12` Masterclasses)**, 3-row quickbars (`Q1..Q4` auto-prune/unpin, Techniques, Action Strip), **`Pick Up All`**, decoupled **Context Pills Size (`70%–140%`)**, resizable Chronicle (`↔/↕`), top-center Toast banner, floating map text, **`F12` Playtest Sandbox**, PC zoom/fullscreen fix (`F11`/`Alt+Enter`), idempotent `⠿` headers, `1×` World Atlas fit, and performance/modularization overhaul.

- **Multi-Slot Save Manager, Cross-Version Compatibility & Protected Copies**:
  - **Load Any Save on All Platforms**: Open **Load & Manage Saves** right from the Main Menu (or **`Saves`** in-game) to browse Quicksaves, separate Region-Travel **Autosaves**, and **`[LOCKED]` Protected Copies**—each labeled with Character, Realm, Location, Day/Turn, Timestamp, and **Game Version (`[v0.5.20]` / `[v0.5.11]` or `[Legacy <=v0.5.10]`)**.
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

### Expanded Handcrafted & Procedural Xianxia Lore & Terminology
- **Deeper Ancient World Cosmology & Authentic Daoist/Wuxia Lexicon**: Expand handcrafted myths (the Sundered Heaven War, Primordial Eras, Fallen Immortals, regional folk tales, founding sutras) alongside richer procedural naming and chronicle prose (poetic manual/relic/era titles, realm bottleneck idioms, and regional storytelling) woven directly into the **Dao Compendium** and **Legends Encyclopedia**.

### Additional QoL, VFX & Visual Polish
- **Batch Alchemy/Disassembly Presets, Auto-Loot Filters & Companion Tactics**: Quick presets for salvaging junk loot, smarter companion aggression/retreat rules, animated weather & Spirit-Qi tile swirls, and expanded robe, cloak, mask, prosthetic, and mutation paperdoll layers.
- **Selective Province / Era Reroll & Year-0 Custom Rivalries**: Add finer-grained *World Forge* controls to tune Spiritual-Qi abundance vs. drought eras and link Year-0 blood-feuds, vassalage, and marriage alliances between custom and canon sects.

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
