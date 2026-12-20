# Milestone Roadmap

Status legend: `[x]` done · `[~]` in progress · `[ ]` not started

**Theme:** cultivation / wuxia → xianxia, *Caves of Qud*-level weird, original Chinese-inspired
world: a Mortal Realm with a long cultivation ladder, then ascension to a chain of immortal worlds
ruled (contestedly) by the Heavenly Court (see [DESIGN_SPEC.md](DESIGN_SPEC.md)).
**Direction:** adventurer first; people, romance and family next; deep cultivation and crafts;
the jianghu and sects; then ascension and the Immortal Realm.
**Art:** small agent-generated pixel art, palette-indexed to each biome's 32 colors; glyphs are
the guaranteed fallback.

## M0 — Foundations ✅
- [x] Cargo workspace: `crates/sim_core` (headless `bevy_ecs`), `crates/client` (`bevy`), `mods/core/`
- [x] Data-driven mod loader (`mods/<mod>/*.toml`, `core` first, others alphabetical, later mods override by id)
- [x] Deterministic RNG (`WorldSeed` → `ChaCha8Rng` streams), `BTreeMap` registries
- [x] Seeded rooms-and-corridors generator; energy-based turns; priority-ordered events; message log
- [x] Hostile AI, travel, palette-constrained client, keyboard + right-click menus

## M1 — Playable Secret Realm Run (adventurer vertical slice) ✅ ready to playtest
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
- [x] Sprite modifier hooks (overlay / tint / hide-layer) with HUD badge fallback (lands with M4 deviations)

### M1.5 Qi & cultivation core ✅
- [x] Qi pool; `realm` ladder in TOML (Mortal → Body Tempering → Qi Condensation → Foundation Establishment)
- [x] Derived stats recomputed from creature + realm bonuses + mutations
- [x] Meditation (auto-continues, interrupted by enemies): fills qi, then progress; heals slowly
- [x] Breakthroughs with success chance; failure = qi deviation (wound, halved progress, mutation that can grow body parts)
- [x] Cultivation methods from manuals (`cultivation_method` TOML), Five-Phase element, realm caps
- [x] Techniques (`technique` TOML): strike, bolt, heal, leap; 4 starters; learned from scrolls
- [x] Qi gathering and heaven-opening pills; kills grant insight
- [x] Client: cultivation HUD line, `m` meditate, `v` cultivation menu, 1-9 techniques with aiming, right-click entries
- [x] Meridians as body parts: 12 primary meridians + Ren/Du vessels + the lower dantian are internal body parts with a condition (open / blocked / damaged / severed); max qi scales with open meridians; techniques flow through a named meridian (blocked = costlier, damaged = unusable); qi deviations tear meridians; meditation clears blocks; meridian-mending pills heal (pulled forward from M4)

### M1.6 Item instances & cultivation ladder depth ✅
Done *before* save/load so the save format is built around them from day one.
- [x] Item instances carry their own state: grade + sub-grade, quality, durability, refinement level
- [x] `grade` / `quality` TOML tables (stat multipliers, realm needed to wield fully, name colors)
- [x] Durability: wear on hits (weapon and armor), breaking, repair kits; grade/quality in names, inventory and inspect
- [x] Loot rolls quality and sub-grade; starting gear uses the standard quality
- [x] Realm **stages** (layers / Early-Peak) with per-stage progress, auto-advance and stage bonuses
- [x] Realm **tiers**: full mortal ladder to Tribulation Transcendence, immortal ladder to Immortal Monarch

### M1.7 Save / load & replay ✅
- [x] Full-state JSON snapshots keyed by stable ids (never raw `Entity` bits), incl. item instances and cultivation
- [x] Exact RNG state saved; a loaded game continues identically to the original (tested over 60 turns)
- [x] Seed + command log replay; replay-equality tests (also across save/load)
- [x] Client: F2 save, F3 load, Esc system menu, `--load`; `--permadeath` deletes the save on death (default: checkpoint)

### M1.8 Secret realm floors & guardian ✅
- [x] 3-floor realms (`floors` per biome); stairs down/up (`>` / `<`, right-click); arrive on the matching stairs
- [x] Per-floor persistence: floors you leave are snapshotted (save format) and restored exactly
- [x] Depth scaling: `min_depth` on spawns and loot, `depth_extra_creatures` per floor
- [x] Guardians on the last floor (Weeping Corpse King, Mad Sword Spirit); killing one conquers the realm
- [x] Death and victory screens with a run summary (stage, deepest floor, turns, kills); saves carry every floor

### M1.9 Automation / anti-grind ✅
- [x] Auto-Explore (`o`): nearest frontier first; stops for enemies in sight, low HP, newly found stairs, or when done
- [x] Auto-Collect rules (`auto_collect` TOML: categories, value-per-weight, min quality, liquid types); in-game toggles (`p`); saved with the game

### M1.10 Stabilization & balance ✅
- [x] Turn loop can't spin: `AdvanceOutcome::NoController`, bounded `advance_until_input`, auto-mode turns that spend no time end the mode, stalled meditation / exploration stop
- [x] Replays record auto-collect changes; `state_hash` covers the whole save (RNG streams, floors, explored map)
- [x] Stairs move the actor that took them; auto-travel / meditation / explore work for any entity (not just the player)
- [x] Floor generation uses the floor's own RNG stream for creature gear; guardians carry a saved `RealmGuardian` marker
- [x] `[rules]` TOML table for global tuning numbers; per-realm meditation HP regen; content validation for NaN weights, qi-less meditation, single-room multi-floor realms
- [x] Balance pass: harmful qi deviations, non-lethal breakthrough backlash, rounded progress, guardian/jiangshi retune, better auto-collect defaults. Balance bot (`cargo run -p sim_core --example balance_probe --release -- 80`) clears ~45% of realms
- [x] Client: keyboard menu selection (arrows + Enter), scrolling menus sized to their labels, inventory paging, mouse-only parity (Inventory / Cultivation / System entries, clickable end screens), permadeath-aware death text, cached HUD and sprite rebuilds, palette-colored startup

## G — Godot front-end (migration from Bevy) ✅
- [x] `godot_bridge` GDExtension exposing `sim_core` as `XianluSim` (new game, actions, tiles, visibility, entities, palette, HUD, log)
- [x] First playable Godot scene (`godot/xianlu/main.tscn`): map, sprites, HUD, message log, keyboard movement, click-to-walk, stairs, explore, meditate, headless screenshot check
- [x] Palette recoloring of sprites (32-color biome palettes) in a shader
- [x] Context menus, inventory, look mode, targeting, cultivation menu
- [x] Profile screen with portraits; social actions (talk, give, ask, insult, recruit)
- [x] Save/load, end screens, settings; packaging + CI export of the Godot build
- [x] Retire the Bevy client once at parity

## M2 — People & Relationships ✅
- [x] Perception-filtered message log: only events the player can see, or sense with spiritual sense (`sense_radius` per realm), are reported
- [x] Foundations: `StableId` → entity index (component hooks), directed social graph keyed by stable ids (memories with reasons that fade, reciprocal bonds), saved with the game; people remember who attacked them; save-completeness test (every component survives save/load); bandits now have personal names
- [x] Character profile screen (`f`, or right-click any creature → "Profile of …") with a **detailed pixel-art portrait** (32×32 layered faces, `portraits.toml`, dedicated 32-color portrait palette), identity, cultivation, gear, deviation badges, and relationships with reasons
- [x] Portrait generator: unique faces for every person from part layers (sex/age-aware parts, skin/hair/eye/cloth ramps, grey hair with age); deviation overlays (ghost sight, withered flesh, bronze skin, cracked meridians); preview sheet via `cargo run -p sprite_tool`
- [x] A starting river village (settlement biome above the realm, village map generator, timber/grass sprites) with named villagers (villager, elder, herbalist, blacksmith): generated names, ages, portraits; neutral AI near home; turn hostile if attacked; bumping never attacks them
- [x] Talk (mood-aware `dialogue.toml` lines with {player}/{realm}/{village}) and Give gifts (opinion by value); both feed the social graph
- [x] Personality traits (`traits.toml`: 13 traits affecting chats, gifts, insults, recruiting, temper) and spirit roots (`spirit_roots.toml`: none / pseudo / quad / triple / dual / variant / heavenly, scaling cultivation speed)
- [x] Personality traits, likes/dislikes (`personality_trait` TOML)
- [x] Memory + opinion system: reasons with decay, fully inspectable (profile screen)
- [x] Interaction menu: talk, ask about the realm, gift, insult, recruit
- [x] Interaction menu: spar, train, threaten, dismiss companion
- [x] Relationship types: friend, rival, sworn sibling (oath), master/disciple, enemy, nemesis
- [x] Debts of gratitude and grudges; feuds spread to family and sect
- [x] Face / reputation per faction; gossip
- [x] Companions who follow, fight and travel between floors with you
- [x] Daily routines (work, sleep, gather)

## M3 — Romance & Family ✅
- [x] Attraction and compatibility; courtship actions; jealousy and rivals in love
- [x] Confession → partners → marriage ceremony; dual-cultivation technique unlock
- [x] Children: inheritance of appearance (portrait features), physique, spirit root, bloodline, talent, traits
- [x] Time passing / time skip; aging and **lifespan by realm**; raising and training children
- [x] Family tree UI; clan name, reputation, heirlooms, ancestral hall
- [x] Succession on death (play as heir); generational grudges
- [x] Player romance preferences and opt-out

## M4 — Cultivation Depth: Bodies, Roots & Daos ✅
- [x] Spirit roots (`spirit_root` TOML): element affinity, speed, mutated roots; inherited
- [x] Physiques and bloodlines (inherited); deviations from qi accidents and tainted zones
- [x] Limb injury, severing, crippling, prosthetics; combat wounds to meridians (meridian anatomy landed in M1.5)
- [x] Paths: qi, body, soul (divine sense) cultivation
- [x] Dao comprehension (`dao` TOML) and technique mastery levels / evolutions
- [x] Heart demons; enlightenment events; heavenly tribulation boss (scales with power and karma)
- [x] Five-Phase element interactions; tile materials (fire, water, poison mist)

## M5 — Cultivation Crafts & Treasures ✅
- [x] Alchemy: herbs, beast cores, furnaces, fire control, pill grade/quality, pill toxicity, special flames
- [x] Forging / artifact refining: materials → grade, skill → quality; refinement +1…+9
- [x] Enchantments & inscriptions (`enchantment` TOML), socketed spirit stones / beast cores
- [x] Binding (blood refinement); storage pouches and rings; graded spirit stones as currency
- [x] Talismans; formations / arrays (spirit-gathering, defensive, trap, teleport)
- [x] Spirit fields & herb farming; spirit beast taming and contracts; puppetry
- [x] Artifact spirits: awakened treasures as characters in the relationship system

## M6 — The Jianghu (Mortal Realm overworld & background world) ✅
- [x] Overworld map + zones; towns, sects, bandit fortresses, ruins
- [x] Factions with goals, resources, grudges (`faction` TOML)
- [x] Background sim: NPC lives (cultivate, marry, have children, die), feuds, trade, beast tides
- [x] World events: secret realms opening, tournaments, wars, things falling from the heavens
- [x] History log and legends

