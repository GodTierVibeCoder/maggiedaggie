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
| **Stage** | A subdivision of a cultivation realm (e.g. Early / Middle / Late / Peak, or 1st–9th layer). |
| **Tier** | Whether a cultivation realm belongs to the *mortal* or *immortal* ladder. |
| **Grade** | How exalted an item is (Mortal → Spirit → Earth → Heaven → Immortal → Divine). |
| **Quality** | How well a particular item was made (Crude → Legendary). |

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
- **Deviations**: Qud-style mutations from qi accidents, tainted zones or forbidden arts —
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
- **Refinement:** +1 … +9 forging upgrades with escalating risk.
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
- **Succession:** in persistent mode, when you die you can continue as your heir or a disciple —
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
  - *Map:* simple, readable 16×16 sprites drawn at 2×.
  - *Portraits:* **detailed pixel-art faces** on the character profile, inspect and dialogue
    screens. This is where characters get their personality.
- **Portraits are layered from parts** (face shape, skin tone, eyes, brows, nose, mouth, hair
  style and color, facial hair, scars, accessories, clothing collar), each part palette-indexed
  pixel art defined in TOML. This lets every generated NPC have a unique face, and lets
  **children visibly inherit features from both parents** (with mutation). Qi deviations,
  bloodlines and injuries add portrait overlays (third eye, jade skin, missing eye) with the
  usual badge fallback.
- Item grade and quality are visible at a glance (name color / border from the palette, plus text).
- Art is **generated by the agent**, ink-wash flavoured.
- **Strict 32-color palette per biome** for the map, defined in TOML. Sprites are palette-indexed
  so one sprite recolours per biome. Portraits use a dedicated 32-color portrait palette so skin
  tones and features stay consistent across biomes.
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
- Drop-in mods: `mods/<mod_name>/*.toml` (+ optional `.png` sprites) register new content at
  startup without recompiling.
- Current content tables: `item`, `creature`, `material`, `biome`, `body_plan`, `mutation`,
  `name_pool`, `palette`, `realm`, `cultivation_method`, `technique`.
- Planned: `grade`, `quality`, `enchantment`, `recipe` (alchemy, forging, talismans), `formation`,
  `spirit_root`, `dao`, `world` (cosmology planes), `office` (Heavenly Court), `faction`, `trait`,
  `relationship_rule`, `event`.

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

