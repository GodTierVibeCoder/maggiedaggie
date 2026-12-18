# Xianlu (仙路) — Public Development Roadmap

Welcome! This roadmap shows what is **playable right now (`v0.5.10`)** alongside **freeform upcoming guidelines** that may be reordered, expanded, or reshaped as player feedback comes in. Follow progress or share ideas and bug reports in the **itch.io comments**!

---

## Playable Right Now (`v0.5.10`)

- **Tutorials, Dao Compendium & Android / Touch Experience**:
  - **6-Chapter Tutorial Academy**: Title-screen interactive lessons playable in any order with `[OK]` badges, Safe Practice protection, side-by-side live comparison chambers (*Spirit Vein vs. Barren stone*, *Steady vs. Overdrive Cauldron*, *Supreme Grotto-Heaven vs. Baleful Yin Feng Shui*), glowing tile/button pulses, and seamless Chapter 1 continuation into the full world.
  - **Searchable Dao Compendium (`?` / `F1`)**: 7-tab encyclopedia with keyword search, worked examples, and full controls reference.
  - **Android Touch HUD, 100%–200% UI Scale & External `.toml` Modding**: Bottom-left 8-way Virtual D-Pad with center Wait, smart context pills (`Talk`, `NPC ☰`, `Get`, `Stairs`, `Here ☰`), Safe 2-Tap Confirm & adjacent NPC interaction tap, `350 ms` tap-and-hold Right-Click, camera pan & pinch-to-zoom, `100%–200%` UI Scale slider, Hide Keybinds toggle, collapsible `☰ Menus` drawer, and in-game external `.toml` mod importing into `user://mods` (plus `Android/data/com.nubyll.xianlu/files/mods` sync).
- **Large Regional Worlds, Towns, Two-Stage Crafting & Living Feng Shui**:
  - **Tiered Large Maps & Architectural Terrain**: `104×68` villages/wilds through `144×96` Imperial Capitals with multi-surface roads, wood/jade floors, lattice windows with indoor line-of-sight, bridges, swimming/river-sweep hazards & hot-spring bathhouses.
  - **6 Province-Unique Town Styles & Pre-Furnished Buildings**: *Jiangnan Canal Water-Towns*, *Salt-Desert Oasis Souks*, *Frozen-Peak Hot-Spring Strongholds*, *Rainforest Stilt Villages*, *Badlands Quarry Towns*, and *Dragon-Sea Harbor Ports*, complete with **Booby-Trapped Chests**, **Concealed Basement Trapdoors**, Town Furniture Tickets, and witnessed stealth theft.
  - **Two-Stage Crafting, Architect Mode (`F9`) & Feng Shui Overlay (`Shift+F`)**: Harvest trees/bamboo/stone/ores -> refine planks, blocks, ingots, silk & jade -> craft material-inherited furniture & gear; inspect room Five-Element harmony (*Supreme Grotto-Heaven* buffs vs. chronic *Baleful Yin Lair* hazards); and watch 4-phase living **NPC Daily Schedules**.
- **Living World History, Family Designer & Continental Overworld**:
  - **Configurable Continental Overworld & Interactive World Atlas (`Tab` / `Shift+M`)**: Choose `80×50`, `220×140`, or `300×180` across 6 climate macro-provinces; walk seamlessly off map borders; ride Mounts/Spirit-Skiffs or warp via Ancient Teleport Arrays; switch overlays & click to travel.
  - ***Dwarf Fortress*-Style World-History Weaver (`F7`) & `ItemHistory` Provenance**: Watch 150–1,000 years of dynamic eras, sect destructions, sword-scar canyons, and legendary artifact lineages unfold live before embarking, then visit those causal ruins on the map.
  - **Expanded Character & Family Designer**: Customize 18 portrait layers (including Left/Right Heterochromia), species, origins, Spirit Roots, Physiques, scenarios, and starting spouses/relatives/rivals/ancestral tablets in **Family & Clan**.
- **Deep Sect Politics, Imperial Court, Tianji Scrolls & Faction Wars**:
  - **7-Tier Sect Career & 6 Peaks (`F6`)**: Rise from Sweeper to Patriarch, contest Peak spirit-vein budgets, sway Elder Council votes, frame rivals, earn Sect Merit & 4-stream reputation quests (`j`).
  - **Mortal Emperor, *Longqi* & Corrupt Heavenly Court (`Shift+I` / `]`)**: Serve in Civil/Military ladders, command Dragon-Qi formations, meddle in Prince/Eunuch intrigue, ascend to the **Four Immortal Planes** (`Empyrean`, `Azure`, `Taiqing`, `Yaochi`) or **Ten-Hall *Diyu***, and navigate Imperial Censorate audits.
  - ***Tianji* Leaderboards (`Shift+L`) & Faction Sieges (`Shift+W`)**: Decrypt rumored rolls, wear **Thousand-Faces Skin Masks**, hire Shadow Pavilion assassins, sign treaties, raid caravans, and defend Mountain Gates with placed Formations & Sealing Arrays.
