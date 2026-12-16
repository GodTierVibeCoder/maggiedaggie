# Design Specification

> Working title: **maggiedaggie** (to be renamed). Status: living document; the "Locked" items
> in §9 are engine commitments, everything else is design intent we iterate on.

## 1. Pitch
A systemic, top-down pixel-art roguelike set in a strange, Chinese-inspired world of our own.
Start as a nameless mortal with a rusted sword and a bad cultivation manual. Temper your body,
condense qi, survive qi deviations that warp your flesh, earn sworn siblings and blood enemies,
fall in love, raise children who inherit your bloodline (and your grudges), found a sect — and
maybe, one day, face the heavenly tribulation.

Inspirations: *Caves of Qud* (weird systemic world, mutations, emergent stories),
*Dwarf Fortress* (deep simulation, history, relationships), *Elin* (cozy-meets-chaotic life sim),
*Crusader Kings* (family, lineage, succession), wuxia/xianxia fiction (cultivation, sects, jianghu).

## 2. Setting & Tone
- **Tone:** a deliberate wuxia → xianxia mix. Early game is grounded: mortal martial artists,
  bandits, rival schools, swordplay. Power escalates toward the mythic: flying swords, spirit
  beasts, immortal ruins, tribulation lightning.
- **Weirdness: *Caves of Qud* level.** Strange is normal here. Qi pollution mutates beasts and
  people; failed cultivators become things with too many eyes; jade-skinned hermits trade in
  memories; bronze puppets of a vanished artisan sect still patrol their halls.
- **World (original, not historical China):**
  - Long ago the **Heavenly Court fell** ("the Sundering"). Its palaces crashed to earth as
    ruins seeded with relics, mad sword spirits and warped qi.
  - The mortal world below — the **jianghu** — is a patchwork of sects, clans, bandit
    fortresses, river towns and wild qi-tainted lands.
  - Sources of strangeness: qi deviations, fallen-immortal corpses whose qi corrupts zones,
    sentient artifacts, talking beasts, fox spirits, jiangshi, ghosts with unfinished business,
    artisan-sect automatons.
- **Biomes** (each with its own 32-color palette): weeping jade caverns, fallen immortal ruins,
  misty bamboo forests, cursed marshes, salt deserts, river towns, frozen peaks, and more.

## 3. Gameplay Modes & World Structure
- **Unified protagonist / sect play.** Start as a lone cultivator (and found a sect later) or
  start directly in **Sect Focus** mode. Nothing is player-only: an entity is controlled
  because it has `DirectPlayerControl`; sect mode swaps control to `CommanderCursor` +
  `SettlementJobBoard` while disciples run `ColonistAI`.
- **Spatial grid:** 2D top-down tile maps with discrete transitions (stairs, secret-realm floors,
  adjacent zones).
- **Simulation bubble:**
  - *Foreground:* full turn-by-turn simulation of the active chunk.
  - *Background:* abstract ticks for off-screen sects, clans, NPC lives (marriages, births,
    breakthroughs, deaths), feuds, trade, beast tides, history.

## 4. Core Pillars

### 4.1 Cultivation
- **Qi** is a resource stored in the **dantian** and moved through **meridians** (modelled as
  body parts, so meridians can be damaged, blocked, severed or mutated).
- **Realms** (data-driven ladder in TOML). Planned in-game range:
  Mortal → Body Tempering → Qi Condensation → Foundation Establishment → Core Formation →
  Nascent Soul. Later realms exist as legends and endgame goals.
- **Cultivation methods** (manual items) set elemental affinity (Five Phases: wood, fire,
  earth, metal, water), growth rate and side-effects. Bad manuals exist and are tempting.
- **Breakthroughs** need saturated qi, insight and often resources (pills, a safe place,
  a protector). Failure risks **qi deviation**: injury, crippled meridians, or a mutation.
- **Enlightenment:** rare insight events (watching a waterfall, losing a duel, a master's
  riddle) that grant technique insight or breakthrough progress.
- **Heavenly tribulation:** major breakthroughs summon lightning trials, which are boss fights
  against the sky.

### 4.2 Martial Arts & Techniques
- Techniques are active abilities defined in TOML (qi cost, range, shape, element, effects),
  learned from manuals, masters, inheritance trials or enlightenment.
- Mastery levels per technique; stances; weapon arts (sword, saber, spear, fist, hidden weapons).
- Classic wuxia moves as systemic tools: acupoint strikes (paralyse), qinggong (leap/dash),
  internal-force palms (knockback), sword qi (ranged), poison arts.

### 4.3 Physiques, Bloodlines & Deviations (mutations)
- **Physiques** (innate, often inherited): e.g. Nine-Yin Body, Iron Bone Constitution.
- **Bloodlines**: rare ancestral traits passed to children (fox-spirit blood, dragon-vein).
- **Deviations**: Qud-style mutations from qi accidents, tainted zones or forbidden arts —
  some useful (third arm, bronze skin), some cursed, many both.