## 11. V2 Deepening Specification (Locked Design Decisions)
1. **ACS-Lite Cultivation & Golden Core Grades (Grade 9 → Grade 1):** Slow, earned multi-decade cultivation (~15–30 in-game years from Mortal to Immortal) combining ambient Qi / wild spirit veins, weather, buildable Five-Element gathering arrays, split Qi vs Dao Comprehension / Mental-State bottlenecks, pill toxicity resistance, and permanent Golden Core Quality Grades (`9..1`) locked in at Core Formation.
2. **Every-Major-Realm Tribulations & Virtuous/Demonic Karma:** Multi-wave sky trials trigger from Core Formation upward and must be survived before realm promotion succeeds. Virtuous Karma (`+`) earns Golden Merit shields, Court office favor, orthodox trust, and auspicious encounters; Demonic Karma (`-`) unleashes Scarlet Karma Thunder, orthodox bounties, Censorate purges, and empowers forbidden manuals and blood-fed relics.
3. **Branching Dao Technique Evolutions:** Combat-weighted XP across 5 tiers (`0 / 50 / 200 / 600 / 1,500`) displayed on live UI XP bars; at Peak/Dao mastery, choose 1 of 2–3 specialized evolutions per technique.
4. **Full *Qud* × Xianxia Organ Alchemy:** Harvest Spirit Roots, Bloodline Essence, Golden Cores, and Nascent Souls from captives or fresh corpses to graft, fuse, puppet, brew into forbidden marrow pills, or sell on black markets—at heavy Demonic Karma and traceable stolen-qi blood-feuds.
5. **Full Jianghu Commerce & Underground Auctions:** Village/market shops, sect merit exchanges, and secret Black-Market Auctions where harvested organs and forbidden manuals draw high bids (and post-auction ambushers) using the weightless auto-collected `Wallet`.
6. **Full *Shadow of War* Nemesis System:** Ranked Faction Hierarchy Board bridging local chunks and off-screen `WorldState`; rivals flee with talismans, cheat death with scars/prosthetics, humiliate/capture or trigger Heir feuds on defeat, learn counter-elements, climb faction ranks, ambush breakthroughs/tribulations, and can be broken/turned/puppeted.
7. ***Elin*-Style 6-Tab Status Window & Multi-Vector Information Fog:** Visual gauges + paper-doll/meridian diagram UI; stranger stats are hidden behind `NpcKnowledge` (`???`) until uncovered via relationship trust, combat/sparring observation, teahouse info-brokers, appraisal relics, or risky active Divine-Sense `Probe`s.
8. **Multi-Region `80×50` 2D Sprite Overworld & Constrained Procedural Worldgen:** Tile-by-tile walkable/flyable map rendered via `palette.gdshader`, with distance/terrain-constrained consistent major landmarks plus Poisson-disc procedural wild caves/tombs/spirit veins and roving caravans/war-parties/Nemeses.
9. **Destiny Point-Buy Scenarios, Playable Species & Optional Tutorial:** Point-buy starting scenarios ordered by difficulty with an "Unbound Sandbox" free-edit toggle for stats and all 11 portrait layers, an opt-in Starting Village Elder & Cavern Floor-1 quest tutorial, clean-slate *Lone Wanderer* vs. history/location-distinct asymmetric starts, and **five playable non-human species**: *Spirit Beasts (Yao)* (core-eating & *Huaxing* human transformation tribulation), *Sword & Treasure Spirits (Qi Ling)* (metal-devouring Blade Integrity, solo flying blade/bronze puppet or bonded NPC Wielder), *Ghosts & Awakened Jiangshi* (Yin/incense cultivation, door phasing, midday sunlight burn, corpse-part stitching), *Plant Spirits & Shrine Deities* (spring-rooting & faith/incense domains), and *Sundered Bronze Automatons* (chest-reactor stones/cores & 4–6 arm upgrades).
10. **Zero-Bloat Client Polish:** Godot 4.8 kept with slimmed `lazy-function-tables` bridge, modular `.tscn` scenes, custom 32-color pixel-art game icon (`icon.png`/`icon.ico`), and procedural in-memory synthesized SFX driven by an event-based `AudioCue` queue (`0 MB` audio files).
11. **Deadpan *Qud* × *Elin* Systemic Tone & Unified `Skills`:** Lethal xianxia rules played straight so absurd stories emerge from physics, mutations, and jealous artifact spirits. Unifies ~26 core `Skills` (Martial/Weapon Styles, Footwork, Inner Cultivation Habits & Jianghu Crafts) with procedural `SkillRegistry` unique NPC signature styles. Core skills awaken slowly through repeated action (`45–120` uses with comprehension hints) or **Fortuitous Encounters (*Qiyu*)**, while unique procedural NPC skills are learned via tuition, close `Friend`/`Lover`/Master bonds (free & secret-sharing), extortion, manuals, or repeated combat observation with high Divine Sense.
12. **Tactical Combat, Missing-Limb Consequences & High-Realm Regrowth:** Aimed Limb & Dantian strikes (disarming arms, crippling legs, dazing/knocking back heads, or non-lethally shattering dantians), destructible interior wall knockback slams, weaponized Tribulation Surfing (luring foes into breakthrough sky-lightning), two-handed weapon & movement restrictions on severed limbs, early beast/prosthetic grafts, and Core-Formation+ flesh/meridian regrowth (`Nine-Turn Jade Lotus Pill`).
13. **Deep NPC Psychology, Yandere Obsession, Heart-Demon Oaths & Personal Lineage:** Expanded 30+ traits & social masks, hidden `Obsession (0..100)` + `Concealment` romantic tracks (eerie dialogue bleed, map/overworld stalking, keepsake theft, rival sabotage, kidnapping/devotion climaxes, and jealous off-hand-sabotaging Artifact Spirits), binding **Heart-Demon Oaths** with literal-wording loopholes and sky-thunder backlash, `1–3` personal apprentices even for lone hermits, and incense-fed **Ancestral Spirit Tablets**.
14. **Captivity, Freeform *Dongfu* ("Build Anywhere") & Corrupt Heavenly Bureaucracy:** *Kenshi*-style Meridian-Sealing Chains, cages, ransoms, and prison breaks; dig/build caves, halls, arrays, and cages anywhere with faction land ownership, *Land Deeds*, and *Illusion-Array* hermit squatting (old bases persisting as world ruins for heirs); and corrupt Immortal Court powers (rigging tribulations, editing karmic ledgers, smuggling blessings while evading Censorate audits).
15. **Dao Comprehension & Player-Created Martial Arts / Cultivation Scriptures:** Tracks domain `DaoComprehension` built from leveled Skills, Peak/Dao techniques, organ/core dissection, tribulations, and Fortuitous Encounters. Unlocks custom Martial Strikes / Footwork / Counter Stances at Foundation Establishment+ and full Inner Cultivation Methods at Core Formation+. Creating beyond current understanding yields playable flawed drafts (*Qi Backlash on Miss*, *Meridian Strain*, *Heart-Demon Whisper*) revisable in later seclusions and transcribable onto physical **Jade-Slip Manuals** for disciples, heirs, black-market auctions, or rival Nemesis theft.
16. **Sealing Arrays, Body Possession (*Duoshe*), Sentient Pills & Wacky Deviations:** Multi-tile `FormationKind::SealingArray` wards powered by Spirit Stones (or zero-upkeep on Wild Spirit Veins) imprison targets with `MeridianSeal` suppression, block escape talismans, feed Qi-siphoning arrays/furnaces (`-Karma`), risk power-depletion breakouts & rescue raids, and spawn ancient sealed beings in procedural ruins. Paired with "Grandpa-in-a-Ring" antique remnant souls, player Nascent Soul body-hopping on physical death, Heaven/Immortal pills sprouting legs to flee the cauldron, and wacky Qi-deviation mishaps (reversed meridians, passive sword-qi furniture slicing, sleepwalking inner demon mischief).
17. ***Dongfu* Feng Shui, Mountain-Gate Honor Challenges & Final Overworld Sprite Sequencing:** Room materials, layout & spirit veins drive auspicious vs. baleful **Feng Shui** bonuses/haunts; rival sects accept legal 1v1 **Mountain-Gate Honor Challenges (*Shanmen*)**, tournaments, and distorted teahouse rumors; `Arc<ContentRegistry>` & submodule refactoring clear monolithic bloat in V2.6; and detailed pixel-art overworld/landmark sprites are sequenced last in V2.9 once all systemic mechanics are complete.

