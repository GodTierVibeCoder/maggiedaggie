# Milestone Roadmap

Status legend: `[x]` done · `[~]` in progress · `[ ]` not started

**Theme:** cultivation / wuxia → xianxia, *Caves of Qud*-level weird, original Chinese-inspired
world (see [DESIGN_SPEC.md](DESIGN_SPEC.md)).
**Direction:** adventurer first; people, romance and family next; sects (colony) after.
**Art:** small agent-generated pixel art, palette-indexed to each biome's 32 colors; glyphs are
the guaranteed fallback.

## M0 — Foundations ✅
- [x] Cargo workspace: `crates/sim_core` (headless `bevy_ecs`), `crates/client` (`bevy`), `mods/core/`
- [x] Data-driven mod loader (`mods/<mod>/*.toml`, `core` first, others alphabetical, later mods override by id)
- [x] Deterministic RNG (`WorldSeed` → `ChaCha8Rng` streams), `BTreeMap` registries
- [x] Seeded rooms-and-corridors generator; energy-based turns; priority-ordered events; message log
- [x] Hostile AI, travel, palette-constrained client, keyboard + right-click menus

## M1 — Playable Secret Realm Run (adventurer vertical slice)
**Exit criteria:** enter a 3-floor secret realm as a mortal, find loot and a cultivation manual,
reach Qi Condensation, use a technique, beat the realm guardian (or die and restart). Fun enough
to playtest.

### M1.1 Field of view & map memory ✅
- [x] Symmetric shadowcasting FOV, explored memory, fog of war in palette

### M1.2 Anatomy-lite, inventory, equipment, item use ✅
- [x] Body plans → equipment slots; pickup/drop/equip; weapons and armor in combat
- [x] Eating, drinking by charges, throwing with targeting

### M1.3 Theme reskin ✅
- [x] Design spec and roadmap rewritten for cultivation / wuxia
- [x] Base content reskinned: creatures, items, materials, biomes, mutations → physiques/deviations
- [x] Name generator (`name_pool` TOML): personal names, epithets, zone names

### M1.4 Pixel-art pipeline
- [x] Palette-indexed sprites: pixels snap to `reference` palette slots, painted with the active biome's colors
- [x] Mod sprite loading (`mods/<mod>/sprites/*.png`; key = file name, or `sprite = "key"`), glyph fallback
- [x] First sprite set (22): terrain for both biomes, stairs, wanderer, 4 creatures, 12 items
- [x] `sprite_tool`: text-grid pixel art (`art/sprites/*.txt`) → PNGs + per-biome preview sheets
- [x] `--screenshot <png>` client flag for automated visual checks
- [ ] Sprite modifier hooks (overlay / tint / hide-layer) with HUD badge fallback (lands with M4 deviations)

### M1.5 Qi & cultivation core ✅
- [x] Qi pool; `realm` ladder in TOML (Mortal → Body Tempering → Qi Condensation → Foundation Establishment)
- [x] Derived stats recomputed from creature + realm bonuses + mutations
- [x] Meditation (auto-continues, interrupted by enemies): fills qi, then progress; heals slowly
- [x] Breakthroughs with success chance; failure = qi deviation (wound, halved progress, mutation that can grow body parts)
- [x] Cultivation methods from manuals (`cultivation_method` TOML), Five-Phase element, realm caps
- [x] Techniques (`technique` TOML): strike, bolt, heal, leap; 4 starters; learned from scrolls
- [x] Qi gathering and heaven-opening pills; kills grant insight
- [x] Client: cultivation HUD line, `m` meditate, `v` cultivation menu, 1-9 techniques with aiming, right-click entries
- [ ] Meridians as body parts (injury / blocking) — with M4 anatomy depth

### M1.6 Save / load & replay
- [ ] Serialize full sim state (stable ids, not raw `Entity` bits)
- [ ] Seed + command log replay; replay-equality test
- [ ] Death mode toggle stub: permadeath vs checkpoint

### M1.7 Secret realm floors & guardian
- [ ] Stairs; per-floor persistence; depth-scaled spawns and loot
- [ ] Realm guardian on floor 3; victory and death screens; restart with new seed

### M1.8 Automation / anti-grind
- [ ] Auto-Explore (pauses on hostiles, hazards, POIs)
- [ ] Auto-Collect rules (category, weight-to-value ratio, liquid type)

## M2 — People & Relationships
- [ ] Character profile screen with a **detailed pixel-art portrait** (layered face parts in TOML, portrait palette)
- [ ] Portrait generator: unique faces for every NPC from part layers; deviation/injury overlays
- [ ] A starting river village with named NPCs (generated names, ages, appearances, traits)
- [ ] Personality traits, values, likes/dislikes (`trait` TOML)
- [ ] Memory + opinion system: reasons with decay, fully inspectable
- [ ] Interaction menu: talk, ask about, gift, spar, train, insult, threaten, recruit
- [ ] Relationship types: friend, rival, sworn sibling (oath), master/disciple, enemy, nemesis
- [ ] Debts of gratitude and grudges; feuds spread to family and sect
- [ ] Face / reputation per faction; gossip
- [ ] Neutral & friendly AI (daily routines, companions who follow and fight)

## M3 — Romance & Family
- [ ] Attraction and compatibility; courtship actions; jealousy and rivals in love
- [ ] Confession → partners → marriage ceremony; dual-cultivation technique unlock
- [ ] Children: inheritance of appearance (portrait features), physique, bloodline, talent, traits
- [ ] Time passing / time skip; aging; raising and training children
- [ ] Family tree UI; clan name, reputation, heirlooms, ancestral hall
- [ ] Succession on death (play as heir); generational grudges
- [ ] Player romance preferences and opt-out

## M4 — Physiques, Deviations, Alchemy
- [ ] Physiques and bloodlines (inherited); deviations (mutations) from qi accidents and tainted zones
- [ ] Limb and meridian injury, severing, crippling, prosthetics
- [ ] Alchemy (pills), talismans, artifact forging (`recipe` TOML)
- [ ] Five-Phase element interactions; tile materials (fire, water, poison mist)
- [ ] Enlightenment events; heavenly tribulation boss

## M5 — The Jianghu (overworld & background world)
- [ ] Overworld map + zones; towns, sects, bandit fortresses, ruins
- [ ] Factions with goals, resources, grudges (`faction` TOML)
- [ ] Background sim: NPC lives (cultivate, marry, have children, die), feuds, trade, beast tides
- [ ] World events: secret realms opening, tournaments, wars
- [ ] History log and legends

## M6 — Sect Mode (colony)
- [ ] `CommanderCursor` + `SettlementJobBoard`; disciples run `ColonistAI`
- [ ] Found a sect (from protagonist play) or start in Sect Focus mode
- [ ] Jobs: cultivate, farm herbs, refine pills, forge, guard, teach
- [ ] Sect politics: elders, loyalty, betrayal, succession; sect wars

## M7 — Modding Polish
- [ ] Mod manifest (`mod.toml`) with load order / dependencies
- [ ] In-game validation report for broken mod files
- [ ] Modding guide in `docs/`
