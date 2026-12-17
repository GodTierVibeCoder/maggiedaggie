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