## 12. V3 Visual Overhaul, Continental World, *Dwarf Fortress* History, Mortal Empire, Body/Demon Paths & 4-Plane Immortal Realm Specification (Locked Design Decisions)
1. **Pixel-Art First Visual Overhaul (`V3.1`, Style-Prototype Sign-Off -> Full Rollout, `< 1 MB` Overhead):** Sequenced **first** in V3 (after user approval of before-vs-after prototype sheets): upgrade `sprite_tool` & map art from `24×24` to **`48×48` map sprites** and **`96×96` 18-layer portraits** (with independent Left/Right iris heterochromia, ancestry/clan marks, and synchronized paperdoll clothes/masks/hair/weapons) using 4-tone directional shading ramps and selective colored outlines ("sel-out"); Y-sorted **tall (`48×72`) and `2×2` (`96×96`)** sprites for Sect Pagodas, Empyrean Palaces, Ancestral Tablets, and major bosses (`corpse_king`, `elder_spirit_boar`, `fallen_star_monarch`, `astral_fiend`); **16-mask 2.5D connected autotiling** (continuous walls with 2.5D south masonry & floor drop-shadows, seamless rivers/roads/coastlines, and 4 seeded terrain variants); **modular `48×48` map paperdoll compositing** (equipped weapons, robes, hats, masks, severed-limb prosthetics, extra automaton arms, and mounts, preserving explicit UI badge fallbacks); idle breathing motion plus `<110 ms` non-blocking melee lunges, pixel slash/element arcs, hit-flashes, damage popups, and **Sleek Floating Jade-Lacquer UI** (`85%+` open map, live `96×96` corner portrait card, mini-atlas, 8-slot hotbar, translucent tagged chronicle feed, hover target card, and `192×192` status portrait + Studio Character Creator).
2. **`PersonaStats`, Beauty, Bone-Sculpting & `"Mad Daoist"` Psychosis (`V3.1+`):** Track an 8-stat `PersonaStats` component (`Beauty`, `Presence`, `Wit`, `Constitution`, `Willpower`, `Fortune`, `Hygiene`, `Sanity`, plus `sculpt_botches`) alongside combat attributes:
   - **Double-Edged Beauty (`-100..+100`) & Immortal Neutralization:** Extreme unmasked ugliness (`Beauty <= -60`) triggers NPC revulsion, vomiting, shopkeeper refusals/price hikes, or hostile beatdowns—mitigated by equipping a veil/mask (`silk_face_veil`, `porcelain_fox_mask`) or unleashed via the `Unmask & Horrify` combat skill; extreme mortal beauty (`Beauty >= +75`) grants negotiation bonuses while drawing obsessive admirers and ambush hazards. Starting Appearance is locked early; only **Foundation+ (`Tier 2+`)** cultivators can attempt risky **Bone-Sculpting** (`sculpt_bone_visage` via `jade_bone_sculpting_salve`), where failure botches the `96×96` portrait, reduces Beauty, and spikes Psychosis. Upon **Immortal Ascension (`Tier 11+`)**, everyone is inherently refined and `Beauty` no longer sways Immortal reactions—instead, heavy scar/botch marks radiate **+35 Sundering Dread** intimidation.
   - **Sanity & `"Mad Daoist"` Psychosis (`0..=100`):** Forbidden arts, Heart Demons, corpse desecration, and failed sculpting erode `Sanity`. At `Sanity <= 35`, unreliable-perception whisper logs surface, social propriety suffers, and erratic unpredictable footwork grants chaotic **Mad Daoist Evasion** (`+12%..+18%` dodge/bypass) at the cost of self-control risks.
   - **Hygiene, Drunkenness, Hunger/*Bigu* & Midnight Stealth:** Organ harvesting and mire travel drop `Hygiene` (stench alerts enemies and repulses polite society until washed in a `SpiritSpring` or purified with incense); V3 also wires Drunkenness (*Drunken Fist* synergy), Hunger vs. **Foundation+ *Bigu* fasting**, and midnight bedroom stealth rules.
2. **Configurable Continental Overworld (`~220×140` Default), 6 Climate Provinces, Seamless Local Edge-Walking & World Atlas (`M`):** Dynamic world dimensions (`80×50` Compact, `220×140` Continental default, `300×180` Grand Continent); 6 macro-provinces (*Central Jade Plains*, *Western Salt Desert*, *Northern Frozen Peaks*, *Southern Miasma Rainforests & Marshes*, *Sundered Heavenfall Badlands & Volcanic Rifts*, *Eastern Dragon-Sea & Mist Archipelago*); enter any random non-civilization tile with multi-floor unmapped wilderness caverns/micro-POIs and sparse dirty-delta snapshots (`0 KB` save overhead for unmodified wilderness tiles); walk seamlessly off local `[x, y]` borders directly into `[x+dx, y+dy]` (while `Tab` toggles Overworld); mortal river/sea Spirit-Skiffs and inter-province Teleport Arrays; zoomable Full-Screen World Atlas (`M`) with Terrain, Faction Border, Spirit-Vein, and Historical Ruin overlays plus click-anywhere A* journeying.
3. ***Dwarf Fortress*-Style Live History Weaver, Legends Mode & Causal Provenance Relics:** Deterministic `streams::WORLD_HISTORY` pre-game simulation (`150 / 400 / 1,000` years across named Historical Eras) with a live animated map/ticker in World Creation (`[Pause]`, `[Step]`, `[Fast-Forward]`, `[Embark in This Era]`), cross-linked Legends Encyclopedia (pre-embark & in-game `F7`), physical causal ruins (razed sects become named multi-floor ruins holding the slain Patriarch's corpse/tablet, lost manuals, historical Ring-Souls/Sealed Ancients, and battle-scarred canyons/thunder craters), `ItemHistory` provenance ledgers on notable items, and Turn-1 NPC lineages/grudges inherited from history.
4. **Living Sect Membership, Deep Inner-Sect Politics & Social Life, Sect Scenarios & Systemic Quest / Reputation Engine (`J`):**
   - Join and climb any NPC sect (*Sweeper/Servant → Outer → Inner → Core / Peak Master's Personal Disciple → Hall/Peak Elder → Young Sect Master Heir → Patriarch*, or usurp via coup / defect to found a breakaway sect), sharing the exact same inner-politics simulation as player-founded Sects (`F6`).
   - **Deep Inner-Sect Politics & Social Drama:** Rival Peaks/Halls (*Sword Peak*, *Pill Cauldron Peak*, *Formation Peak*, *Beast Valley*, *Law-Enforcement Hall*, *Shadow Intelligence Hall*) vie for Spirit-Vein shares, Foundation Pills, and budgets; **Council of Elders** votes on Sect Doctrine, wars, alliances, and succession patronage (with bribery, blackmail, and **Patriarch Succession Coups** when leadership is wounded in seclusion); Senior/Junior (*Shixiong*/*Shijie*/*Shidi*/*Shimei*) bullying & stipend extortion, romantic rivalries, inter-sect/clan political marriages, framing rivals before the **Law-Enforcement Hall** (Punishment Cliff, merit stripping, crippling, expulsion), 5-floor stocked Scripture Pavilions, and **7-Year Recruitment Trials**.
   - **5 New Sect Scenarios:** *Bullied Sweeper with a Secret Ring*, *Favored Peak Master's Youngest Disciple*, *Demonic Survival-Pit Initiate*, *Undercover Rival-Sect Mole*, and *Last Survivor of a Ruined Worldgen Sect*.
   - **4-Stream Systemic Quest & Reputation Engine (`QuestLog` / `J`):** Mandatory & optional Sect Task Hall duties, Town/Guild Commission Boards, Personal NPC Vow Quests, and World Event Calls driving 6 Reputation Privilege Tiers (`Hated → Suspicious → Neutral → Respected → Revered → Honorary Elder`).