## M7 — Sect Mode (colony) ✅
- [x] `CommanderCursor` + `SettlementJobBoard`; disciples run `ColonistAI`
- [x] Found a sect (from protagonist play) or start in Sect Focus mode
- [x] Jobs: cultivate, farm herbs, refine pills, forge, talismans, formations, guard, teach
- [x] Sect politics: elders, loyalty, betrayal, succession; sect wars

## M8 — Ascension & the Immortal Realm ✅
- [x] Full mortal ladder to Tribulation Transcendence; ascension tribulation
- [x] Multiple worlds (`world` TOML): each with biomes, palettes, factions, qi rules, cultivation realms
- [x] Immortal-tier cultivation ladder
- [x] Multi-world background simulation with different time flow; links to the Mortal Realm left behind
- [x] The Heavenly Court: ministries and offices (`office` TOML), ranks by merit, patronage, exams
- [x] Heavenly politics: Court factions, rival powers, edicts, purges, celestial wars
- [x] Ascended ancestors and descendants across worlds

## M9 — Modding Polish ✅
- [x] Mod manifest (`mod.toml`) with load order / dependencies
- [x] In-game validation report for broken mod files
- [x] Modding guide in `docs/`

## M10 — Title Screen, Character Creation, Controls, Settings & Optimization ✅
- [x] Title screen (`Continue`, `New Journey`, `Sect Mode`, `Controls`, `Settings`, `Mod Report`, `Quit`)
- [x] Deterministic `CharacterSpec`, 6 starting backgrounds, and live 32×32 portrait preview
- [x] Persisted Settings (`user://settings.cfg`) + categorized Controls Reference modal (`F1` / `?`)
- [x] Single-row Quick-Action HUD Toolbar (`Controls (?)` button), map creature health bars, hover tile summary, scrollable modals
- [x] Sparse `EntitySave` serialization, eliminated hot-path `ContentRegistry::clone()`, camera frustum culling, UI label pooling

---

## V2 Deepening & Expansion Roadmap (Godot 4.8)

### V2.1 — Storage Slimming, Fast Dev Workflow, Wallet, Animated Auto-Explore, Icon & Procedural Synth SFX
- [x] Storage & build footprint slimming: `godot` `default-features = false` + `lazy-function-tables`, `opt-level = "s"` release DLL, unified single-binary `sim_core` test harness, `package.ps1 -Fast` / `-PruneTarget` & release export template detection
- [x] Auto-collected `Wallet` component (`copper_cash`, Low/Mid/High `spirit_stone`, `immortal_spirit_jade` absorbed at `0` weight / `0` turn cost; integrated into HUD, Inventory pouch readout, crafting/refining/socketing, Sect treasury, and on-demand physical withdrawal)
- [x] Sped-up animated Auto-Explore & Auto-Travel (`advance_interactive` single-turn stepping in Godot with camera tracking, instant interrupt on hazards/input, and deterministic `ReplayCommand::StartAuto`/`AutoSteps`/`CancelAuto`)
- [x] Custom 32-color pixel-art game icon (`art/icon_32.txt` → `icon.png` + `icon.ico`, wired into `project.godot`, `package.ps1`, and shortcut)
- [x] Zero-bloat Procedural Synth SFX (`AudioCue` queue in `frontend` → Godot `sfx.gd` synthesizing `AudioStreamWAV` tones in memory on `Settings` SFX Volume bus; `sim_core` stays 100% audio-free)
- [x] Modular Godot `.tscn` UI scenes & typed `serde_json` view-model bridge (incremental alongside `V2.2`)

### V2.2 — Elin-Style Multi-Tab Status Window, NpcKnowledge Fog, Skills, Aimed Strikes & Limb Regrowth
- [x] 6-tab visual *Elin*-style `StatusWindow` (`Overview`, `Body & Meridians`, `Cultivation & Karma`, `Skills & Arts`, `Gear & Pouch`, `Bonds & Clan`) with visual gauges for HP, Qi, Stage Progress, Pill Toxicity, Heart Demon, Karma, Dao mastery, and awakened Skill XP bars
- [x] Multi-vector Progressive NPC Knowledge (`NpcKnowledge` bitmask + Divine Sense): strangers hide Realm/HP (when stronger), Spirit Root, Physique, Traits, Meridians, Techniques/Skills, Gear/Wallet, and Bonds as `???` until unlocked via Soul Divine Sense (passive superiority or risky active `Action::Probe`), combat/sparring, trust tiers, info-brokers, or appraisal
- [x] Foundational Skills (`Dual Wielding` overcoming heavy untrained main/off-hand penalties, plus `One-Armed Balance`, `Iron-Fist`, `Heavy Impact`, `Hundred-Poison Stomach`, `Drunken Sway`, `Thunder-Tempered Marrow`, `Breath-Veiling Stealth`, `Keen Divine Vigilance`, `Unyielding Scar-Body`, `Furnace Tamer`, `Silver-Tongued Appraisal`, and `Corpse & Organ Butchery`) and jealous Artifact Spirit off-hand interference
- [x] Aimed Limb & Dantian Strikes (`Arm`, `Legs`, `Head`, `Dantian`), destructible interior wall knockback slams, two-handed weapon & pre-Core-Formation movement-technique limb restrictions, and Core-Formation+ flesh/meridian regrowth (`jade_lotus_rebirth_pill`)

### V2.3 — Hard/Long ACS-Lite Cultivation, Branching Techniques, Karma & Major-Realm Tribulations
- [x] Slow, earned cultivation (~15–30 in-game years to Immortal): wild spirit veins, weather & buildable Five-Element gathering arrays, split Qi vs Dao Comprehension / Mental-State bottlenecks, rebalanced multi-month/year Seclusion, spar/train cooldowns, pill resistance, opposing-element penalties, and permanent **Golden Core Quality Grades (Grade 9 → Grade 1)**
- [x] Branching Dao Technique mastery (`0 → 50 → 200 → 600 → 1,500` combat-weighted XP) with live XP bars and player choice of 1 of 2–3 specialized evolutions at Peak/Dao mastery
- [x] Good Karma vs Bad Karma interlocks: Virtuous Karma (Golden Merit tribulation shields, Heavenly Court merit & office favor, orthodox trust, auspicious encounters) vs Demonic Karma (Scarlet Karma Thunder, orthodox bounties, Censorate purges, demonic manuals & blood-relic scaling)
- [x] Major-Realm Heavenly Tribulations (Core Formation upward, incl. live Ascension): defer promotion until surviving storm; realm-scaled homing elemental lightning, Heart-Demon Inner Clone waves, Scarlet Karma waves, lightning-rod arrays / sacrificial treasures, and **Weaponized Tribulation Surfing** (luring foes into sky-lightning radius)

### V2.4 — Expanded Personalities, Yandere Obsession Romance, Heart-Demon Oaths & Personal Apprentices
- [x] 30+ Personality traits & social masks, plus hidden `Obsession (0..100)` + `Concealment` romantic tracks (eerie dialogue bleed, map/overworld stalking, keepsake theft, rival sabotage/ambush, and secluded-formation kidnapping or ride-or-die partner resolution)
- [x] Binding Heart-Demon Oaths & Blood Contracts on conversations, surrenders, and trades with meridian/sky-thunder backlash and literal-wording loopholes
- [x] Personal Master-Apprentice Loop (recruit `1–3` personal disciples even as a lone Hermit) & incense-fed Ancestral Spirit Tablets where fallen elders linger as guardian advisors

### V2.5 — Full Organ Alchemy, Captivity/Prison Breaks, Auctions & Full Shadow of War Nemesis System
- [x] Full *Qud* × Xianxia Organ Alchemy: `Corpse` persistence on named people and extraction of Spirit Roots, Bloodline Essence, Golden Cores, and Nascent Souls from captives or fresh corpses to graft (stack-or-replace chimera roots), refine into Corpse Puppets, brew into forbidden marrow pills, or sell (heavy Bad Karma + traceable stolen-qi blood-feuds)
- [x] *Kenshi*-style Hybrid Captivity, Meridian-Sealing Chains, Stronghold Prison Breaks & Player Cages (Rank >= 1 / stronghold captures lock you in a playable prison cell with sealed meridians & confiscated gear; pick/smash/meditate/bribe/ransom to escape; shackle/ransom/interrogate/turn captives)
- [x] Full Jianghu Commerce & Live Black-Market Auctions: 3-day restocking shops, Sect Merit Exchange & donations, and live multi-round Black-Market Auctions for organs & contraband against named NPCs/Nemeses (with consigning, stalking winners, and post-auction masked robbery ambushes outside town)
- [x] Full *Shadow of War* Nemesis System: ranked **Faction Hierarchy Board** (F8) bridging active chunks and `WorldState`; rivals flee with escape talismans, adapt counter-elements (`-50%` resistance), pair with blood brothers for immediate vengeance ambushes, cheat death scarred & hardened, capture/imprison or drop trophies on defeat, train & duel off-screen, ambush tribulations/travel, betray if turned & mistreated (`the Oathbreaker`), and can be turned/humiliated/spared/shackled/puppeted

### V2.6 — Unified Skills, Dao Technique Creation, Sealing Arrays, Possession, Wacky Mishaps & Engine Cleanup
- [x] Unified `Skills` Overhaul (~26 core skills across Martial/Weapon Styles, Footwork, Inner Cultivation Habits & Jianghu Crafts + `SkillRegistry` procedural unique NPC signature skills): slow self-awakening (`45–120` actions with comprehension hints), **Fortuitous Encounters (*Qiyu*)** (storm epiphanies, ancient sword-scars, spirit wine, ancestral tablet dreams, 1-HP survival), and learning from NPCs via **Tuition**, **Friend/Lover/Master Bonds** (free & secret-sharing), **Extortion**, manuals, or **repeated combat observation with high Divine Sense**
- [x] Dao Comprehension & Player-Created Martial Arts / Cultivation Scriptures: `DaoComprehension` domain tracking; unlock custom Martial Strikes / Footwork / Counter Stances at Foundation Establishment+ and full Inner Cultivation Methods at Core Formation+; low understanding produces playable **flawed drafts** (*Qi Backlash on Miss*, *Meridian Strain*, *Heart-Demon Whisper*) revisable in later seclusions and transcribable onto **Jade-Slip Manuals** for disciples, heirs, auctions, or rival Nemesis theft
- [x] Full **Sealing Arrays (`FormationKind::SealingArray`)**: multi-tile containment & `MeridianSeal` Qi-suppression wards powered by Spirit Stones (or zero-upkeep on a Wild Spirit Vein), blocking movement & escape talismans/teleports; siphon prisoner Qi for arrays/furnaces (`-Karma`); power-depletion breakouts & sect rescue raids; pre-existing **Ancient Sealed Beings** in ruins
- [x] **Body Possession (*Duoshe*) & "Grandpa-in-a-Ring" Remnant Souls**: antique rings housing parasitic/mentor Nascent Souls (offering lost skills or 1-HP emergency aid while plotting Soul-Sea takeover if Dao heart falters) + player Nascent Soul ejection & body/puppet possession on physical death
- [x] **Sentient Escaping Pills & Wacky Qi-Deviation Mishaps**: Heaven/Immortal-grade pills summoning pill-thunder, sprouting legs, and fleeing the cauldron unless caught or sealed; botched-art / deviation mishaps (reversed meridians, passive sword-qi leaks slicing furniture during chat, sleepwalking inner demon hiding stashes or picking night fights)
- [x] **Engine Optimization & Monolith Cleanup**: wrap `ContentRegistry` internals in `Arc` (`O(1)` cloning across systems), add active-chunk spatial occupancy lookup (`SpatialIndex`), and split `2,000–3,000+` line monoliths (`frontend/src/ui/*`, `sim_core/src/content/*`) into focused submodules

