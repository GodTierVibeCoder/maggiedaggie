# Xianlu (仙路) — Public Development Roadmap

Welcome! This roadmap shows what is **playable in this Early Alpha build** and what major systemic updates are planned next. Follow progress or share ideas and bug reports in the **itch.io comments**!

---

## Playable Right Now (Alpha V2.9)

- **Corrupt Heavenly Court Bureaucracy, 24×24 Pixel-Art Overworld & Modular `.tscn` UI (New in V2.9)**:
  - **Corrupt Heavenly Court Bureaucracy & Imperial Censorate Audits (`]`)**: Ascended Court officials can rig lower-realm tribulations (bless clan heirs or orbital-smite mortal Nemeses), whitewash Jade Karmic Ledgers, fabricate bounties for Immortal Spirit Jade kickbacks, and smuggle jade or scriptures down Ancestral Incense Altars across `1:12–1:36` time-flow gaps—while managing `Corruption Evidence` and facing **Imperial Censorate** audits (bribe auditors, torch jade archives, frame rival officials, battle teleported Inquisitors, or advance to Rank-6 Censor to extort others). Start directly in Jade Cloud Lower Heaven via the **Newly Ascended Court Envoy** scenario or ascend organically from Mortal Peak.
  - **Complete 24×24 Pixel-Art Overworld & Landmark Banners (`Tab` / `>`)**: Every `80×50` terrain biome (`ow_plains`, bamboo forests, marshes, jade rivers, deep lakes, hills, cloud-piercing & snow peaks, spirit valleys, post roads), village, market town, *Shanmen* sect gate, stronghold, secret realm, procedural valley/vein/tomb/stele/ruin, Immortal palace, player *Dongfu* estate, and roving party renders in crisp palette-shaded `24×24` pixel art with toggleable landmark name banners.
  - **Modular Godot `.tscn` UI & Typed View-Model Bridge**: Split the Godot UI into clean `.tscn` scenes backed by typed `serde_json` view-models while keeping the release zip under `75 MB`.
- **Five Playable Non-Human Species, Scenarios, Point-Buy & Village Tutorial (V2.8)**:
  - **5 Playable Non-Human Species**: Cultivate as a **Spirit Beast (Yao)** (feral claw bonuses, beast-core digestion, *Huaxing* human transformation at Foundation+ or via mirage pills), **Sword & Treasure Spirit (Qi Ling)** (devour metallic weapons/ore for Blade Integrity, mortal/early Sword-Flight, and NPC Wielder symbiosis), **Yin Ghost / Awakened Jiangshi** (phase through 1-tile walls/barriers for 2 Qi, dodge midday sunlight under bamboo hats/shade, stitch corpses), **Plant Spirit / Shrine Deity** (root to photosynthesize & double nearby herb growth, weak to fire, nourished by poison mist), or **Sundered Bronze Automaton** (4-to-6 multi-arm slots, pill-poison immunity, Spirit-Stone chest furnace).
  - **Orthodox Veil Gating**: Entering orthodox villages, towns, or sects undisguised triggers a lookout warning followed by reputation penalties and guard hostility—unless veiled by *Huaxing*, a *Misty Aura-Veiling Cloak*, a *Bamboo Hat*, Illusion Veils, stealth/soul mastery, or a living human companion.
  - **9 Asymmetric `[[scenario]]` Starts, Destiny Point-Buy & 11-Layer Portrait Studio**: Pick from 9 scenarios sorted from *Easy* to *Unforgiving* (plus clean-slate *Lone Jianghu Wanderer*), balance roots/physiques/traits against Destiny Point budgets or toggle **Unbound Sandbox**, and customize every one of the **11 pixel-art portrait layers + 4 color ramps** live.
  - **Optional Guided Village & Cavern Tutorial**: Toggleable non-blocking 6-step quest banner (*Talk to Elder -> Meditate -> Floor 2 Cavern -> Combat/Technique -> Loot/Use Item -> Overworld*) with context-aware Willow Ford Elder hints and graduation keepsakes.