5. **Mortal Emperor, Jade Imperial Palace Career & Imperial Dragon-Qi (*Longqi*) Politics:**
   - **Dual Imperial Career Ladders:** *Civil / Scholarly* (*County → Provincial → Palace Imperial Exams → Magistrate → Governor → Six Ministries Minister → Dragon-Guard Night-Watchman* policing rogue cultivators → *Grand Chancellor*) and *Military* (*Border Soldier → Centurion → Golden-Scale Palace Guard → Frontier General → Grand Marshal / Enfeoffed Duke* — or **usurp the Dragon Throne** to found a new Dynasty).
   - **Imperial Dragon-Qi (*Longqi*) & Court Intrigue:** The Imperial Capital's Dragon Vein & Imperial Jade Seal suppress hostile cultivator Qi inside Imperial cities, empower **Linked Army War-Formations** led by Generals, and bring heavy Heaven Karma on sects who murder royalty—forcing sects into **State Preceptor (*Guoshi*)** politics, backing rival **Imperial Princes**, Eunuch cabals, Consort clans, and rebel warlords.
6. **Rootless Body-Tempering Ascension (*Ti Xiu*), Pure Soul Sovereign & Playable Heart Demon (*Xinmo*, Species #6):**
   - **9-Realm Parallel Body-Tempering Ladder (*Sinew & Skin → Bronze Bones → Visceral Blood-Furnace → Golden Jade Marrow → Diamond Vajra Sovereign → Undying Martial Saint*):** Achieve **Physical Ascension** with `0` Spirit Root (or a shattered Dantian) via boiling Yao-blood baths, giant beast-meat feasts (**Blood-Vitality** pool burning poisons & regenerating mid-combat), 500 kg Black-Iron training shackles, volcanic/glacial extremes, and punching straight through Ascension Thunder unshielded (Blood-Qi incinerates intruding *Duoshe* & Heart Demons!).
   - **Path 3 — Pure Soul / Divine-Sense Sovereign:** Astral night-projection spying, playable **Illusion Domains**, corpse-puppet legions, and telekinetic multi-blade control.
   - **Playable Heart Demon (*Xinmo*, Species #6) + Playable Mind-Sea Inner Dungeon:** Start inside a living NPC host's Mind-Sea as a Parasitic Whisperer exploiting `Obsession`, pill toxicity, and broken oaths → fight their **Natal Soul Avatar** in a playable **Mind-Sea Arena** → transfer `DirectPlayerControl` into their body and maintain a **Social Masquerade** (spouses, Yandere admirers, Spirit Tablets, High-Sense Patriarchs, Thunder & Martial Saints act as existential counters) → seed and hop into stronger hosts (including optional *"Continue as Your Victorious Heart Demon"* on Tribulation soul-loss).
7. **Rumor-Driven Jianghu Leaderboards (*Tianji Scrolls*), Dynamic Epithets, Masked Dual-Identities, NPC-vs-NPC Coalitions & Grand Tournaments:**
   - 4 live rankings (*Peerless Masters Heaven Roll*, *Heavenly Pride Prodigy Roll* / *Tianjiao Bang*, *Scarlet Most-Wanted Bounty Roll*, *Divine Relics & Heavenly Flames Roll*) behind `???` fog-of-war until uncovered via gossip, *Tianji* booklets, notice boards, interrogations, or combat; dynamic Epithets; *Thousand-Faces* Skin Mask dual identities; planted false rumors; **Shadow Pavilion** assassin contracts; autonomous NPC-vs-NPC Nemesis wars, *Dongfu* sieges & multi-faction Crusade Coalitions; and traveling **Continental Grand Tournaments**.
8. **Dynamic Faction Territory Conquest, Inter-Sect & Imperial Diplomacy & Playable Mountain-Gate Sieges:** Live territory borders, town/mine conquest/razing/rebuilding, political marriage alliances, tribute, caravan raids/escorts, and playable multi-wave Mountain-Gate Siege & Defense battles behind Sect Guardian Arrays.
9. **Emergent Alchemy & Furnace Explosions, Natal Treasures (*Benming Fabao*), Embodied Artifact Spirits, Memory Corpse Puppets, *Gu*-Worm Jars, Banquets & Scholarly Dao Arts:** Property-driven alchemy with cauldron explosions; custom weapon quenching & Dantian-grown **Natal Treasures** with speaking **Embodied Artifact Spirits** (projecting phantom avatars & roaming rogue if their master falls); **Memory-Keeping Corpse Puppets** retaining the slain Nemesis's lifetime skills & haunts; **Hundred-Venom *Gu* Jars**; Yao-beast cooking, aged Spirit-Wines, Banquets, Zither music, and Dao Calligraphy scrolls.
10. **Five-Phase Tile Chemistry, Wuxia Acupoints (*Dianxue*), Leash Poisons, Physician Medicine, Combo/Bloodline Custom Arts, Bloodline Purity & Lifespan Entombment:** Conductive water lightning, freeze/steam fog, ignited wine gourds, collapsing pillars, corpse-miasma *Jiangshi*; pressure-point strikes & 30-day antidote-leash control pills; Physician diagnosis/sabotage; multi-hit **Combo / AoE / Bloodline-Locked Custom Arts** (`dao_creation.rs`); **Bloodline Purity (`1% → 100%`)**, atavism, dual-physique heir breeding & curse cleansing (`family.rs`); and *Five Decays* aging with **Spirit-Ice Self-Entombment**.
11. **Living Beast Ecology, Yao-King Beast Tides, Spirit-Herb Cross-Breeding, Heavenly Flames, Mounts & Wacky *Mijing* / Divination Phenomena:** Migrating herds & city-threatening Yao-King Beast Tides, hatchable/evolving mounts & familiars, mutated Spirit-Field cross-breeding, huntable sentient Cauldron Flames; full-moon Ghost Markets, drifting Mirage Cities, *Qud*-style Sundering law-warped zones & Heavenfall meteors, age/realm-gated 10+ rival **Secret-Realm (*Mijing*) Scrambles**, and **Hexagram Fate Divination** (*Tianji* lightning/lifespan backlash).
12. **Full 4-Plane Immortal Overworlds, Living Celestial Politics & The Ghost Underworld (*Diyu*):**
    - Give all **4 Immortal Worlds** (*Jade Cloud Lower Heaven & Astral Frontier*, *Sundered Titan-Gravity Wastes*, *Eternal-Night Nether Heaven & Demon Sovereignty*, *Thirty-Third Empyrean Jade Court*) true walkable/flyable Overworld grids, physical **Ascension Pool** spawns for `AscendedKin` & ascended Nemeses, Lower-World Faith/Incense fiefdoms, living Ministry NPCs/Ancient Immortal Clans/Demon Kingdoms in `SocialGraph`+`NemesisBoard`, grand **Millennial Peach Banquets** (attend with face or stage a Sun-Wukong heist rebellion), and usurping the Celestial Emperor; plus **The Ghost Underworld (*Diyu*)** (Yellow Springs soul rescues from the Book of Life & Death and same-world Reincarnation).