### V2.7 — Multi-Region 80×50 Overworld, Constrained Procedural Worldgen, Freeform *Dongfu*, Feng Shui & Gate Challenges
- [x] Walkable/flyable `80×50` **Multi-Region 2D Overworld** (`ActiveMapLayer::Overworld`) rendered through `palette.gdshader` (clean palette-tinted tiles first; high-detail overworld sprites deferred to V2.9) with climate zones, sword-flight/mount terrain gating, roving caravans/war-parties/Nemeses, and seeded local skirmishes
- [x] Constrained Procedural Worldgen: deterministic elevation/moisture/climate/qi noise + data-driven `[[site_anchor]]` solver placing consistent major landmarks under min/max distance, terrain, and A* reachability constraints, plus Poisson-disc wild caves, tombs, herb valleys, spirit springs, fortuitous encounter sites & ancient sealed ruins
- [x] Full Freeform *Dongfu*, Territory Sim ("Build Anywhere") & **Feng Shui Geomancy**: dig/build caves, walls, halls, furnaces, herb plots, cages, and Sealing Arrays anywhere; faction land ownership, tax/eviction patrols, *Land Deeds*, and *Illusion-Array* hermit squatting; **Auspicious vs. Baleful Feng Shui** from room materials, layout & spirit veins (Heaven-pill luck vs. Yin ghost haunts); old player *Dongfu* persist as exploreable ruins for heirs
- [x] **Mountain-Gate 1v1 Honor Challenges (*Shanmen*), Playable Tournament Brackets & Exaggerated Teahouse Rumors**: gate-crash rival sects in legal 1v1 honor ladders without triggering murder wars, compete in tournament brackets, and trigger wildly distorted Jianghu teahouse rumors

### V2.8 — Playable Non-Human Species, Asymmetric Scenarios, Point-Buy Creator & Tutorial ✅
- [x] Five Playable Non-Human Species: *Spirit Beasts (Yao)* (YaoDan & *Huaxing* human transformation), *Sword & Treasure Spirits (Qi Ling)* (metal-devouring Blade Integrity, solo flying blade/bronze puppet or NPC Wielder symbiosis), *Ghosts & Awakened Jiangshi* (Yin/incense cultivation, door phasing, midday sun burn, corpse stitching), *Plant Spirits & Shrine Deities*, and *Sundered Bronze Automatons* (stone/core chest furnace & 4–6 arm multi-wield builds)
- [x] Deep 11-layer Portrait & Destiny Point-Buy Creator + "Unbound Sandbox" toggle; clean-slate *Lone Wanderer* vs. asymmetric region/history-rich human & non-human `[[scenario]]` TOML starts
- [x] Optional Starting Village + Cavern Tutorial (`TutorialState` ECS resource toggled on scenario selection): non-blocking village elder & floor-1 cavern quest chain

### V2.9 — Corrupt Heavenly Court Bureaucracy, Modular Godot UI & Final Detailed Overworld Sprites ✅
- [x] Corrupt Heavenly Bureaucracy powers for Court office-holders: rig lower-realm tribulations (bless mortal kin or orbital-smite Nemeses), edit karmic/bounty ledgers, and smuggle jade/scriptures down ancestral incense altars across `1:12–1:36` time-flow ratios while dodging `Imperial Censorate` audits (bribe, burn ledgers, frame rivals, defy `censorate_inquisitor` squads, or extort as a Rank-6 Censor) + optional `Newly Ascended Court Envoy` scenario
- [x] Modular Godot `.tscn` UI scenes (`MapViewport.tscn`, `HudModalLayer.tscn`, `TitleCharScreen.tscn`, `SettingsModal.tscn`) & typed `serde_json` view-model bridge polish
- [x] **Final Overworld & Landmark Pixel-Art Polish**: `24×24` pixel-art sprites for all 10 `80×50` overworld biomes (`ow_plains` through `ow_road`), 12 landmarks/sects/ruins/palaces/*Dongfu* estates, 3 roving war-party sprites, and zoom-aware landmark name banners

---

## V3 Visual Overhaul, Continental World, *Dwarf Fortress* History, Mortal Empire, Body/Demon Paths & 4-Plane Immortal Roadmap

### V3.1 — Pixel-Art First: `48×48` Map Sprites, `96×96` 18-Slot Portraits, Sleek Jade-Lacquer UI, 2.5D Autotiling, Paperdoll Gear, PersonaStats & Psychosis
- [x] Style-prototype sheet sign-off first (before-vs-after `48×48` characters, `2×2` `96×96` boss scale, 2.5D connected courtyard/river/combat VFX scene, Sleek Jade-Lacquer HUD & Character Studio UI, and `96×96` unique portraits shown to and approved by user)
- [x] Upgrade `sprite_tool` & map art pipeline from `24×24` to **`48×48` map sprites** and **`96×96` 18-layer portraits** (with independent Left/Right iris heterochromia, clan marks, scars, ears, blush, lashes, sclera/shine, and synced `48×48` map actor appearance) using 4-tone directional shading ramps and selective colored outlines ("sel-out") within `< 1 MB` total asset overhead
- [x] Y-sorted **Tall (`48×72`) and `2×2` (`96×96`) sprites** for Sect Pagodas, Empyrean Palaces, Ancestral Tablets, and major bosses (`corpse_king`, `elder_spirit_boar`, `fallen_star_monarch`, `astral_fiend`)
- [x] **16-Mask 2.5D Connected Autotiling** (continuous walls with 2.5D south masonry + floor cast shadows, seamless rivers/roads) and 4 seeded floor/grass texture variants
- [x] **Modular `48×48` Map Paperdoll Compositing**: render equipped weapons, robes/clothes (`cloth_ramp_<n>`), hats/veils/masks, severed-limb prosthetics, extra automaton arms, and active mounts right on map actors (preserving UI status-badge fallback)
- [x] **Sleek Floating Jade-Lacquer UI**: floating HUD leaving `85%+` open map, live `96×96` plaque portrait, mini-atlas, 8-slot hotbar, translucent tagged chronicle feed, hover target card, `192×192` Status modal portrait, and live-synced Character & Paperdoll Studio
- [x] **Idle Life, Realm Auras & Fast Combat VFX**: grounded drop-shadows, subtle breathing idles, Golden Core / Blood-Qi / Yin / Demonic realm auras, plus `<110 ms` non-blocking melee lunges, pixel slash/element arcs, hit-flashes, and floating damage popups
- [x] **`PersonaStats`, Double-Edged Beauty, Foundation+ Bone-Sculpting & `"Mad Daoist"` Psychosis**: 8-stat `PersonaStats` (`Beauty`, `Presence`, `Wit`, `Constitution`, `Willpower`, `Fortune`, `Hygiene`, `Sanity`), veil/mask mitigation (`silk_face_veil`, `porcelain_fox_mask`), `-60..-100` unmasked revulsion/vomiting/aggro & `Unmask & Horrify`, `+75..+100` mortal charm/obsession hazard, Foundation+ risky `Sculpt Bone Visage` (`jade_bone_sculpting_salve`), Immortal-Realm Beauty neutralization (+35 Sundering Dread), and `Sanity <= 35` Mad Daoist evasion + whisper logs

### V3.2 — Configurable Continental Overworld (`~220×140`), 6 Climate Provinces, Seamless Edge-Walking, Boats/Teleport Gates & World Atlas
- [x] Configurable world-gen continent size presets (`80×50` Compact, `220×140` Continental default, `300×180` Grand Continent) with bounded provincial highway A* so generation completes in `< 150 ms`
- [x] 6 distinct Climate Macro-Provinces (*Central Jade Plains*, *Western Salt Desert*, *Northern Frozen Peaks*, *Southern Miasma Rainforests & Marshes*, *Sundered Heavenfall Badlands & Volcanic Rifts*, *Eastern Dragon-Sea & Mist Archipelago*) with province-specific biomes, weather, herbs, and hazards
- [x] Seamless edge-to-edge local walking (stepping off East/West/North/South borders of `[x, y]` loads directly onto the matching edge of `[x+dx, y+dy]`), alongside `Tab` Overworld toggle
- [x] Deep non-civilization wilderness exploration: every random wilderness tile generates terrain-matched multi-floor unmapped caverns & micro-POIs with sparse dirty-delta persistence (`0 KB` save overhead for untouched wilderness tiles)
- [x] Mortal & cultivator overland traversal: river/sea Spirit-Skiffs, tameable overland mounts, and inter-province Teleport Arrays before Foundation Sword-Flight
- [x] Zoomable Full-Screen World Atlas (`M`) with toggleable map overlays (*Terrain*, *Faction Territory*, *Spirit-Vein Density*, *Historical Ruins & Rumors*) and click-anywhere A* auto-travel

### V3.3 — *Dwarf Fortress* Live World-History Weaver, Legends Encyclopedia, Causal Ruins & `ItemHistory` Provenance
- [x] Deterministic `streams::WORLD_HISTORY` pre-game simulation engine (`150 / 400 / 1,000` years across named Historical Eras) stepped incrementally for live preview during World Creation
- [x] Interactive World History Weaver UI in Character/World Creation: animated timeline & map preview showing sect rises, wars, calamities, dynasties, and fallen immortals year-by-year with `[Pause]`, `[Step]`, `[Fast-Forward]`, and `[Embark in This Era]`
- [x] Cross-linked **Legends Encyclopedia** (accessible pre-embark and in-game via `F7`): browsable *Eras & Timeline*, *Historical Figures & Clans*, *Wars & Calamities*, *Fallen Sects & Dynasties*, and *Famous Relics & Lost Manuals* (with active rumors)
- [x] Causal historical artifacts etched directly onto the playable map: razed sects become named multi-floor ruins containing the slain Patriarch's corpse/spirit tablet and lost manuals; historical "Grandpas-in-Rings" & Sealed Ancients originate from real recorded eras; ancient clashes leave **Sword-Scar Canyons** and **Thunder Craters**
- [x] `ItemHistory` provenance ledger component tracking creator, year forged, famous battles/kills, past owners, and theft/loss trails, plus Turn-1 NPC lineages and multi-generational blood feuds inherited from simulated history

### V3.4 — Living Sect Membership, Deep Inner-Sect Politics, 5 Sect Scenarios & Systemic Quest / Reputation Engine (`J`)
- [x] Unified NPC & Player Sect Membership career ladder (`Sweeper/Servant -> Outer -> Inner -> Core / Peak Master's Personal Disciple -> Hall/Peak Elder -> Young Sect Master Heir -> Patriarch`, plus defection & breakaway founding) unified with `SectState` (`F6`)
- [x] Deep Inner-Sect Politics & Peak Rivalry: competing Peaks/Halls (*Sword, Pill Cauldron, Formation, Beast Valley, Law-Enforcement, Shadow Intelligence*) contesting Spirit-Vein shares & budgets, **Council of Elders** votes on Doctrine/wars/succession (with bribery & blackmail), and **Patriarch Succession Coups** when leadership is weakened in seclusion
- [x] Inner-Sect Social Drama & Justice: Senior/Junior extortion & bullying, romantic rivalries & inter-sect political marriages, framing rivals before the **Law-Enforcement Hall** (Punishment Cliff, merit stripping, crippling, expulsion), 5-floor Scripture Pavilions, and **7-Year Recruitment Trials**
- [x] **5 New Sect Starting Scenarios**: *Bullied Sweeper with a Secret Ring*, *Favored Peak Master's Youngest Disciple*, *Demonic Survival-Pit Initiate*, *Undercover Rival-Sect Mole*, and *Last Survivor of a Ruined Worldgen Sect*
- [x] **4-Stream Systemic Quest & Reputation Engine (`QuestLog` / `J`)**: Sect Task Hall duties, Town/Guild Commission Boards, Personal NPC Vow Quests, and World Event Calls driving 6 Reputation Privilege Tiers (`Hated -> Suspicious -> Neutral -> Respected -> Revered -> Honorary Elder`)

### V3.5 — Mortal Emperor, Jade Imperial Palace Career, Imperial Dragon-Qi (*Longqi*) & Dynastic Succession Wars
- [x] Playable **Jade Imperial Capital** landmark & dual Imperial career ladders: **Civil / Scholarly Track** (*County/Provincial/Palace Exams -> Magistrate -> Governor -> Six Ministries -> Dragon-Guard Night-Watchman policing rogue cultivators -> Grand Chancellor*) and **Military Track** (*Border Soldier -> Golden-Scale Guard -> Frontier General -> Grand Marshal / Enfeoffed Duke*)
- [x] **Imperial Dragon-Qi (*Longqi*) & Army War-Formations**: the Capital's Dragon Vein & Imperial Jade Seal suppress hostile cultivator Qi inside Imperial cities, empower linked mortal soldier formations led by Generals, and bring heavy Heaven Karma against sects slaughtering royalty
- [x] **Imperial Court & Dynastic Intrigue**: rival **Imperial Princes** vying for succession, Eunuch cabals, Consort clans, sects meddling as **State Preceptors (*Guoshi*)**, peasant/warlord rebellions, and usurping the Mortal Dragon Throne to found a player Dynasty

### V3.6 — Rootless Body-Tempering Ascension (*Ti Xiu*), Pure Soul Sovereign & Playable Heart Demon (*Xinmo*)
- [x] Full **9-Realm Parallel Body-Tempering Ascension Path (*Ti Xiu*)**: *Sinew & Skin -> Bronze Bones -> Visceral Blood-Furnace -> Golden Jade Marrow -> Diamond Vajra Sovereign -> Undying Martial Saint*—usable with `0` Spirit Root (or shattered Dantian) all the way to punching through Ascension Thunder unshielded
- [x] Flesh-crucible training mechanics: **Blood-Vitality** pool fueled by giant beast-meat feasts, boiling Yao-blood baths, 500 kg Black-Iron weighted shackles, lava/glacier/gravity tempering, and high-tier Blood-Qi incineration countering poisons & *Duoshe* possession
- [x] **Path 3 — Pure Soul / Divine-Sense Sovereign**: astral night-projection spying, playable Illusion Domains, puppet legions, and multi-blade telekinesis
- [x] **Playable Heart Demon (*Xinmo*, Species #6) & Mind-Sea Inner Dungeon**: begin as a Parasitic Whisperer inside an NPC host exploiting `Obsession`, pill toxicity & broken oaths -> battle their **Natal Soul Avatar** inside a playable **Mind-Sea Arena** -> seize their body/rank/lineage while maintaining a **Social Masquerade** (Thunder & Body-Saint counters, Demon-Seed body-hopping, plus optional *"Continue as Your Victorious Heart Demon"* on Tribulation soul-loss; also lets normal cultivators enter and purge their own Mind-Sea)

### V3.7 — Rumor-Driven Jianghu Leaderboards (*Tianji Scrolls*), Epithets, Dual Masks, NPC-vs-NPC Coalitions & Grand Tournaments
- [x] 4 live continental rankings (**Peerless Masters Heaven Roll**, **Heavenly Pride Prodigy Roll / `Tianjiao Bang`**, **Scarlet Most-Wanted Bounty Roll**, **Divine Relics & Heavenly Flames Roll**) hidden behind `???` fog-of-war until uncovered via Teahouse gossip, seasonal *Tianji Pavilion* booklets, notice boards, interrogations, or firsthand encounters
- [x] Dynamic Epithets & Street Recognition earned from witnessed feats (bandits flee, face discounts, wandering frauds impersonating the player) and proactive duels from ranked *Tianjiao* rivals
- [x] **Masked Dual-Identities (*Thousand-Faces Skin Mask*)**, planting false rumors via *Tianji* brokers, **Shadow Pavilion** assassin contracts, autonomous **NPC-vs-NPC Nemesis wars / Crusade Coalitions**, and periodic **Continental Heavenly Pride Grand Tournaments**

### V3.8 — Dynamic Faction Territory Wars, Diplomacy, Supply Caravans & Playable Sect Mountain-Gate Sieges
- [x] Living continental territory borders (`WorldState`): factions capture, raid, raze, tax, and rebuild overworld towns, villages, and spirit mines over time
- [x] Faction diplomacy & political actions: formal alliances, non-aggression pacts, political marriage treaties, tribute levies, bounties, and intercepting or escorting overland supply caravans
- [x] Playable multi-wave **Sect Mountain-Gate Siege & Defense** battles: assault rival sect mountain gates or defend your *Dongfu*/Sect behind player-built Guardian, Trap, and Sealing Arrays

