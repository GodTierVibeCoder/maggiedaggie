# Design Specification

> Title: **Xianlu** (仙路, "the immortal road"; the repository keeps its old name, maggiedaggie). Status: living document; the "Locked" items
> in §10 are engine commitments, everything else is design intent we iterate on.

## 1. Pitch
A systemic, top-down pixel-art roguelike set in a strange, Chinese-inspired world of our own.
Start as a nameless mortal with a rusted sword and a bad cultivation manual. Climb the long ladder
of mortal cultivation, survive qi deviations that warp your flesh, earn sworn siblings and blood
enemies, fall in love, raise children who inherit your bloodline (and your grudges), found a sect,
survive the heavenly tribulation and **ascend to the Immortal Realm**, where the Heavenly Court
rules a chain of worlds and politics is just war with better manners.

Inspirations: *Caves of Qud* (weird systemic world, mutations, emergent stories),
*Dwarf Fortress* (deep simulation, history, relationships), *Elin* (cozy-meets-chaotic life sim),
*Crusader Kings* (family, lineage, succession), wuxia/xianxia fiction (cultivation, sects, jianghu,
celestial bureaucracy).

## 2. Setting & Tone
- **Tone:** a deliberate wuxia → xianxia mix. Early game is grounded: mortal martial artists,
  bandits, rival schools, swordplay. Power escalates toward the mythic: flying swords, spirit
  beasts, immortal ruins, tribulation lightning, then the politics of the heavens.
- **Weirdness: *Caves of Qud* level.** Strange is normal here. Qi pollution mutates beasts and
  people; failed cultivators become things with too many eyes; jade-skinned hermits trade in
  memories; bronze puppets of a vanished artisan sect still patrol their halls.
- **Cosmology (original, not historical China):**
  - **The Mortal Realm:** one large world. Its people live under the **jianghu**: sects, clans,
    bandit fortresses, river towns and wild qi-tainted lands.
  - **The Immortal Realm:** a **chain of worlds** above the mortal one, each with its own
    geography, factions, rules of qi and cultivation realms. Ascended cultivators arrive at the
    lowest world and climb.
  - **The Heavenly Court** rules much of the Immortal Realm: a vast celestial bureaucracy of
    offices, ranks, decrees and rival ministries. Its rule is real but contested.
  - **The Sundering:** long ago a **war in the heavens** tore celestial palaces loose and dropped
    them into the Mortal Realm. These are the *Fallen Immortal Ruins*: relics, mad sword
    spirits, warped qi, and clues to what the Court would prefer mortals forget.
  - Sources of strangeness: qi deviations, fallen-immortal corpses whose qi corrupts zones,
    sentient artifacts, talking beasts, fox spirits, jiangshi, ghosts with unfinished business,
    artisan-sect automatons, and things that slipped down from the heavens.
- **Biomes** (each with its own 32-color palette): weeping jade caverns, fallen immortal ruins,
  misty bamboo forests, cursed marshes, salt deserts, river towns, frozen peaks; immortal worlds
  add cloud seas, floating mountains, star-iron wastes, palace cities and stranger places.

### 2.1 Terminology (to keep design and code unambiguous)
| Term | Meaning |
| --- | --- |
| **World / Realm (cosmology)** | The *Mortal Realm* or one of the *Immortal Realm*'s worlds. In code: `world` / `plane`. |
| **Cultivation realm** | A step on the cultivation ladder (e.g. Foundation Establishment). In code: `realm`. |
| **Stage** | A subdivision of a cultivation realm (e.g. Early / Middle / Late / Peak, or 1st-9th layer). |
| **Tier** | Whether a cultivation realm belongs to the *mortal* or *immortal* ladder. |
| **Grade** | How exalted an item is (Mortal -> Spirit -> Earth -> Heaven -> Immortal -> Divine). |
| **Quality** | How well a particular item was made (Crude -> Legendary). |