- **Live 80×50 Overworld, Sword-Flight & Constrained Worldgen (V2.7)**:
  - **Walkable & Flyable 80×50 Overworld (`Tab` / `>`)**: Step off a map edge or press `Tab` to traverse an interactive `80×50` regional map with Foundation+ Sword-Flight across high peaks and wide rivers, click-to-march, roving merchant caravans/patrols/bandits/Nemeses, and tactical road ambushes.
  - **Constrained Procedural Worldgen**: Data-driven `[[site_anchor]]` landmarks connected by A* Imperial Roads plus ~20 procedural caves, tombs, herb valleys, dragon veins, and ruins (half hidden until explored, sensed, or revealed by teahouse leads).
  - **Freeform *Dongfu* ("Build Anywhere") & Feng Shui Geomancy**: Excavate cave walls (`Dig Wall`), build walls, doorways, pill furnaces, anvils, spirit wells, meditation daises, and herb plots anywhere; acquire legal *Crimson Land Deeds* or cloak hermit abodes behind *Illusion Arrays* vs. faction land patrols; tune Five-Element room Feng Shui (*Supreme Grotto-Heaven* through *Baleful Yin Lair*, *Scorching Wood* furnace hazards) and pass ancestral estates to heirs.
  - **Mountain-Gate 1v1 Honor Challenges, 8-Fighter Tournaments & Teahouse Rumors**: Climb legal non-lethal 4-rung *Shanmen* sect honor ladders (with sore-loser masked elder ambushes), win 3-round tournament brackets, hear 3-tier distorted teahouse rumors revealing hidden sites, and confront swaggering `jianghu_impostor` frauds.
- **Title Screen, Character Creation & Settings**: Customize portrait, sex, age, origin story, Spirit Root, personality traits, innate Physique, Wanderer vs. Sect Founder start, and Checkpoint vs. Permadeath.
- **Tactical Turn-Based Exploration & Combat**:
  - 32-color biome palettes, pixel-art sprites & procedural synth SFX.
  - **Aimed Strikes & Limbs**: Target Arms, Legs, Head, or Lower Dantian; severe wounds cripple stats or sever limbs; smash foes through interior walls. Fit bronze/spirit-wood prosthetics or regrow limbs with high-grade rebirth elixirs.
  - **Skills & Branching Dao Arts**: Practical proficiencies plus combat-weighted Technique Mastery (`Initial -> Minor -> Major -> Perfect -> Dao`) with live XP gauges (`Skills & Arts` tab) and player-chosen branching Dao evolutions at Tier 4.
  - **6-Tab Status Window (`f`) & Aura Fog**: NPC stats, concealed motives (`33` personality traits with outer social masks), and secrets are masked behind Divine Sense / trust; earn trust, **Probe (`p`)**, or burn incense at a Spirit Tablet to pierce their veil.
- **Unified Skills, Dao Technique Creation, Sealing Arrays, Possession & Wacky Deviations**:
  - **26 Core Skills & Procedural NPC Signature Arts**: Slow, earned skill awakening (`45–90` uses with midpoint hints), **Fortuitous Encounters (*Qiyu*)** at ancient Sword-Scar Steles, storms, ancestral tablets, and 1-HP survival, plus learning unique styles from NPCs via tuition, Friend/Spouse/Master bonds, captive extortion, or high Divine Sense combat observation.
  - **Create Your Own Martial Arts & Cultivation Scriptures**: Found original Martial Strikes, Qi Projections, Footwork Leaps, Recovery guards (Foundation+), and Cultivation Scriptures (Core Formation+) scaled by Dao comprehension—including playable flawed drafts revisable later and transcribable onto **Jade-Slip Manuals**.
  - **Sealing Arrays, Ancient Sealed Beings, *Duoshe*, "Grandpa-in-a-Ring" & Sentient Pills**: Deploy Spirit-Stone powered Sealing Arrays to trap and suppress foes or siphon prisoner Qi; parley with Ancient Sealed Cultivators in ruins; commune with antique soul-housing rings (1-HP bailouts vs. Soul-Sea erosion duels); jump vessels via Nascent Soul *Duoshe* possession; snatch fleeing top-grade **Sentient Elixirs** and survive wacky Qi-deviation mishaps.