- **Visual pragmatism:** sprite overlays/tints when art exists; **always** an explicit HUD /
  inspect badge fallback so gameplay never waits on art.

### 4.4 Alchemy, Talismans & Forging
- Gather spirit herbs and beast cores; refine **pills** (healing, qi recovery, breakthrough aids,
  poisons); paint **talismans**; forge and refine **artifacts** that can grow sentient.
- Recipes are TOML; quality and failure are systemic (furnace, fire control, element match).

### 4.5 People & Relationships (deep)
Every named NPC is a person, not a quest dispenser.
- **Identity:** generated name, age, appearance, cultivation, sect/clan, personality traits
  (e.g. proud, gentle, vengeful, greedy, loyal), values (righteous ↔ demonic, ambition,
  tradition), likes/dislikes, goals.
- **Memory & opinion:** NPCs remember what you (and others) did. Opinion is a sum of
  **reasons with decay** ("saved my life +40", "humiliated me in public −30", "shares my love
  of poetry +10"), always inspectable so relationships are legible.
- **Relationship types:** acquaintance, friend, rival, **sworn sibling** (oath ceremony),
  **master / disciple**, lover, spouse, enemy, **nemesis**.
- **Debts and grudges:** debts of gratitude must be repaid; **blood feuds** propagate to family
  and sect. Kill someone's master and their disciples may hunt you for years.
- **Face & reputation:** per sect, clan and region; gossip spreads through the background sim.
- **Interactions:** talk, ask about (people, places, rumours), gift, spar, train together,
  insult, threaten, recruit, propose an oath, confess, duel to the death.

### 4.6 Romance
- Attraction from compatibility (traits, values, shared history, cultivation path).
- Courtship through actions: gifts that match tastes, shared adventures, saving each other,
  festivals. Jealousy, rivals in love, heartbreak and betrayal are possible.
- Escalation: confession → partners → marriage ceremony. High-intimacy couples can learn
  **dual-cultivation** techniques.
- Player preferences are configurable (any pairing; romance can be toggled off).

### 4.7 Family & Lineage
- Marriage, pregnancy and children; children inherit appearance, physique, bloodline,
  talent and some traits from both parents (with mutation chance).
- Time passes: children grow up, can be trained, take your techniques, choose paths.
- **Family tree** UI, clan name and reputation, heirlooms, ancestral hall.
- **Succession:** in persistent mode, when you die you can continue as your heir or a disciple —
  inheriting the world, the family's wealth, and the family's enemies.
- **Generational stories:** grudges and alliances carry across generations.

### 4.8 Sects (colony mode)
- Found a sect: choose a site, build halls, set rules and a sect manual.
- Recruit disciples (relationships matter: loyalty, rivalries, romances inside the sect).
- Jobs: cultivate, farm spirit herbs, refine pills, forge, guard, teach, hunt.
- Sect politics: elders, succession, betrayals, tournaments, wars with other sects.

### 4.9 The Jianghu (background world)
- Sects, clans, bandit fortresses, demonic cults and courts with goals, resources and grudges.
- Living NPCs off-screen: they cultivate, marry, have children, break through, die.
- World events: **secret realms** opening, sect tournaments, beast tides, plagues, wars.
- History log and legends: your deeds (and failures) become stories NPCs tell.

### 4.10 Fun Hooks (what makes stories happen)
Secret realms and inheritance trials · tournaments · revenge arcs · arrogant young masters ·
treasure scrambles · wandering masters who test you · enlightenment moments · heavenly
tribulation · sworn-sibling oaths · forbidden techniques with a price · ghosts asking favours ·
playing your own grandchild who avenges you.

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
  weight-to-value ratio, liquid type).
- Relationship legibility: inspecting a person shows *why* they feel what they feel.

## 8. Tech Stack & Modding
- Rust Cargo workspace: `bevy_ecs` 0.20 headless `sim_core` + `bevy` 0.20 client.
- Drop-in mods: `mods/<mod_name>/*.toml` (+ optional `.png` sprites) register new content at
  startup without recompiling.
- Current content tables: `item`, `creature`, `material`, `biome`, `body_plan`, `mutation`.
  Planned: `realm`, `cultivation_method`, `technique`, `recipe`, `trait`, `relationship_rule`,
  `name_pool`, `faction`, `event`.

## 9. Locked Engine Commitments
- `sim_core` is headless and deterministic (`ChaCha8Rng` from `WorldSeed`, ordered collections).
- All tunable content lives in TOML, loaded through the same loader mods use.
- Pure ECS composition; priority-ordered events; nothing hardcoded as player-only.
- Two-tier ticking (active chunk vs. background world).
- 32-color biome palettes; sprite modifiers always have a UI badge fallback.