## 3. Gameplay Modes & World Structure
- **Unified protagonist / sect play.** Start as a lone cultivator (and found a sect later) or
  start directly in **Sect Focus** mode. Nothing is player-only: an entity is controlled
  because it has `DirectPlayerControl`; sect mode swaps control to `CommanderCursor` +
  `SettlementJobBoard` while disciples run `ColonistAI`.
- **Spatial grid:** 2D top-down tile maps with discrete transitions (stairs, secret-realm floors,
  adjacent zones, and ascension between worlds).
- **Simulation bubble:**
  - *Foreground:* full turn-by-turn simulation of the active chunk.
  - *Background:* abstract ticks for off-screen sects, clans, NPC lives (marriages, births,
    breakthroughs, deaths), feuds, trade, beast tides, history, and Heavenly Court politics.
  - Multiple worlds tick in the background at their own rates (time may flow differently
    in the heavens).

## 4. Core Pillars

### 4.0 Difficulty: unforgiving, but fair and fun
- **The world doesn't scale to you.** Walking in unprepared (no healing, bad gear, wrong realm,
  qi empty) gets you killed. Preparation is the main skill: scouting, carrying pills, choosing
  fights, meditating to full before a breakthrough, retreating up the stairs.
- **Luck is allowed to save you.** Rare drops, a lucky deviation, a sympathetic stranger, or a
  desperate breakthrough can turn a doomed run. High variance is fine; *unavoidable* death is not.
- **Every death must be explainable** from information the player had (inspect, profiles, the
  log, sensed danger). No unseeable one-shots; telegraph big threats (guardians, tribulations).
- **Fun over punishment:** setbacks (deviations, torn meridians, broken gear) should create new
  stories and choices, not just subtract power. Anti-grind automation stays so preparation
  isn't tedium.
- Balance check: the balance bot (a "prepared but naive" player) should clear roughly half of
  starting realms; a careful human more, a careless one far less.

### 4.0.1 Perception
The message log only reports what the player's side can **see** or **sense**: events at
visible cells, things that happen to the player, and events within a cultivator's spiritual
sense (`sense_radius`, grows with realm; Qi Condensation senses 2 cells through walls).
Unwitnessed fights, deaths and breakthroughs still happen; you just learn of them later.

### 4.1 Cultivation
- **Qi** is a resource stored in the **dantian** and moved through **meridians** (modelled as
  body parts, so meridians can be damaged, blocked, severed or mutated).
- **Two ladders, many stages** (all data-driven in TOML; names can be changed):
  - *Mortal tier:* Body Tempering → Qi Condensation → Foundation Establishment →
    Core Formation → Nascent Soul → Soul Transformation → Void Refinement → Body Integration →
    Mahayana → Tribulation Transcendence → **Ascension**.
  - *Immortal tier:* True Immortal → Earth Immortal → Heaven Immortal → Mystic Immortal →
    Golden Immortal → Taiyi Golden Immortal → Daluo Golden Immortal → Immortal Monarch → …
  - Each cultivation realm has **stages** (Early / Middle / Late / Peak, or 1st–9th layer), each
    with its own progress, stat gains and small bottlenecks; crossing realms is the big,
    dangerous breakthrough.
- **Spirit roots** (innate talent, inherited): single-element roots cultivate fast; five-element
  "trash" roots are slow but flexible; mutated roots (thunder, ice, wind, void) are rare and coveted.
- **Cultivation methods** (manual items) set element, speed, the realm they can reach and
  side-effects. Bad manuals exist and are tempting; forbidden ones exist and are worse.
- **Paths:** qi cultivation, **body cultivation**, soul cultivation (divine sense), and hybrids.
- **Dao comprehension:** insight into Laws (Sword, Fire, Water, Space, Time, Karma, …) in levels;
  unlocks technique evolutions and higher-tier breakthroughs.
- **Breakthroughs** need saturated qi, progress and often resources (pills, formations, a safe
  cave abode, a protector). Failure risks **qi deviation**: injury, crippled meridians, a mutation,
  or **heart demons**.
- **Lifespan** grows with each realm. Mortals live decades, cultivators centuries, immortals far
  longer, so an immortal ancestor can watch generations of descendants rise and fall.