- **Alternate Dao Paths, Non-Human Species, Alchemy & Social Simulation**:
  - **6 Non-Human / Unorthodox Playable Paths (`Shift+B`)**: Spirit Beast (*Yao*), Sword/Treasure Spirit (*Qi Ling*), Yin Ghost / *Jiangshi*, Plant Spirit, Bronze Automaton, rootless Body Temperer (*Ti Xiu*), Pure Soul Sovereign, and parasitic *Xinmo* starting inside an NPC's Mind-Sea Arena.
  - **48×48 Pixel Art, Aimed Limbs, Unified Skills & Custom Dao Arts**: Sever limbs, fit prosthetics, awaken 26 skills by doing, learn NPC signature moves, or compose custom Martial Arts & Scriptures onto Jade Slips.
  - **Emergent Alchemy, *Benming Fabao*, Organ Grafting & Nemeses (`Shift+N` / `Shift+P` / `F8`)**: Temperature-driven cauldrons, Embodied Artifact Spirits, Five-Phase tile chemistry, *Dianxue* acupoints, Organ Extraction & Corpse Puppets, Black-Market Auctions, 33 NPC personalities with social masks & Obsession stalking, Binding Heart-Demon Oaths, and persistent *Shadow of War*-style Nemesis hierarchies.
- **Full Open Modding**: All base data lives in `mods/core/*.toml` with hot-installable `.toml` user mods (see `MODDING.md`).

---

## Upcoming Ideas & Freeform Development Guidelines

> *Note: This roadmap is a freeform set of design guidelines rather than rigid version numbers or locked release milestones — features may be reordered, combined, or reshaped anytime based on player feedback!*

- **Movable Multi-Window UI & Dedicated Workstation Screens**: Draggable/pinnable desktop windows with saved positions plus dedicated graphical split-pane screens for Crafting & Refinement (`r`), Cultivation & Meridians (`v`), Alchemy Cauldron (`Shift+N`), Merchant Trade & Bulletin Boards, and Dongfu Architect (`F9`).
- **In-World Quest Acquisition & *Biaoju* Mercenary Guild**: Pure Quest Journal (`j` tracker with zero thin-air quests) sourcing contracts exclusively from physical Bulletin Boards, Tavern Brokers & NPC work dialogue, alongside a ranked **Mercenary Guild / Escort Bureau** (*Iron -> Heaven-Rank* Tallies, caravan escorts, Wanted bounties, siege auxiliary contracts & hireable bodyguards).
- **Denser Living Maps, Clustered Foraging, Tools & Ambient Wildlife**: 45–80+ clustered herb/bamboo/ore/jade nodes per map with seasonal regrowth, crafted Axes/Pickaxes/Sickles boosting rare yields, skittish wildlife & hunting (*Ti Xiu* beast feasts), and street/courtyard micro-life (market stalls, shrines, sparring dummies, rice paddies & roadside peddlers).
- **Regional Weather, Monsoon Sailing, Cartography & Provincial Borders**: Wind/humidity-driven Spirit-Skiff speeds & desert sandstorm visibility penalties, Market Town Cartographers selling partial provincial World Atlas charts, and Provincial Customs border checkpoints / toll ferries.
- **Counterfeit Relics, Era-Stratified Ruins & Multi-Peak Sect Courtyards**: Stele rubbings & forged relic lineages vs. Scholar appraisals, distinct floor/guardian themes per historical Era inside causal ruins, and distinct peak courtyards (Sword Peak sparring rings, Punishment Cliff, multi-story Scripture Towers).
- **Interactive Palace *Jinshi* Exams, Dragon-Throne Room & Host-Cycle *Xinmo***: Interactive poetry/law/stratagem exam choices, dedicated Throne Hall chamber in the Imperial Capital, realm-wide Dynastic Mandate decrees, and contextual *Xinmo* temptation whispers during unwitting NPC host patrols.
- **Biome Tempering Crucibles, *Tianji* Pamphlets & Face-Value Commerce**: Lava/glacier/sword-gravity *Ti Xiu* crucibles in caverns, restocking `tianji_jade_scroll` pamphlets & broker alias erasure, and *Tianji* fame discounts/markups in merchant trade.
- **Animated Atlas Caravans, Siege Trap Choreography & Embodied Companions**: Real-time marching caravan icons on World Atlas, turn-by-turn formation AoE bolts during gate sieges, orbiting embodied `natal_fabao` sprites, and age-scaled buried spirit wine.
- **Five-Element Cauldron Synergies, Steam-Fog Stealth & Spirit-Ice Crisis Wakeups**: Multi-slot pill recipe notebooks, `SteamFog` line-of-sight blocking, and heirloom distress interruptions during multi-decade Spirit-Ice hibernation.
- **Yao-King Beast Tides, Atlas Divination Pins, Ten-Hall *Diyu* & Yaochi Heist**: Multi-tile roving Yao-King mini-bosses, pulsing Meteor/Mirage omen pins on World Atlas, navigable *Diyu* halls (Naihe Bridge, Three-Lives Stone, Yama's Ledger), stealth Yaochi Peach Orchard raids, and Celestial Faith edicts affecting mortal shrines.
- **Optional iOS/iPadOS `.xcframework` Packaging**: Extend touch-friendly packaging to iOS/iPadOS alongside Android, Windows, Linux/Steam Deck, and macOS.

Share your ideas and bug reports in the **itch.io comments**!