### V3.9 — Emergent Alchemy, Natal Treasures (*Benming Fabao*), Embodied Artifact Spirits, Memory Puppets, *Gu* Jars & Banquets
- [x] Emergent property-driven Alchemy combining herbs, cores, organs, and cauldron fire control—where overheating risks roof-shattering furnace explosions and toxic/hallucinogenic slag
- [x] Custom blade/armor quenching (spirit springs, Yao blood, tribulation lightning) and Dantian-nurtured **Natal Treasures (*Benming Fabao*)** scaling across realms alongside **Embodied Artifact Spirits** that project phantom avatars and can go rogue if masterless (at Dantian backlash risk if shattered)
- [x] **Memory-Keeping Corpse Puppets** retaining slain Nemeses' lifetime techniques & haunting memories, plus **Hundred-Venom *Gu* Jars**, Yao-beast hotpots, buried aged Spirit-Wines, alliance/poisoned Banquets, combat/soothing Zither music, and Feng Shui Dao Calligraphy scrolls

### V3.10 — Five-Phase Tile Chemistry, Acupoints (*Dianxue*), Leash Poisons, Physician Medicine, Combo/Bloodline Arts & Lifespan Entombment
- [x] Expanded Five-Phase tile chemistry: conductive lightning arcing across water/blood puddles, freeze/steam sight-blocking fog, ignited wine gourds, destructible collapsing cave pillars, and unburied corpses raising midnight *Jiangshi*
- [x] Wuxia pressure-point **Acupoint Strikes (*Dianxue*)** (mute spells, root legs, disarm, delayed internal rupture), 30-day antidote-leash control pills (`Three-Corpse Brain Pill`), and **Physician Diagnosis & Acupuncture** (curing elders' hidden curses/*Gu* or covertly planting flaws)
- [x] Multi-hit **Combo Chains**, AoE shapes & **Bloodline-Locked Clan Secret Arts** (`dao_creation.rs`), **Bloodline Purity (`1%->100%`) / Atavism & Dual-Physique Breeding** (`family.rs`), and *Five Decays* aging twilight with **Ancient Spirit-Ice Self-Entombment**

### V3.11 — Beast Ecology, Yao-King Beast Tides, Spirit-Herb Cross-Breeding, Heavenly Flames, Mounts & Wacky Phenomena / *Mijing* Scrambles
- [x] Dynamic beast population ecology & migrations across climate provinces culminating in regional **Yao-King Beast Tides**, hatchable/tameable evolving mounts & battle familiars, mutated Spirit-Field herb cross-breeding, and huntable sentient **Beast/Heavenly Flames**
- [x] Full-moon **Midnight Ghost Markets**, wandering **Mirage Cities**, *Caves of Qud*-style **Sundering Anomaly Zones** & timed **Heavenfall Star-Iron Meteors**
- [x] Age/realm-gated multi-rival **Secret-Realm (*Mijing*) Treasure Scrambles** where 10+ rival prodigies enter and backstab through 3-stage trials, plus **Hexagram Fate Divination** with *Tianji* lightning/lifespan backlash

### V3.12 — Full 4-Plane Immortal Overworlds, Living Celestial Ministry & Clan Politics, Peach Banquet / Rebellion & *Diyu* Underworld
- [x] Walkable/flyable **Overworld maps for all 4 Immortal Worlds** (*Jade Cloud Lower Heaven & Astral Frontier*, *Sundered Titan-Gravity Wastes*, *Eternal-Night Nether Heaven & Demon Sovereignty*, *Thirty-Third Empyrean Jade Court*) with distinct physical rules, biomes, and beasts
- [x] Living Celestial Ministry NPCs, Ancient Immortal Clans & Demon Kingdoms in `SocialGraph` + `NemesisBoard`, **Lower-World Faith/Incense Fiefdoms**, physical **Ascension Pool** spawns for `AscendedKin`/Nemeses, **Millennial Peach Banquets** (or Sun-Wukong heist rebellion), and usurping the **Celestial Emperor**
- [x] Configurable `1:12–1:60` cross-world time dilation (mortal descendants ascending to join or confront you) and **The Ghost Underworld (*Diyu*)** (Yellow Springs soul rescues from the Book of Life & Death & same-world Reincarnation with sealed past-life memories)

---

## V4 — Living Architecture, Regional Worlds, Furniture, Two-Stage Crafting & Itch.io Launch

### V4.1 — Tiered Large Playable Maps, Architectural Terrain Tiles, Window LOS, Swimming & Bathhouse Buffs
- [x] Scale local map dimensions (`104x68` villages & wilderness, `128x84` market cities & sects, `144x96` capitals & celestial citadels, `112x74` dungeons/ruins/secret realms) while preserving `36x26` Mind-Sea arenas and `<15 ms` generation
- [x] Extend `Tile` (`Window`, `PavedRoad`, `WoodFloor`, `JadeFloor`, `Bridge`, `CanalWater`, `SwiftRiver`, `HotSpring`) with lossless ASCII round-trip, GPU palette-indexed sprites, and closed-door opaque / open-window transparent line-of-sight
- [x] Add `SwimState` breath, downstream river sweep currents & drowning hazards for non-Qinggong/Foundation movers (`CanalWater` & `SwiftRiver`), dry water-skimming exemptions, and dry-path preference in AI/auto-travel
- [x] Add `BathhouseBuff` & `Tile::HotSpring` (`+20%` meditation/cultivation speed, `+12` effective Beauty, `+10` speed, `+25%` Body-Tempering gain, hygiene/Sanity restoration)

### V4.2 — 6 Regional Town Architectures, Unique Locations, Living Furniture & Underground Basements
- [x] Add `mods/core/furniture.toml` (`FurnitureDef` registry) + `PlacedFurniture` ECS component with `48x48` material-tinted (`mat_ramp_<material>`) sprites across 11 Crafting Workstations and 24 Living/Utility/Trapdoor furniture types
- [x] Generate 6 province-unique settlement layouts (*Jiangnan Canal Water-Town*, *Salt-Desert Oasis Souk*, *Frozen-Peak Hot-Spring Stronghold*, *Rainforest Stilt-Walk Village*, *Badlands Quarry Town*, *Dragon-Sea Harbor Port*) + harvestable regional wilderness groves/veins and pre-furnished interiors by `BuildingRole`
- [x] Add **Booby-Trapped Chests** (`PoisonNeedle`, `ThunderTalisman`, `NumbingMiasma`, `SoulAlarmBell`) with Inspect/Disarm/Rig mechanics, plus **Concealed Trapdoors & Persistent Underground Basements** (`WorldState.basements`)
- [x] Add *Elin / Qud* Town Sandbox ownership rules: public bench fees, **Town Furniture Tickets**, and stealth night theft / smashing vs. witnessed guard hostility, karma loss & bounties

### V4.3 — Two-Stage Material Harvesting, Refining & Material-Inherited Crafting
- [x] Expand `mods/core/materials.toml` (Pine, Bamboo, Ironwood, Sandstone, Limestone, Basalt, Iron, Bronze, Star-Iron, Spirit-Silk, Spirit-Jade, Frost-Jade) + harvestable `HarvestableNode` trees, bamboo, stone outcrops, ore veins & jade seams
- [x] Implement Two-Stage Recipes (`mods/core/recipes.toml` + `crafts.rs`): refine raw harvests into planks/blocks/ingots/bolts/slabs/dried herbs at basic stations, then craft furniture kits & gear at specialized workstations inheriting input `ItemMaterial` stats, durability, element & color tint

### V4.4 — Visual Feng Shui Room Overlay, Chronic Feng Shui Exposure, Room Roles & Architect Mode (`B`)
- [x] Extend `evaluate_feng_shui` with `RoomRole` detection (*Bedroom*, *Bathhouse*, *Smithy*, *AlchemyChamber*, *ScriptureLibrary*, *TeaParlor*, *Treasury*, etc.), furniture element harmony/clashes, and toggleable live **Feng Shui Room Overlay (`Shift+F`)** + `PanelKind::FengShuiInspector`
- [x] Implement `FengShuiExposure` chronic room-aura consequences: prolonged exposure/seclusion in Baleful or Clash rooms inflicts Heart-Demon spikes, meridian/organ injuries & lethal internal collapse; Supreme/Auspicious rooms grant passive Qi regen, recovery & comprehension buffs
- [x] Build `PanelKind::ArchitectBuild` (`B`) toolbar & Sect-disciple auto-haul blueprint queue (`lay_architect_floor`, `build_architect_wall`, `place_furniture_kit`, `move_or_pack_furniture`)

### V4.5 — Expanded Origins/Roots/Physiques, Custom Starting Family Designer, Live History Creation & NPC Daily Schedules
- [x] Expand `BACKGROUNDS`, `mods/core/scenarios.toml`, `spirit_roots.toml`, and `physiques.toml` with 8+ new origins, 10+ new Spirit Roots, and 10+ new Physiques/Bloodlines
- [x] Add **Family & Clan Designer** tab in Character Creation (`CustomFamilyMemberSpec` -> Turn-1 `SocialGraph` bonds, companions, homeland relatives, obsessive devotion & `SpiritTablet` ancestors) and enhance **World & History Generator** tab (auto-preview weave, `Reroll World`, `6. World & Towns` inspector)
- [x] Implement 4-phase **NPC Daily Schedules (`NpcSchedule`)**: artisans at benches by day, teahouse/bathhouse gatherings at dusk, sleeping in beds indoors at night (reduced night vision), and lantern-bearing night-watch patrols

### V4.6 — Verification, Itch.io Showcase Pack & 4 Metadata Promo Images
- [x] Verify all V1–V4 deterministic test suites (`cargo test --workspace`), strict `clippy -D warnings`, `scripts\package.ps1 -Itch` (`< 1 GB`), 6–8 `1280x800` live showcase screenshots, and all 4 itch.io Promo Images (`21:9` Wide Cover, Transparent Horizontal Logo, Square Favicon, `1200x630` Social Card)

---

## Completed — `v0.5.20` (The Grand Studios, Realms, Professions, Life Skills, 320-Sprite Revamp & World Forge Update)

- [x] **Phase 1 — UI Fixes, NPC Profession Badges & Market Stalls**: Tightened tutorial banner height & wrapping, fixed odd trailing card spanning on Sect Induction, and added overhead pixel-art NPC profession badges + proximity pills + minimap vendor markers + physical Market Stall Counters. *(Temporary `F12` Dev Sandbox removed cleanly prior to final `v0.5.20` publish.)*
- [x] **Phase 2 — Exponential Realm Curve, *Weiya* Suppression & Persona Growth**: Rebalanced `realms.toml` (`1.8×–2.4×` major realm leaps up to *Immortal Monarch* with natural Qi-armor), added *Weiya* aura stances & pierce trump cards (`weiya.rs`), and wired deed-based Persona stat growth.
- [x] **Phase 3 — Exclusive Rootless Body-God Limit-Break & Shattered-Dantian Fork**: Locked the 9-realm **Unbound Body-God** ladder to `no_root` or abandoned shattered-dantian cultivators at Body Tempering 9th Layer, added Zero-Qi Fist martial arts (`Star-Plucking Suplex`, `Indestructible Vajra Bell`), Limit-Break Ceremony popup, and mid-run Dantian Reconstruction fork.
- [x] **Phase 4 — `Lv.100` Skills, Playable Trials, Monks/Beggars & Multi-Tile Worlds**: Rebalanced `MAX_SKILL_LEVEL = 100` with 8 stackable XP boosters and 12 Life/Gathering skills (`38` total), added Orthodox 3-Gate Spar & Unorthodox Blood-Pit trials, Golden Bell Monastery (*Fomen*) & Nine-Knot Beggars' Sect (*Gaibang*), multi-tile expanding sects, gated proportional Imperial Capitals, villager retaliation, `420×260` Mythic Continent, and `1★–9★` refreshing dungeons.
- [x] **Phase 5 — Stall Trade Cart/Haggle, Dialogue & 10 Consolidated Studios**: Added `trade_studio_ui.gd` (cart + haggle + 3-round Auctions, responsive on `800×360`), `dialogue_studio_ui.gd` (mood-reactive topics & quick chips), `studio_hub_ui.gd` (consolidated Quests/Sect/Jianghu/World/System hubs), `ui/studios_phase5.rs`, quickbar auto-prune/unpin, and tactical skill-range ground highlights.
- [x] **Phase 6 & 6.5 — 12-Chapter Tutorial Academy & Full 320-Sprite Pixel-Art Revamp**: Added `Ch. 7–12` Advanced Masterclasses (zero reward, tabbed academy) and revamped all **320** pixel-art sprites including rebuilt *Bronze Puppet* v2, 26 transparent-corner overworld landmarks, and 10 opaque terrain tiles.
- [x] **Phase 7 — 5-Stage Character Creation & World Forge Wizard**: Built `destiny.rs` (strict `5`-pt budget, 22 Boons, 22 Flaws, `Roll Random Fate`, `Randomize All`), 27 scenarios, Clan Family fate tiers, 3 World Density sliders (`60%–220%`), Custom Sect Architect (`ProtectedAnchor` vs. `OrganicHistory`), vibrant province atlas colors, and modular `char_wizard_ui.gd`.
- [x] **Pre-Phase-8 Optimization & Modularization**: Added `item_quickbar_json`, O(1) `player_hud_summary`, revision-gated HUD/portrait/minimap/layout/panel caches, pre-filtered `world_atlas_data_impl`, embedded-core sprite dedup + quantize cache, and split `cultivation/`, `sim/`, `commerce/`, `three_paths_scroll_ui.gd`, and `ceremony_scene_popup_ui.gd` (`324/324` tests, `0` clippy warnings).
- [x] **Post-Release `v0.5.20` Polish — Playable Quest-Based Sect Trials, Dev Sandbox Removal, Stationary Tutorial NPCs & Roving Sprite Revamp**: Added `sect_trials.rs` (Examiners, Town Envoy Recruiters & Trial Invitation Writs, 5 physical courtyard/street trial quests with live gold objective pulse, prodigy direct **Inner Disciple** promotion, World Forge Custom Sect support, and `ReplayCommand` determinism), removed `dev_sandbox.rs` / `dev_sandbox_ui.gd` / `F12`, froze all tutorial NPCs & sparring puppets across `Ch. 1–12`, revamped **Ch. 5 & Ch. 9** tutorials, and redrew `ow_bandit_raiders.png` (*Black Wind Scouting Pack*), `ow_sect_patrol.png`, `ow_nemesis_hunter.png`, plus 7 trial prop/item PNGs.
- [x] **Phase 8 — Version Bump, Docs, Showcase Screenshots & `v0.5.20` 4-Platform Release**: Bumped `Cargo.toml`, `save.rs`, `export_presets.cfg` (`version/code=520`), `multiplatform-release.yml`, `package.ps1`, `publish_itch.ps1`, `title_char_ui.gd`, and in-game `v0.5.20 (Latest)` patch notes; updated `CHANGELOG.md`, `ITCH_DEVLOG_LATEST.md`, `DISCORD_CHANGELOG_v0_5_20.md`, `ROADMAP_PUBLIC.md`, `PLAYING.md`, `ITCH_README.txt`, and `DEV_FEATURE_ENCYCLOPEDIA.md`.

## Completed — `v0.5.12` (PC Zoom Window Mode Fix, Idempotent Draggable Header Icons & World Atlas `1x` Fit)
- [x] **PC Map Zoom / Window Mode Sync (`main.gd`, `settings_ui.gd`, `project.godot`)**: Decoupled `DisplayServer.window_set_mode` from `_apply_settings`, synced live OS Maximize/Fullscreen state (ignoring minimized), embedded `OptionButton` subwindows, preserved `window_mode` across *Reset All Settings*, and added `F11` / `Alt+Enter` fullscreen toggle on desktop.
- [x] **Idempotent `⠿` Drag Headers & World Atlas `1x` Scaling (`ui_theme.gd`, `atlas_compendium_ui.gd`, `status_modal_ui.gd`, `save_manager_ui.gd`, `settings_ui.gd`, `title_char_ui.gd`)**: Added `strip_drag_grip()` / `with_drag_grip()` helpers and switched World Atlas tab/zoom refreshes to `_world_atlas_base_title` so clicking buttons never stacks extra `⠿` icons; scaled `world_atlas_tex` cleanly at `1x` on both `80x50` and `220x140` worlds; removed children immediately before `queue_free()` in dynamic rebuild loops; and bumped Android `version/code` to `512` + all release suffixes to `v0512`.

## Completed — `v0.5.11` (Save Manager, Cross-Version Saves, Draggable Windows, Tutorial Fix, Scalable Technique Bar & 5-Tab Settings)

- [x] **Multi-Slot Save Manager, Cross-Version Save Compatibility & Permanent Android Update Signing**:
  - Added `#[serde(default)]` + forgiving optional deserializers + `MIN_COMPATIBLE_SAVE_VERSION = 1..SAVE_VERSION`, `game_version` (`v0.5.11`), `slot_label`, `locked`, `saved_unix_sec`, `SaveSummary`, and resilient biome/map/entity/content migration fallback in `crates/sim_core/src/save.rs` with new deterministic compatibility unit tests in `crates/sim_core/tests/suite/save.rs`.
  - Added independent Region-Travel **Autosave (`autosave.json`)** (leaving Tutorial Academy runs isolated), locked-slot protection in `crates/frontend/src/game.rs` & `input.rs`, full multi-slot Save Manager bridge APIs (`list_saves`, `save_to_slot`, `duplicate_save_slot`, `set_save_slot_locked`, `delete_save_slot`, `load_save_slot`, `export_save_slot_json`) in `crates/godot_bridge/src/lib.rs`, Main Menu **`Load & Manage Saves`** button, draggable in-game/title **Save Manager** modal showing `[v0.5.11]` / `[Legacy <=v0.5.10]` version badges, unified persistent `user://saves/` + legacy portable save migration across all platforms, and permanent Android keystore signing in `.github/workflows/multiplatform-release.yml` so future APK updates preserve mobile saves.
- [x] **Tutorial Academy Fix, Scalable Technique Bar & Solo-Dev Docs / Dev's Thoughts**:
  - Fixed `title_char_ui.gd` Tutorial Academy right-pane lesson details framing, wrapping, and defensive method fallback (`tutorial_chapters_json_for`), added **Technique & Action Bar Scale (`70%–160%`)** slider in Settings + compact `- / 100% / +` controls in the expanded `☰ Menus` drawer across Desktop & Mobile, audited all docs to solo-developer `"I"` voice, expanded Roadmap/Action Items with **Inventory Revamp, Spatial Storage Rings (*Chuwu Jie*) & *Elin*-Style Life Skills**, and added `docs/ITCH_DEVLOG_DEVS_THOUGHTS.md`.
- [x] **Universal Cross-Platform Window Dragging (`mouse` + `touch`) & Non-Overlapping Default Positions**:
  - Updated `crates/frontend` (`WindowSlot::ActionMenu / Crafting / ContextPopup`, separate Left-Middle default spot for Crafting `r` completely clear of the top Academy Tutorial Banner, Right-Middle default for Inventory `i`, Center for Cultivation/System/Architect `v`/`F9`, plus `set_window_position` & `MenuVm` `kind`/`title` serialization) and `godot/xianlu/status_modal_ui.gd` (filtering `DEVICE_ID_EMULATION`, full `InputEventScreenTouch`/`InputEventScreenDrag` + `move_to_front()`, taller `30px` touch grip bars, staggered modal defaults, movable HUD cards, persistent saved window offsets, and 1-click Reset).
- [x] **Readable Patch Notes, Separate Mobile D-Pad Size Slider & 5-Tab Expanded Settings**:
  - Fixed dark-on-dark Patch Notes text in `status_modal_ui.gd` (`ui_highlight` / `ui_text` biome roles + `--screen=changelog`), rebuilt `settings_ui.gd` into 5 wrapping category tabs (*Display*, *Touch & D-Pad*, *Windows & HUD*, *Gameplay & Audio*, *Mods & Saves*) with dedicated **Virtual D-Pad Size (`60%–160%`)**, D-Pad Opacity (`35%–100%`), Left/Right-Handed swap, Long-Press delay (`200–600 ms`), Touch Haptics, HUD Opacity, Chronicle Log height, Mini-Atlas toggle, Map Tile Grid, Combat Flash toggle, Auto-Explore pause rules (spotted harvestables / neutral NPCs), Turbo speed, Tutorial/Settings resets, and updated `v0.5.11` (`*-v0511`) versioning.

### Maintenance Reference — Version History & Rolling Back
- **Annotated Git Release Tags**: Every release commit (`v0.5.10`, `v0.5.11`, etc.) is marked with an annotated Git tag and builds permanent 4-platform archives on GitHub Releases when pushed with `git push origin main --tags`.
- **Reverting to an Older Version**:
  - Inspect or run an exact older release cleanly in a temporary branch: `git checkout -b inspect-v0511 v0.5.11`
  - Safely undo newer commits on `main` without erasing history: `git revert <bad_commit_sha>`
  - Hard-restore a branch to an earlier verified tag: `git reset --hard v0.5.11`

## Completed — `v0.5.10` (Tutorial Academy, Searchable Compendium, Multi-Platform & Android Touch HUD)

### Title-Screen 6-Chapter Tutorial Academy, Live Example Chambers & Dao Compendium
- [x] **Title-Screen `[ Tutorials ]` 6-Chapter Academy**: Add a top-level Tutorials button on the Title Screen opening a 6-chapter lesson selector playable in any order with persistent completion checkmarks, plus an option at the end of Chapter 1 to seamlessly continue that character into a full sandbox world (*Ch. 1 Mortal Survival & Tactical Combat*; *Ch. 2 Qi Cultivation, Meridians & Tribulations*; *Ch. 3 Foraging, Tools, Two-Stage Crafting & Cauldron Alchemy*; *Ch. 4 Dongfu Building, Architect Mode & Feng Shui*; *Ch. 5 Living Jianghu, Sects, Social Bonds & World Atlas*; *Ch. 6 Alternate Dao Paths: Ti Xiu, Pure Soul & Playable Xinmo*)
- [x] **Side-by-Side Live Example Chambers**: Build hands-on comparison rooms with a Mentor NPC demonstrating working vs. failing setups side-by-side (e.g., inspecting a *Supreme Grotto-Heaven* room next to a clashing *Baleful Yin Lair* under `Shift+F` and fixing the clash hands-on; stabilizing an overheating alchemy cauldron beside a steady flame)
- [x] **Step-by-Step Objective Banner & Visual Tile/HUD Pulse**: Pair the non-blocking tutorial objective tracker with an animated visual pulse/arrow highlighting the exact map tile, resource node, NPC, or HUD toolbar button needed for the active step
- [x] **Searchable Dao Compendium (`?` Encyclopedia Tab) & Safe Practice Toggle**: Add an in-game searchable Dao Compendium cross-linked with worked examples from every tutorial chapter, plus an optional *Safe Practice* toggle inside tutorials providing auto-heal / instant step retry on cauldron blasts, river drowning, or failed tribulations

### Native Multi-Platform Releases & Android Touch HUD (Browser Target Retired)
- [x] **Embedded Core Mods, `user://` Sandbox Saves, JSON Save Backup & CI Matrix**: Compile-time embedded `mods/core` fallback (`28` TOMLs + `207` PNG sprites) with optional external user-mod overlay, cross-platform `user://saves/quicksave.json` persistence with Clipboard/File Save JSON Export & Import, multi-target `xianlu.gdextension` + `export_presets.cfg`, and automated GitHub Actions build matrix (`.github/workflows/multiplatform-release.yml`) for **Windows `x86_64`**, **Linux / Steam Deck `x86_64`**, **macOS Universal (`.app`)**, and **Android `arm64`/`x86_64` APK** *(Browser/HTML5 retired so saves and `.toml` modding stay native & reliable)*
- [x] **Android / Mobile Landscape Hybrid Touch HUD, 100–200% UI Scale & External Android Modding**: Bottom-left **8-way Virtual D-Pad** (`Wait` center button + hold-to-repeat), contextual quick-action pills (`Talk`, `NPC ☰` / `Use`, `Get`, `Descend/Enter Area`, `Here ☰`, `Center`, `✕ Back`, `Log`), smart map taps (own-tile & adjacent NPC/prop menu opening + configurable **Safe 2-Tap Confirm** / Single-Step / Auto-Walk / D-Pad-Only modes), `350 ms` long-press & 2-finger tap Right-Click, 1-finger camera pan, 2-finger pinch-to-zoom (`0.45x–2.50x`), **100%–200% Overall UI Scale slider** + scrollable phone-landscape layouts (`~800×360`), **Hide Keybinds** toggle, collapsible `☰ Menus` bottom-right drawer, Android `user://mods` + `Android/data/com.nubyll.xianlu/files/mods` sync + Settings `.toml` File/Clipboard Mod Importer, and `CHANGELOG.md` / `docs/ITCH_DEVLOG_LATEST.md` *(local USB ADB deployment & macOS Xcode iOS `.xcframework` export remain optional device-specific packaging tasks)*

---

## Freeform Upcoming Feature Guidelines (Flexible Order — Not Tied to Version Numbers)

> **Guideline Note**: The items below are **freeform feature ideas and engineering guidelines** rather than strict sequential versions or locked promises. Pull, combine, reorder, or drop items anytime based on playtesting & player feedback.

### Movable Multi-Window Desktop UI & Dedicated Interactive Workstation Screens
- [ ] **Draggable, Pinnable Multi-Window Chrome (`DraggableWindow`)**: Drag any gameplay window (Inventory, Status/Profile, Crafting Studio, Cultivation, Quest Journal, Trade/Bulletin Board, Alchemy/Fabao, Sect Hall, Architect Palette) by its Jade-Lacquer header bar with viewport clamping, click-to-focus z-ordering, **side-by-side multi-window pinning** (e.g., keeping Inventory open beside Crafting Studio or Merchant Trade), persistent window positions in `user://settings.cfg`, and `[Reset Window Positions]` in Settings
- [ ] **Dedicated Crafting & Refinement Studio Window (`r`)**: Replace the `1..9` selectable popup list with a Status-style split-pane graphical window featuring category tabs (*Tools & Gear*, *Two-Stage Materials*, *Furniture & Dongfu*, *Talismans & Inscription*, *Cooking & Brewing*), live **Nearby Workstation indicator** (*Anvil, Carpentry Bench, Kiln, Loom, Stove, Pill Cauldron*), filterable recipe list, material/ingot/plank slot selector with Five-Element & stat inheritance preview, and `[Craft x1]` / `[Craft Batch]` controls
- [ ] **Dedicated Cultivation, Meridians & Manuals Window (`v`)**: Graphical scripture & technique slot manager, Meridian acupoint chart, Custom Dao Art synthesis pane, seclusion controls, and Breakthrough/Tribulation readiness gauge
- [ ] **Dedicated Merchant Trade & Town/Tavern Bulletin Board Window**: Dual-pane Player Bag vs. Shop Stock trade ledger with reputation/*Tianji* face modifiers, plus a visual **Bulletin Board** view rendering pinned parchment bounties and jade commission slips
- [ ] **Dedicated Alchemy Cauldron & Five-Element Pill/Fabao Workstation (`Shift+N`)**: Multi-slot Five-Element reagent cauldron with flame temperature gauge, discovered synergy notebook, and *Benming Fabao* nurturing pane
- [ ] **Dedicated Dongfu Architect & Feng Shui Brush Palette (`F9`)**: Movable visual tile/wall/furniture brush palette with live room Feng Shui score & Five-Element balance readout instead of numbered popup menus

### Inventory Revamp, Spatial Storage Rings (*Chuwu Jie*) & *Elin*-Style Everyday Life Skills
- [ ] **Overhauled Graphical Inventory Window (`i`)**: Filter tabs (*Weapons, Armor, Pills, Manuals, Materials, Artifacts, Oddities*), search bar, sort controls, item lock toggles, value-to-weight badges, and clean side-by-side stat/equipment comparison
- [ ] **Spatial Storage Rings (*Chuwu Jie*) & Cosmos Pouches (*Qiankun Dai*)**: Weightless extradimensional container items scaled by **Cultivation Realm & Divine Sense**, nested sub-bag inspection, plus **lootable enemy Storage Rings** dropped by slain Elders, Nemeses, and Secret-Realm rivals
- [ ] **Specialized Auto-Sorting Sub-Containers**: Craftable/lootable **Herb Satchels**, **Alchemy Pill Gourds**, **Spirit-Beast Bags**, and **Sword Boxes** that automatically route & organize gathered materials, consumables, beast cores, and flying blades
- [ ] **Expanded *Elin*-Style Life, Craft & Wacky Skills**: Organic learn-by-living skills across **Cooking & Spirit-Cuisine**, **Fishing**, **Farming & Herb Gardening**, **Music / *Guqin* Performance**, **Pickpocketing**, **Relic Appraisal**, **Weightlifting / Carry Capacity**, **Faith / Shrine Offerings**, and **Sleep / Dream-Cultivation**

### In-World Quest Acquisition & Biaoju Mercenary Guild Career Path
- [ ] **Pure Quest Journal & Contract Ledger (`j` — Zero Thin-Air Quests)**: Stop pre-seeding thin-air `Available` quests in `QuestLog::default()`; pressing `j` opens a pure tracker/journal for active contracts, personal vows, rumor leads, province hints, faction reputation, and Mercenary Tally progression (`Vi-keys` movement remains an opt-in Settings toggle)
- [ ] **Physical In-World Quest Discovery Only**: Quests and contracts are acquired exclusively in-world by inspecting **Town/Guild Bulletin Boards (`bulletin_board`)**, buying tea/wine or speaking with **Tavern & Teahouse Brokers** for rumors and discreet jobs, choosing **"Ask about work or local troubles"** in NPC dialogue, or visiting **Sect Task Hall plaques/deacons** inside a sect compound
- [ ] **Ranked Mercenary Guild / Escort Bureau (*Biaoju* / *Yongbing*)**: Neutral non-sect career ladder with **Iron -> Bronze -> Silver -> Gold -> Jade -> Heaven-Rank Mercenary Tallies**, hazard pay, guild quartermaster access, and neutral war-contract standing
- [ ] **Live Escort, Wanted Bounty & Siege-Auxiliary Contracts**: Escort physical Overworld caravans/VIPs through bandit & beast ambushes, hunt Wanted cultivators (*Dead or Captured in Meridian Chains*), guard ruin/herb expeditions, or fight as paid **Siege Auxiliaries** in faction wars without sect lock-in
- [ ] **Hireable Mercenary Retainers & `"Biaoju Mercenary Escort"` Starting Origin**: Recruit paid mercenary squadmates/bodyguards at taverns for daily coin/spirit-stone upkeep, plus a new **`Biaoju Mercenary Escort`** Character Creation origin starting at a Market Town Escort Bureau with an Iron Tally, starter contract, and guild standing

### Dense Living Local Maps, Clustered Foraging, Harvesting Tools & Ambient Ecology
- [ ] **Clustered Biome Flora, Cave Veins & Seasonal Regrowth (45–80+ Nodes/Map)**: Populate settlements, wilderness parcels, and dungeon/cavern/forest realm floors (1+) with natural biome clusters—bamboo thickets with shoots, mulberry groves with spirit-silk cocoons, wild alchemy herb patches & mushroom rings, riverside lotus/reed/clay beds, and cavern walls lined with ore veins, jade seams & glowing quartz—with seasonal regrowth across `GameTime`
- [ ] **Bare-Hands Foraging + Crafted Harvesting Tools & Gathering Skills**: Allow Turn-1 bare-hands foraging of basic wood, stone, bamboo, and wild herbs, while crafted Lumber Axes, Mining Pickaxes, and Herb Sickles (paired with Foraging, Mining & Lumbering skill progression) double harvest speed & yield and unlock rare high-tier veins (`Star-Iron`, `Frost-Jade`, `Spirit-Jade` cores)
- [ ] **Ambient Wildlife & Hunting Ecology**: Spawn passive and skittish local critters (spirit-deer, wild boars, spirit-rabbits, canal koi, crane flocks, cave bats, dusk fireflies) that graze, flee, and drop beast meat (fueling *Ti Xiu* feasts), pelts, bones & alchemy reagents when hunted or trapped
- [ ] **Street, Courtyard & Roadside Micro-Life**: Populate towns, sects, and post roads with awning-shaded market stalls, town bulletin boards, wayside incense shrines (minor travel/karma blessings), sect courtyard wooden training dummies with actively sparring disciples, villagers tending spirit-rice paddies, and campfires visited by traveling peddlers and wandering physicians

### Regional Weather, Monsoon Currents, Cartography Scrolls & Provincial Customs
- [ ] **Procedural Regional Weather & Seasonal Monsoon Currents**: Tie `ClimateProvince` wind/humidity maps to `folding_spirit_skiff` sailing speeds across `EasternDragonSea` and sandstorm visibility penalties in `WesternSaltDesert`
- [ ] **Cartography Fog-Revealing Scrolls & Paid Mapmakers**: Let wandering Cartographers in Market Towns sell partial continental World Atlas charts covering specific provinces rather than revealing everything by foot alone
- [ ] **Provincial Customs, Toll Ferries & Smuggling Checkpoints**: Bridges and major Imperial highway border gates between neighboring provinces inspect demonic karma, contraband beasts, and wanted bounties unless bribed or bypassed on Spirit-Skiffs across wild waters

### Counterfeit Relics, Era-Stratified Ruin Archaeology & Multi-Peak Sect Architecture
- [ ] **Artifact Stele Rubbings & Counterfeit Relic Forging**: Let high-Inscription cultivators copy genuine `ItemHistory` lineages onto forged jade slips or counterfeit swords to bait greedy Auction bidders (with Scholar-appraisal checks!)
- [ ] **Archaeology & Era-Stratified Ruin Architects**: Distinct visual floor tilesets and guardian archetypes per historical Era (*Age of Dawning Meridians* stone tablets vs. *Crimson Lotus Schism* blood altars) inside `causal_ruin:` sites
- [ ] **Playable 7-Year Sect Tournament Brackets & Inner-Peak Physical Architecture**: Generate distinct architectural peak courtyards (Sword Peak cliffside sparring rings, Punishment Cliff solitude caves, 5-story Scripture Tower interior stairs) on Azure Cloud Peaks rather than a single flat compound

### Palace Jinshi Trivia, Dragon-Throne Chamber, Dynastic Decrees & Host-Cycle Xinmo
- [ ] **Palace Examination Trivia & Physical Dragon-Throne Room Map**: Turn Imperial Palace *Jinshi* exams into interactive poetry/law/stratagem choices affecting Eunuch vs. Six Ministries loyalty, and reserve a dedicated Throne Hall inner chamber floor inside `jade_imperial_capital`
- [ ] **Dynastic Mandate Decrees & Tax/Levies**: Let a player-Emperor issue realm-wide decrees taxing sects, drafting border armies across overland settlements, or stripping orthodox privileges via Imperial Censors
- [ ] **Playable NPC Host Day-Cycle & Inner-Voice Temptation Dialogue (*Xinmo*)**: Let a parasitic *Xinmo* watch their unwitting NPC host patrol sect halls during passive turns and choose contextual whispered temptations during conversations with the host's lovers and elders

### Environmental Crucibles, Printable Tianji Pamphlets & Face-Value Merchant Pricing
- [ ] **Environmental Crucible Tiles Inside Local Biomes**: Turn active volcano lava tiles, glacier chasms, and sword-gravity shrines inside overworld caverns directly into in-world *Ti Xiu* body-tempering spots with hazard tick feedback
- [ ] **Printable Seasonal *Tianji* Pamphlets & Interactive Broker Auctions**: Issue physical `tianji_jade_scroll` pamphlets into merchants' 3-day restocking tables that decrypt specific `???` slots on read, and let high-fame players pay *Tianji* brokers to erase masked aliases once exposed
- [ ] **Face-Value Merchant Pricing Hook**: Wire `tianji.merchant_face_discount_pct` and `merchant_face_surcharge` directly into `commerce::effective_price` for non-Neutral famed players while preserving 100% baseline fixed prices for deterministic tests

### Animated Atlas Caravans, Tactical Siege Choreography & Embodied Fabao / Wine Cellars
- [ ] **Animated Overworld Caravan Token Icons**: Draw marching camel/cart pixel tokens on the interactive World Atlas (`Shift+M`) showing active `SupplyCaravan` routes and ambush flashpoints in real time
- [ ] **Playable Siege Wall Breaches & Array Trigger Choreography**: Have individual `PlacedFormation` trap glyphs fire visible AoE bolts against approaching Wave 1–3 siege captains turn-by-turn inside the Sect entrance courtyard
- [ ] **Physical Artifact Spirit Companions & Multi-Stage Aged Wine Cellars**: Spawn an embodied `natal_fabao` entity onto local dungeon tiles as an orbiting companion sprite during `ProjectArtifactSpiritAvatar`, and increase `aged_spirit_wine` Qi potency dynamically with `GameTime` burial age

### Five-Element Cauldron Synergies, Steam-Fog FOV & Spirit-Ice Crisis Wakeups
- [ ] **Alchemy Cauldron Elemental Synergy Table**: Let multi-slot ingredient combinations (e.g., Wood herb + Water essence + Fire Beast Core) synthesize bespoke Five-Element custom pills with persistent recipe discovery notebooks
- [ ] **True-Sight Obstruction on `SteamFog` Tiles**: Hook `SurfaceKind::SteamFog` directly into `fov::compute_fov` opacity checks so billowing steam shields rogues from ranged Sword Qi locks in tight corridors
- [ ] **Live Heir Crisis Wakeup During Spirit-Ice Entombment**: Interrupt multi-decade `EntombInSpiritIce` hibernation automatically if an heir or Clan Spirit Tablet sends an ancestral blood-distress signal during a Sect Siege

### Local-Grid Yao-King Heralds, Atlas Divination Omen Pins & Ten-Hall Diyu Map
- [ ] **Visible Local-Grid Herald & Roaming Yao-King Arena**: Spawn a physical multi-tile Yao-King Herald mini-boss and roving beast packs onto the active local chunk whenever a province enters `beast_tide_active`
- [ ] **Hexagram Divination Omen Pinning on World Atlas**: Render predicted Heavenfall Meteor impact coordinates and Mirage City mist circles directly as pulsing glyph pins on `PanelKind::WorldAtlas`
- [ ] **Dedicated Ten-Hall *Diyu* Ghost Floor Map**: Turn `DescendYellowSpringsSoulRescue` into a navigable multi-room Underworld floor tileset (Naihe Bridge, Three-Lives Stone, Yama's Ledger Hall) with Ox-Head & Horse-Face Wardens and Hell-Judge dialogue

### Physical Yaochi Vault Heist, Past-Life Technique Unlocks & Cross-World Faith Decrees
- [ ] **Physical Yaochi Peach Orchard & Laoshan Pill Furnace Steal Encounter**: Let `StagePeachAndPillVaultHeist` transition into a stealth/rush raid map on `empyrean_court_capital` where players dodge Celestial Marshals while stuffing immortal peaches before alarm bells chime
- [ ] **Awakened Past-Life Technique Slot Unlocks on Reincarnation**: Automatically restore 1 lost signature Dao technique (`CustomArtsRegistry` / previous cycle spell) whenever `awakened_memory_pct` crosses `50%` and `100%` during Foundation/Golden Core breakthroughs
- [ ] **Cross-World Faith Decree Broadcasting**: Let a crowned Celestial Emperor toggle Lower-World Shrine taxation or Miracle Rain edicts that visibly change NPC goodwill across stored mortal settlements upon descending through the Astral Gate

### Multi-Stage Character Creation Wizard, Strict Destiny Economy & Karmic Flaws
- [ ] **6-Screen Step-by-Step Character & World Wizard**: Break monolithic character creation into dedicated progressive stages across desktop and mobile: *(1) Origin, Scenario & Species -> (2) Spirit Roots, Aptitudes & Innate Physique -> (3) Destiny Boons, Karmic Flaws & Dice-Roll Destinies -> (4) `48×48` Paperdoll & Portrait Studio -> (5) Family & Clan Designer -> (6) Pre-Embark World Forge & History Weaver*
- [ ] **Strict Destiny Point Cap by Default + Opt-In Cheat Toggle**: Enforce bounded Destiny Points by default and move `Unbound Sandbox` into a clearly marked **Cheat Mode** toggle (`OFF` by default) so builds require meaningful trade-offs
- [ ] **Karmic Flaws, Curses & Dice-Reroll Initial Destinies**: Add balanced starting flaws granting bonus Destiny Points (*Meridian Frost-Sickness*, *Shortened Lifespan*, *Missing Limb*, *Blood-Feud Nemesis*, *Heart-Demon Magnet*, *Yin-Poisoned Blood*, *Sect Debt*) alongside optional dice-rerolled Destiny cards
- [ ] **Categorized Live Derived-Stat & Aptitude Panel**: Display real-time categorized stat readouts tailored to *Xianlu* (*General & PersonaStats*, *Combat & Defense*, *Martial & Weapon Styles*, *Elemental Spirit Roots*, and *Jianghu Craft Specializations*)

### Pre-Embark *World Forge*: Custom Sects, Scheduled Eras & World-Density Sliders
- [ ] **Custom Sect Architect at Year 0 or Scheduled Intervals**: Let players design custom sects (name, alignment, home Climate Province, Peak specialty, founder patriarch, heirloom manual/relic) planted at **Year 0** or scheduled to rise in chosen historical years/intervals during `WorldHistoryLedger` simulation
- [ ] **Optional `'Survives Until Embark'` Toggle & Year-0 Custom Rivalries**: Let unprotected custom sects fall in history to spawn as exploreable **Causal Ruins** holding founder spirit tablets and manuals, and configure Year-0 blood-feuds, vassals, or alliances between custom/canon sects
- [ ] **Larger Continent Presets & Granular World-Density Sliders**: Add larger overworld continent presets plus independent setup sliders for **NPC Population & Street Crowd Density**, **Town/City & Sect Frequency**, **Ancient Ruin & Secret-Realm Frequency**, and **Wilderness Flora/Mineral Harvest Density**

### Stateful Branching Dialogue, Beggars' Sect (*Gaibang*) & Active Eavesdropping
- [ ] **Stateful Conversational Dialogue Window**: Multi-turn NPC conversations (quests/local troubles, rumors, sect politics, cultivation insights, backstory, trade/bribes, courtship) reactive to **Mood, Sanity, 33 Personality Traits, Favor, *Tianji* Fame, Beauty/Disguise, Time of Day, and hidden Yandere Obsession**
- [ ] **The Beggars' Sect (*Gaibang*) & 1–9 Knot Hemp Pouch (*Jiudai*) Career**: Playable beggars' brotherhood featuring **Street Begging** (alms, turf intel, karmic encounters with disguised Old Monsters), **Filthy-Rags Overlook Stealth** (proud elites ignore beggars), **Dog-Beating Staff (*Dagou Bangfa*)**, and **Drunken Dragon Palm**
- [ ] **Active Street Eavesdropping in Bustling Crowds**: Dedicated **Eavesdrop** mechanic in markets, teahouses, brothels, docks, and sect gates turning denser NPC populations into live intelligence for secret realms, coups, caravan routes, and blackmail dirt

### Expanded Handcrafted & Procedural Xianxia Lore & Authentic Terminology
- [ ] **Deeper Cosmology, Myths & Authentic Wuxia/Xianxia Lexicon**: Expand handcrafted ancient-war cosmology, Primordial Era myths, and founding sutras alongside richer procedural era/manual/relic naming, realm idioms, and chronicle prose inside the Dao Compendium & Legends Encyclopedia

### Deep Pre-Embark World Visualization, Updated Pixel Art & Wacky Cultivation Chaos
- [ ] **Province, Qi-Balance & Catastrophe Reroll Controls**: Tune Spiritual-Qi abundance vs. Mage-Bane drought eras, catastrophe & beast-tide frequency, and selectively reroll continents and history epochs before embarking
- [ ] **Updated Pixel Art, Biomes & Visual Polish**: Upgraded shaded `48×48` sprites across characters, spirit beasts, monsters, furniture, and relics; richer overworld continent landmarks & regional architectural tiles; animated weather/Qi surface FX; and expanded robe, mask, prosthetic & mutation paperdoll layers
- [ ] **Wacky Sentient Creations & Chaotic Dao Shenanigans**: Runaway Sovereign Alchemy Pills sprouting legs and fleeing cauldron lids; gossiping/jealous or rebellious Sword & Artifact Spirits; spatial Spirit Gourds & Painted Landscape Scrolls for sealing rivals; weird *Caves of Qud*-flavored Qi-deviation mutations & cursed/haunted prosthetics; rigging copper/jade lightning-rod arrays to redirect Heavenly Tribulations onto enemy sect gates; and Spirit-Beast fighting/racing dens + teahouse rumor betting + disguised wandering Old Monsters

## V0.5.12 — Split-Pane Studios, Keep-Open Inventory, Storage Rings, Skill Cap 999 & Balance ✅
- [x] **Keep-Open Inventory Drawer (`inventory_bar_ui.gd`, `storage_stacking.rs`, `ui/studios.rs`)**: Non-blocking right-side drawer (`Slim/Wide`), exact-variant stacking, Item Lock enforcement, gear deltas, tabs/sort, zero page truncation in classic snapshot too
- [x] **Spatial Storage Rings & Specialty Sub-Containers**: `cosmos_storage_ring`, `herb_satchel`, `jade_pill_gourd`, `spirit_beast_bag`, `sword_box`, Realm/Divine-Sense capacity scaling, Auto-Bag sorting, and lootable Elder rings on `RealmGuardian`s
- [x] **Split-Pane Crafting (`crafting_studio_ui.gd`) & Cultivation / 14-Meridian (`cultivation_studio_ui.gd`) Studios**: Live workstations, wrapped reqs, Five-Element material choices, batch `×1/×5/Max`, custom 14-meridian diagram, Tribulation gauge, chunked meditation (`meditate_chunk`), and `ScenePopupQueue` Breakthrough/Induction modals
- [x] **Split 3-Row Bottom-Right Bars, `Pick Up All`, Decoupled Context Pills, Resizable Chronicle, Toast & Floating Popups**: `Item Quickbar (Q1..Q4, Alt+1..4)`, separate `Technique Bar`, fixed `Action Strip`, persistent stacked loot window, `context_pill_scale_pct`, `↔/↕` Chronicle presets, Toast (`z_index=50`), floating map text, PC Zoom/Fullscreen & `⠿` drag-grip fixes
- [x] **`999` Exponential Skill Cap & 6 Soft-Launched Skills**: `Herbalism`, `Mining`, `Logging`, `Fishing`, `Cooking`, `Appraisal`, adjacent water fishing + new fish/broth recipes, denser harvestables + `Realm` dungeon nodes, dungeon refresh (`3d` clear / `7d` stale)
- [x] **Earned Sect Entrance Trials, Gated Breakaway Sects & Harder *Ti Xiu* / *Pure Soul***: In-person trials (`35c` Sweeper tribute or spar) + starter vestments, gated `DefectBreakaway`, catalyst/strain/cooldown gates on Body Tempering & Pure Soul Sovereign

### Planned Next — Multi-Tile Sects, Monastic Path, Tiered Dungeons & QoL
- [ ] **Multi-Tile Overworld Sects, Proportional Imperial Capitals & Mega-World Preset**: Sects expanding dynamically across multiple overworld tiles as power/disciples grow (Outer/Inner quarters, Elder Halls, Grand Medicine Halls); humongous Imperial Capitals scaling proportionally down on smaller worlds + new Mega-World preset
- [ ] **Monastic / Monk (*Fomen*) Tradition & Precepts**: Joinable Buddhist/monastic temples with Precept vows, karma/mercy tension, ring-scar ordination, Vajra body arts, and staff/palm scriptures
- [ ] **Tiered `1★–9★` Dungeons & Endgame Forbidden Grounds**: Wide difficulty spread from local beast lairs to brutal endgame Forbidden Grounds & ancient calamity vaults
- [ ] **Remaining Split-Pane Studios & *Elin* Life Skills**: Alchemy Cauldron, Merchant Trade Ledger, Visual Town Bulletin Boards, Dongfu Architect Palette, plus *Farming/Gardening, Guqin Music, Pickpocketing, Weightlifting, Shrine Faith, Dream-Cultivation*
- [ ] **Extra QoL**: Batch alchemy/disassembly presets, auto-loot filters, smarter companion tactics, and expanded environmental crucible feedback