- **Enlightenment:** rare insight events (a waterfall, a lost duel, a master's riddle).
- **Heavenly tribulation:** major breakthroughs (and ascension) summon lightning trials that
  scale with power and karma: boss fights against the sky.

### 4.2 Martial Arts & Techniques
- Techniques are active abilities defined in TOML (qi cost, range, shape, element, effects),
  learned from manuals, masters, inheritance trials or enlightenment.
- **Mastery levels** per technique (Initial → Minor → Major → Perfect → Dao-level), evolving with
  Dao comprehension; stances; weapon arts (sword, saber, spear, fist, hidden weapons).
- Classic wuxia moves as systemic tools: acupoint strikes (paralyse), qinggong (leap/dash),
  internal-force palms (knockback), sword qi (ranged), sword intent, domains, poison arts.

### 4.3 Physiques, Bloodlines & Deviations (mutations)
- **Physiques** (innate, often inherited): e.g. Nine-Yin Body, Iron Bone Constitution.
- **Bloodlines**: rare ancestral traits passed to children (fox-spirit blood, dragon-vein,
  fallen-immortal blood).
- **Deviations**: Qud-style mutations from qi accidents, tainted zones, or forbidden arts -
  some useful (third arm, bronze skin), some cursed, many both. Mutations can grow body parts,
  which become new equipment slots.
- **Visual pragmatism:** sprite overlays/tints when art exists; **always** an explicit HUD /
  inspect badge fallback so gameplay never waits on art.

### 4.4 Items, Relics & Treasures
Every item is an individual object with its own history.
- **Grade** (how exalted): Mortal → Spirit → Earth → Heaven → Immortal → Divine, each with
  Low / Middle / High / Peak sub-grades. Higher grades need higher cultivation to wield fully.
- **Quality** (how well made): Crude → Common → Fine → Exquisite → Masterwork → Legendary;
  scales the item's stats.
- **Durability:** items wear with use, can break, and are repaired with materials, forging, or
  qi nourishment. Broken relics can be restored.
- **Refinement:** +1 to +9 forging upgrades with escalating risk.
- **Enchantments & inscriptions:** engraved formations, elemental affinities, socketed spirit
  stones and beast cores.
- **Binding:** blood-refine an artifact to bind it to its owner; unbound treasures can be stolen
  and used, at a penalty.
- **Artifact spirits:** high-grade treasures can awaken a spirit with a personality, memories
  and opinions. Artifact spirits are people in the relationship system.
- **Spatial storage:** storage pouches and rings expand carrying capacity by grade.
- **Spirit stones** come in grades and are currency, qi source and formation fuel.

### 4.5 Cultivation Crafts
All recipes are TOML; quality, failure and danger are systemic.
- **Alchemy:** gather spirit herbs and beast cores; refine **pills** in a furnace with fire control.
  Pills have grade and quality; high-grade pills summon pill tribulations. Overusing pills builds
  **pill toxicity**. Special flames (beast flames, heavenly flames) are treasures in themselves.
- **Forging / artifact refining:** weapons, armor, flying swords, storage rings; materials
  decide grade, technique decides quality.
- **Talismans:** painted single-use spells (fire, shield, escape, sealing).
- **Formations / arrays:** spirit-gathering arrays (faster meditation), defensive arrays,
  trap arrays, illusion and teleport arrays; key for sects and cave abodes.
- **Spirit fields & herb farming**, **spirit beast taming and contracts**, **puppetry**
  (artisan-sect automatons), **poisons & medicine**, **divination**.

### 4.6 People & Relationships (deep)
Every named NPC is a person, not a quest dispenser.
- **Identity:** generated name, age, appearance, cultivation, spirit root, sect/clan, personality
  traits (e.g. proud, gentle, vengeful, greedy, loyal), values (righteous ↔ demonic, ambition,
  tradition), likes/dislikes, goals.
- **Memory & opinion:** NPCs remember what you (and others) did. Opinion is a sum of
  **reasons with decay** ("saved my life +40", "humiliated me in public −30", "shares my love
  of poetry +10"), always inspectable so relationships are legible.
- **Relationship types:** acquaintance, friend, rival, **sworn sibling** (oath ceremony),
  **master / disciple**, lover, spouse, enemy, **nemesis**.
- **Debts and grudges:** debts of gratitude must be repaid; **blood feuds** propagate to family
  and sect. Kill someone's master and their disciples may hunt you for years.
- **Face & reputation:** per sect, clan, region and (later) celestial office; gossip spreads.
- **Interactions:** talk, ask about (people, places, rumours), gift, spar, train together,
  insult, threaten, recruit, propose an oath, confess, duel to the death.

### 4.7 Romance
- Attraction from compatibility (traits, values, shared history, cultivation path).
- Courtship through actions: gifts that match tastes, shared adventures, saving each other,
  festivals. Jealousy, rivals in love, heartbreak and betrayal are possible.
- Escalation: confession → partners → marriage ceremony. High-intimacy couples can learn
  **dual-cultivation** techniques.
- Lifespan gaps create stories: a cultivator outliving a mortal spouse; lovers separated by
  ascension.
- Player preferences are configurable (any pairing; romance can be toggled off).

### 4.8 Family & Lineage
- Marriage, pregnancy and children; children inherit appearance, physique, spirit root,
  bloodline, talent and some traits from both parents (with mutation chance).
- Time passes: children grow up, can be trained, take your techniques, choose paths.
- **Family tree** UI, clan name and reputation, heirlooms, ancestral hall.
- **Succession:** in persistent mode, when you die you can continue as your heir or a disciple -
  inheriting the world, the family's wealth, and the family's enemies.
- **Across worlds:** ascended ancestors can watch over (or meddle with) descendants left in the
  Mortal Realm; descendants may one day ascend to join, or confront, them.

### 4.9 Sects (colony mode)
- Found a sect: choose a site, build halls, lay formations, set rules and a sect manual.
- Recruit disciples (relationships matter: loyalty, rivalries, romances inside the sect).
- Jobs: cultivate, farm spirit herbs, refine pills, forge, paint talismans, maintain formations,
  guard, teach, hunt.
- Sect politics: elders, succession, betrayals, tournaments, wars with other sects.

### 4.10 The Jianghu (Mortal Realm background world)
- Sects, clans, bandit fortresses, demonic cults and mortal courts with goals, resources and grudges.
- Living NPCs off-screen: they cultivate, marry, have children, break through, die.
- World events: **secret realms** opening, sect tournaments, beast tides, plagues, wars, and
  occasionally something falling from the heavens.
- History log and legends: your deeds (and failures) become stories NPCs tell.

### 4.11 Ascension & the Immortal Realm
- **Ascension:** at the peak of the mortal ladder, survive the ascension tribulation to rise to
  the lowest immortal world. What you leave behind (family, sect, enemies) keeps living.
- **A chain of worlds:** each immortal world has its own biomes, palettes, factions, resources,
  cultivation realms and rules (thin qi, heavy gravity, eternal night). Climbing to higher
  worlds is a major goal.
- **The Heavenly Court:** a celestial bureaucracy of ministries and offices (river gods,
  star lords, thunder ministry, records of fate). Ranks are earned by merit, patronage, exams
  and scandal. Ascended mortals start at the bottom.
- **Heavenly politics:** factions inside the Court, rival powers outside it (demon kingdoms,
  rogue immortals, ancient clans, remnants of the Sundering's losers), edicts, purges,
  alliances, celestial wars. The same opinion/grudge/reputation systems apply, at higher stakes.
- **Time flow:** worlds may run at different rates. A few immortal years can be generations
  below.

### 4.12 Fun Hooks (what makes stories happen)
Secret realms and inheritance trials · tournaments · revenge arcs · arrogant young masters ·
treasure scrambles · wandering masters who test you · enlightenment moments · heavenly
tribulation · sworn-sibling oaths · forbidden techniques with a price · ghosts asking favours ·
playing your own grandchild who avenges you · an artifact spirit that falls in love · a pill
furnace exploding mid-refine · being appointed god of a minor river and getting dragged into
celestial office politics.

## 5. Death & Persistence (world-gen toggle)
- **Classic roguelike:** strict permadeath.
- **Persistent / lineage:** checkpoints, or continue in the same world as your heir, a disciple,
  or a surviving sect member.

## 6. Art, Visuals & Feedback
- **Two levels of art detail:**
  - *Map:* handcrafted **`48x48` layered Aseprite sprites** (`485` core PNGs, plus **`96x96` `2x2` apex bosses** and **15 live character overlays** for weapons, headgear, cloaks, mutations, and prosthetics).
  - *Portraits:* detailed **`96x96` 24-layer true-pixel faces** on profiles, inspect windows, dialogues, Nemeses, Tianji Scrolls, and Factions, rendered across 3 identity states (known face, masked alias, or ink-wash silhouette).
- **Portraits are layered from parts** (face shape, skin tone, eyes with heterochromia, brows, nose, mouth, hair style and color, facial hair, scars, accessories, clothing collar, and clan marks), defined in `portraits.toml`. Children inherit features from both parents (with mutation chance), and qi deviations, bloodlines, and injuries add portrait overlays with the usual badge fallback.
- Item grade and quality are visible at a glance (name color, border, and explicit text labels).
- **5-material dark-mode pixel UI:** crisp `9-slice` frames across lacquer, silk, jade, vermilion, and obsidian, paired with a `320x180` animated twilight title panorama and subtle biome/weather atmosphere.
- **Strict 32-color palette per biome** for the map, defined in `biomes.toml` and `palettes.toml`. Sprites are palette-indexed so one sprite recolors per biome. Portraits use a dedicated **64-color portrait palette** so skin tones and features stay consistent across biomes.
- Glyphs are the guaranteed fallback for any missing map sprite.

## 7. Controls & Quality of Life
- Keyboard-first (WASD / arrows / vi-keys / numpad + hotkeys) with full mouse support and
  **right-click context menus** on any tile, item, creature or person. Every action is
  reachable both ways.
- **Auto-Explore** (pauses on hostiles, hazards, POIs) and **Auto-Collect** rules (category,
  grade, quality, weight-to-value ratio, liquid type).
- Relationship legibility: inspecting a person shows *why* they feel what they feel.

## 8. Tech Stack & Modding
- Rust Cargo workspace: `bevy_ecs` 0.20 headless `sim_core` + `frontend` + `godot_bridge` (GDExtension) + Godot 4.8 client (`godot/xianlu/`).
- Drop-in mods: `mods/<mod_name>/*.toml` (+ optional `.png` sprites) register new content at startup without recompiling.
- All `28` live `mods/core/` files load through the same pipeline: `autocollect`, `biomes`, `bodies`, `creatures`, `cultivation`, `daos`, `dialogue`, `enchantments`, `factions`, `formations`, `furniture`, `grades`, `items`, `materials`, `mod`, `mutations`, `names`, `offices`, `palettes`, `physiques`, `portraits`, `realms`, `recipes`, `scenarios`, `spirit_roots`, `traits`, `worldgen`, and `worlds`.

## 9. Scope Note
The vision is deliberately huge. It is reached milestone by milestone, each one playable on its
own (see the roadmap). Systems are built general enough that new worlds, realms, grades and
crafts are mostly *content* (TOML), not new code.

## 10. Locked Engine Commitments
- `sim_core` is headless and deterministic (`ChaCha8Rng` from `WorldSeed`, ordered collections).
- All tunable content lives in TOML, loaded through the same loader mods use.
- Pure ECS composition; priority-ordered events; nothing hardcoded as player-only.
- Two-tier ticking (active chunk vs. background world), extended to multiple worlds.
- 32-color biome palettes; sprite modifiers always have a UI badge fallback.
## 11. Shipped Core Pillars (0.5.30 Snapshot)

The early V2/V3 design addenda below have been consolidated into what is actually implemented in 0.5.30:

- **Cultivation, Three Paths & Custom Forge:** 19 Mortal-to-Immortal realms with exponential leaps, Weiya aura stances, Golden Core grades (9 to 1), realm-scaled multi-wave tribulations, a unified 9-wave **Golden Celestial Gate** ascension storm, rootless 9-realm **Body-God (*Ti Xiu*)** with interactive lava/frost/gravity crucibles, **Pure Soul Sovereign** (*San Zhan* & *Fenshen* clone revival), 38 skills (Lv.100 cap, 12 life skills), and the **5-Layer Custom Dao Forge** with Qud-style pixel VFX and subtle shockwave rings.
- **Gear, Curios, Organ Alchemy & Chaos:** 11 equipment slots with gear sets, boss unique relics, upper-realm resonance scaling, procedural [CURIO] items, exact-variant stacking, Item Locks, Spatial Storage Rings, two-stage material crafting, 3-slot emergent cauldron alchemy, 8-species *Gu* worms, organ harvesting/grafting, sealing arrays, *Duoshe* possession, runaway sentient pills, jealous Sword Spirits, a persistent 24x18 Spirit-Gourd pocket realm, and weaponized lightning-rod chains.
- **Six Non-Human Paths & True Parasitic *Xinmo*:** Playable Spirit Beast (*Yao*), Sword Spirit, Plant Spirit, Yin Ghost / *Jiangshi*, Bronze Automaton, and Heart Demon (*Xinmo*), backed by 5 fog-hidden enclaves, ~15% disguised settlement NPCs, hotbar-bindable racial techniques, and true invisible host-riding *Xinmo* vessel theft.
- **World, History, Atlas & Procedural Sandbox:** Configurable continents (80x50 to 420x260) across 6 climate provinces, pre-embark **World History Weaver** leaving causal ruins, closed-door FOV, seamless surface borders, linked 104x68 multi-tile districts, 3-tier Fog-of-Intel World Atlas (M) with 24 regional minor factions and geodesic borders, fog-gated Backspace POI Finder, organic procedural world events (proc_events.rs), Top 6 procedural systems (proc_systems.rs), 30-day seasons with 6 weather types, mounts, and the strictly read-only **Jianghu Almanac**.
- **People, Crime, Economy & Continuity:** 96x96 24-layer 64-color portraits with 3-state identity rendering (known face, masked alias, silhouette), PersonaStats (Beauty, Hygiene, Sanity, Intoxication, flammable breath, bone-sculpting), Earned Titles and sticky Street Epithets, multi-faction Nemesis Pyramid (F8), proactive spouse/sworn-sibling/roaming-heir events, oath-lawyer loopholes, pickpocketing/framing with 4-stage alarms and sabotagable gongs, enterable 30x22 **Grand Velvet Auction Hall** and nocturnal Ghost Market, Party Studio (cap 4), 3-path death continuation, permanent living retirement, and playable 52x24 **Living Diyu** jailbreak.
- **Sects, Empire & Full-Scale Immortal Continents:** 4-tradition playable sect entrance trials, dedicated **Sect Commander HUD (F6)** with frontier start picker, undercover spies, and **Embody Any Disciple**, Mortal Empire / *Longqi* / 3-question *Jinshi* exam / Dragon-Throne Hall, 4 full-size Immortal Continents with 16 Mystical Clans and Immortal Spirit Jade, pixel-art Cosmology / Court / Diyu scrolls (U / ]), Rank-0 insult offices, and the playable 36x22 **Millennial Peach Banquet**.
- **Onboarding & Multi-Platform Polish:** 15-chapter 3-track Tutorial Academy (Mastery X/15, Suggested Next, Skip Step, Replay, opaque desktop + single-line mobile docked bar, directional edge beacon), 10 real-run JIT Smart Dao Tips, 30 Dao Compendium entries, inline ? help buttons in all 5 studios, SAVE_VERSION = 11 cross-version saves, and Android touch HUD parity.