- **Organ Alchemy, Stronghold Prison Breaks, Auctions & Nemesis System**:
  - **Organ Alchemy & Corpse Puppets**: Named cultivators and major beasts leave persistent corpses; extract and graft Spirit Roots (forming Chimera Roots), Golden Cores, Bloodlines, or Nascent Souls, refine Corpse Puppets, or brew forbidden marrow elixirs.
  - **Hybrid Captivity & Prison Breaks**: Powerful Nemesis officers lock defeated captives inside playable Stronghold brig cells under `MeridianSeal` suppression (`Pick Lock`, `Smash Bars`, `Meditate` to erode seals, bribe, or ransom); shackle weakened enemies with Meridian-Sealing Chains to interrogate, turn, ransom, or harvest.
  - **3-Day Restocking Commerce, Sect Merit & Black-Market Auctions**: Merchants restock every 3 days, Sect Elders offer Merit exchanges, and **Black-Market Auctions** pit you against rival NPCs and Nemeses in multi-round bidding (with aura intimidation, contraband consignment, stalking winners, and post-auction ambushes).
  - **Full *Shadow of War* Hierarchy Board (`F8`)**: Ranked faction officers flee with escape talismans, adapt counter-elements, swear blood-brother vengeance ambushes, cheat death scarred, betray cruel masters as *the Oathbreaker*, and keep full feud histories across active chunks and saves.
- **Deep NPC Psychology, Oaths & Personal Lineage**:
  - **33 Personalities, Social Masks & Obsessive Romance**: Hidden `Obsession` + `Concealment` tracks with eerie mask-slipping dialogue, map & cross-floor stalking, keepsake theft, rival sabotage, crimson **Red-Thread Seclusion Array** traps, or **Ride-or-Die** battle devotion.
  - **Binding Heart-Demon Oaths**: Swear ceasefire parleys, surrender vows, 100%-par Blood Trade Pacts, and lifelong Fidelity vows—enforced by literal "own-hand" wording loopholes (environmental fire & tribulation lightning spare the swearer) and sky-thunder meridian backlash.
  - **Personal Master–Apprentice & Ancestral Spirit Tablets**: Mentor `1–3` personal inner disciples via **Impart Dao**, and consecrate incense-fed **Ancestral Spirit Tablets** whose remnant sword-qi guards nearby rooms and exposes veiled schemes.
- **Earned Cultivation, Golden Cores, Karma & Tribulations**:
  - Multi-year Mortal & Immortal progression arcs across wild **Dragon Spirit Veins**, deterministic daily Jianghu weather, buildable Five-Element gathering & **Lightning Rod Arrays**, pill tolerance, daily Spar/Train limits, **Grade 9 -> Grade 1 Golden Core Condensation**, and Dao/Heart-Demon bottlenecks.
  - **Virtuous vs. Demonic Karma Interlocks**: Virtuous cultivators earn Golden Merit tribulation shields and Court/orthodox favor; demonic cultivators unleash stronger forbidden arts, trigger Scarlet Karma Thunder & righteous Scarlet-Jade Bounties, and attract Censorate purges.
  - **Deferred Major-Realm Tribulations & Tribulation Surfing**: Surviving Core Formation+ sky-thunder waves (including Heart-Demon Inner Shadows, sacrificial ward jades, and luring nearby enemies into homing bolts for **Trespasser Wrath**) seals each realm breakthrough.
- **Alchemy, Relics & Living World**:
  - Item Grades/Qualities, Refinement `+1..+9`, Inscriptions, Gem/Core Socketing, Blood-Binding, and Artifact Spirits.
  - Auto-collected weightless Currency Pouch (copper cash through Immortal Spirit Jade) and **Village/Sect NPC Buy & Sell Trade**.
  - Romance, sworn oaths, marriage, children, heirlooms, and multi-generation clan succession (`t`), plus Sect Colony Mode (`F6`) and Heavenly Court Ascension (`]`).
- **Full Open Modding**: All content lives in `mods/core/*.toml` (see `MODDING.md`).

---

## Future Roadmap Notes

V2.0 through **V2.9** milestones are now complete! Future updates will focus on ongoing balance, community feedback, expanded mod examples, and deeper post-release Jianghu/Immortal stories—share your ideas and bug reports in the **itch.io comments**!
