# Playing Xianlu (仙路)

## 1. Getting Started & Platforms

Launch the build for your platform:

- **Windows (`x86_64`):** double-click `xianlu.exe`
- **Linux / Steam Deck (`x86_64`):** run `./xianlu.x86_64`
- **macOS Desktop (Apple Silicon & Intel):** open `Xianlu.app`
- **Android:** install `xianlu-android-arm64-v0530.apk`

> **Apple note:** `xianlu-macos-universal-*.zip` (`Xianlu.app`) is strictly for macOS desktop computers. iPhones and iPads block direct `.app` installs from the Files app. Mobile play is currently on Android (`.apk`).

Your saves live in persistent cross-version `user://saves/` storage on every platform. Older desktop `saves/*.json` files migrate in automatically, and Android APK updates keep your saves intact. The window title shows the active build commit and timestamp.

## 2. Your First 10 Minutes

From the title screen (`仙 路 · XIANLU`), you have a few ways in:

- **Continue Journey:** jump straight back into your newest save.
- **Load & Manage Saves:** browse Quicksaves, Region-Travel Autosaves, and `[LOCKED]` protected backups with version tags, duplicate copies, or import/export JSON.
- **New Journey (Character Creation):** a 5-stage wizard covering **16 Upbringing Origins**, **32 Scenarios**, a **24-layer `96x96` pixel portrait editor**, a strict 5-point **Destiny Boons & Flaws** budget, **Clan Family fate tiers**, and **World Forge** (continent size up to `420x260`, density sliders, history playback, and custom Year-0 sects).
- **Found a Sect (Colony Mode):** pick a frontier spot directly on the overworld map and build a sect from scratch with a dedicated Sect Commander interface.
- **Tutorial Academy (20 Chapters, 4 Tracks x 5):**
  - *1. Foundations (Ch. 1-5)*: mortal survival & combat, Qi/Meridians/Breakthroughs, two-stage crafting & alchemy, Dongfu Estate & Feng Shui, and Divine Sense / World Atlas.
  - *2. World & Combat (Ch. 6-10)*: trade/split-storage/farming, Rainy Lantern Festival & Inn, Martial Stances & *Qinggong* vaulting, Five-Phase combat chemistry & Dianxue, and Ti Xiu / Pure Soul paths.
  - *3. Core & Jianghu (Ch. 11-15)*: Golden Core Crucible / *Biguan* / Torn Manuals, 5-Layer Custom Dao Forge, Ghost Market & Grand Velvet Auction Hall, Sect Entrance Trials, and Sect Commander / Treasury / Jianghu Almanac.
  - *4. Grandmaster (Ch. 16-20)*: Rootless Body-God & 3-Wing Jade Imperial Palace, Non-Human paths & parasitic Heart Demons (Xinmo), Heaven Court / Faith Decrees / Living Diyu, Crime / Captives / Companions, and Oaths / Forbidden Organ Alchemy / Honor Duels & Legacy.
  - Academy chapters track **Academy Mastery (`X / 20 Completed`)**, highlight a **Suggested Next** chapter, include **Safe Practice** protection, **Skip Step**, **Replay**, a directional off-screen edge beacon, pulsing gold button-level in-window spotlights (`TutorialGuideOverlay`), and a crisp docked objective strip when a studio window is open.
- **Smart Dao Tips:** during normal runs, brief non-blocking tips pop up across **22 contextual triggers** right when something new happens (your first curio, companion, captive, Qi mishap, oath/disciple, forbidden organ, runaway pill, high heart demon, nemesis sighting, secret realm, ascension, or crime heat). You can click **Read More (?)**, **Got It**, or **Disable Tips**, and toggle or reset them in **Settings -> Gameplay & Audio**.
- **Dao Compendium (`?` or `F1`):** a searchable **45-entry** mechanics guide across **9 tabs** (including **Mythos & Lore** and **Controls**). Every major studio also has a `?` button in its header that jumps straight to the matching entry.
- **Settings (5 Tabs):** Display & Performance FX (particles, weather overlays, water shimmer, lantern halo, shockwaves, animation density, and one-click `Low-Spec Performance Mode`), Touch & D-Pad, Windows & HUD, Gameplay & Audio (scrollable Master/Music/SFX volume sliders, mute toggles, Smart Dao Tips), and Mods & Saves (with dedicated Controls & Mod Manager studios).

## 3. Core Studios & Interfaces

- **Keep-Open Inventory & Unified Split-Pane Storage (`i`):** docked right-side drawer that stays open while you move and fight, with Slim/Wide widths, category tabs, sort cycling, exact-variant stacking, Item Locks, 11 equipment slots with set bonus tracking, procedural `[CURIO]` details, a unified Split-Pane Storage UI for pack / Storage Rings / world chests (`Take All`, `Deposit Matching`, chest coin controls, theft warnings), `Auto-Bag`, `Q1..Q4` quickbar pins, and a collapsible **Auto-Loot** filter bar (`Skip Junk`, `Curios`, `Auto-Bag`, value presets).
- **Cultivation Studio (`v` or `Shift+B`):** 5 tabs (*Qi & Meridians*, *Body / Ti Xiu*, *Soul & Mind-Sea*, *Scriptures & Arts* with the **5-Layer Custom Dao Forge** and Torn Manuals, and *Species & Kin* for non-human evolution and Heart Demon host control). Includes chunked training (`1 Turn / 1 Day / 7 Days / Until Bottleneck`), Nine-Grade Golden Core Crucible, *Biguan* seclusion, Ring-Soul mentor cards, Weiya aura stances, and Split-Seal breakthrough ceremonies.
- **Crafting & Refinement Studio (`r`):** live nearby workstation readout, automatic **craft-from-nearby-unlocked-chest** support, material affinity previews, recipe pinning, **Repeat x5**, safe **Salvage Junk** (skips equipped, locked, curio, set, unique, and refined items), batch crafting (`x1 / x5 / Max`), and `+1..+9` gear upgrades.
- **Physical Trade, Auctions & Ghost Market:** talk to merchants or inspect physical Market Stall Counters for a split-pane trade/haggle cart. In Market Towns and the Imperial Capital, step inside the **Grand Velvet Auction Hall** (an enterable `30x22` hall with VIP boxes, podium bidding, wine plying, and enforcers). After dusk, watch for the nocturnal **Shadow Broker** Ghost Market.
- **Dialogue, Bulletin Boards & Biaoju:** NPC conversations adapt to mood and offer quick-action chips (trade, learn skill, probe, sect trial, non-human secrets, or crimson Heart-Demon whispers). Contracts come from physical **Town Bulletin Boards**, **Sect Task Steles**, and **Biaoju Escort Desks** with tactical caravan-defense skirmishes.
- **World Atlas (`Tab` / `M`) & POI Finder (`Backspace`):** a 3-tier fog-of-intel Atlas (`Unknown -> Rumor -> Verified`) with terrain-hugging borders, animated caravan trails, siege clash arcs, wind-lane chevrons, monsoon/sandstorm ETA modifiers, pulsing amber omen pins (`Divine Omens`), crimson *Jinyiwei* warrant pins, paid province charts (`Buy Chart (65c)`), zoom LOD (`1x-4x`), layer chips, and route planning. Press `Backspace` to search and auto-walk to discovered NPCs, shops, stations, and stairs (read a Town Gate Signpost to unlock a peaceful settlement's directory).
- **Dao Compendium (`?` / `F1`) & Living Lore:** 9 tabs (`0..8`) with 45 searchable entries, including **`7. Mythos & Lore`** (8 handcrafted myths plus biased chronicle entries unlocked by reading physical **Ancient Era Steles**, **Shattered Sect Plaques**, and **Weathered Temple Murals**) and **`8. Controls`**.
- **Jianghu Studios:** **Tianji Scrolls & Jianghu Almanac (`L` / `Shift+L`)** (with standing & law ledger, lore counts, and interactive **Honor Duel / Lei-Tai / 3-Year Pact Duel Desk**), **Nemesis Pyramid & Captive Cells (`F8`)**, **Clan & Lineage Studio (`t`)** (Heart-Demon Oaths, Loophole Clauses, Dao Imparting & Ancestral Spirit Tablets), **Natal Fabao / Cauldron / Gu / Runaway Pills (`N`)**, and **Physician, Dianxue & Forbidden Organs (`Shift+P`)** (with live Five-Phase Field Chemistry & Weather reference, organ harvesting/grafting, and Corpse Thralls).
- **Sect Commander (`F6`) & World Studios:** govern disciples, stock the physical **Sect Treasury Coffer**, screen gate applicants for rival spies, set laws and stipends, send overworld squads, or **embody any living disciple** on foot until you return to Commander view. Also covers **Faction Wars (`Shift+W`)**, **Imperial Court & Jinshi Exam (`Shift+I`)** (with the physical **`38x24` 3-Wing Jade Imperial Palace**, Factional Triangle, organic Imperial Memorials, Palace Coups, and playable *Jinyiwei* warrants), **Beast Ecology & Divination (`Shift+E`)**, **Dongfu Architect & Estate Dashboard (`F9`)**, **Feng Shui Overlay (`Shift+F`)**, and **Chronicles (`F7`)**.
- **Heaven Court & Living Diyu Studio (`U` / `Shift+U` / `]`):** interactive pixel-art maps for the 4 full-size Immortal Continents, 16 Mystical Clans, the 33rd Empyrean Court, Cross-World Faith Decrees, Awakened Past-Life Technique Unlocks, the playable `36x22` Millennial Peach Banquet, and the `52x24` Living Diyu jailbreak.

## 4. Desktop Controls

| Action | Keys | Mouse / HUD |
| --- | --- | --- |
| Move / bump-attack | `WASD+QEZC`, Arrow keys, Numpad (optional Vi-keys in Settings) | Left-click tile to walk; Right-click tile for context menu |
| Wait a turn | `.` or `Space` | Own tile menu -> Wait |
| Pick up loot | `g` or `,` | Own tile menu -> Pick Up All |
| Inventory & quickbar | `i`, `Alt+1..4` (`Q1..Q4` pinned items) | `Inv (i)` drawer; right-click `Q1..Q4` to unpin |
| Character profile & titles | `f` | Click top-left portrait or `Status (f)` |
| Look / inspect | `x` (`Enter` menu, `t` travel) | Right-click any tile |
| POI & NPC Finder | `Backspace` | `Find (Bksp)` under minimap |
| Meditate / Cultivation Studio | `m` / `v` / `Shift+B` (Body/Soul) | `Cult (v)` |
| Cast techniques 1-8 | `1..8` then aim (`Tab` cycles targets) | Click slot; Left-click cast; Right-click or `Esc` cancels |
| Crafting & refinement | `r` | `Craft (r)` |
| Quests & Biaoju boards | `j` (or `Shift+J` with Vi-keys) | `Quests (j)` |
| Overworld / World Atlas | `Tab` / `M` (or `Shift+M`) | `Map (M)` |
| Party & Companions | `F4` or `Shift+C` | `Party (F4)` |
| Sect Hall / Commander Mode | `F6` | `Sect (F6)` |
| Dongfu Architect / Feng Shui | `F9` / `Shift+F` | Architect palette / overlay |
| Tianji Scrolls & Almanac | `L` (or `Shift+L` with Vi-keys) | `Jianghu (Shift+L)` |
| Nemesis Pyramid / Clan Tree | `F8` / `t` | Jianghu Studio tabs |
| Natal Fabao, Cauldron & Gu | `N` (or `Shift+N` with Vi-keys) | Jianghu Studio tabs |
| Physician & Dianxue | `Shift+P` | Jianghu Studio tabs |
| Faction Wars / Imperial Court | `Shift+W` / `Shift+I` | `World (Shift+I)` |
| Ecology & Divination / Chronicles | `Shift+E` / `F7` | World Studio tabs |
| Immortal Planes / Court / Diyu | `U` / `Shift+U` / `]` | Heaven & Diyu Studio |
| Auto-explore / Auto-collect | `o` / `p` | Own tile menu |
| Stairs down / up | `>` / `<` | Stand on stairs -> Descend / Climb |
| Dao Compendium / Mod Report | `?` or `F1` / `[` | Header `?` buttons or System hub |
| Quicksave / Load / New / System | `F2` / `F3` / `F5` / `Esc` | Title Screen or `System` |
| Zoom / Fullscreen | `-` / `+` / `F11` or `Alt+Enter` | Mouse wheel |

## 5. Android & Touch Controls

- **8-Way Virtual D-Pad** (`60%-160%` size, left/right side swap, opacity slider, hold-to-repeat) plus a center **Wait / Confirm** button.
- **Smart Context Pills** (`Talk`, `NPC`, `Get`, `Pick Up All`, `Stairs`, `Here`, `Look`, `Proceed`, `Log`) with their own size slider (`70%-140%`).
- **Safe 2-Tap Confirm** on both local map tiles and World Atlas destinations; **350 ms tap-and-hold** for right-click menus; **1-finger pan** and **2-finger pinch-to-zoom**.
- **Mobile Studio Ergonomics:** compact `800x360` layouts with pane switchers (such as `Left Pane | Right Pane` in Jianghu Studios and `Map | Actions` in Heaven & Diyu) and a slim single-line docked tutorial bar above open studios.
- Tap your **HUD portrait** directly to open Character Profile (`f`). Even if you hide the bottom menu bar in Settings, a small floating menu toggle stays accessible.

## 6. Useful Launch Flags

Pass these after `--` when running `xianlu.exe` or `xianlu_console.exe`:

- `--seed=<n>`, `--biome=<id>`, `--mods=<dir>`, `--permadeath`, `--load`, `--profile`, `--skip-title`
- `--screen=title|saves|tutorials|charcreate|weaver|settings|compendium|changelog|game`
- `--char-stage=1..5`, `--tutorial-chapter=1..20`, `--compendium-tab=0..8`, `--touch-hud`, `--ui-scale=100..200`, `--hotbar-scale=70..160`, `--window-size=<WxH>`, `--screenshot=<path.png>`
- `--open-inv`, `--open-craft`, `--open-cult`, `--cult-tab=qi|body|soul|arts|species`, `--open-trade`, `--open-dialogue`, `--open-hub=quests|sect|jianghu|world|system`
- `--open-poi`, `--open-bulletin`, `--open-companions`, `--open-profile`, `--profile-tab=0..5`, `--open-mirror`, `--open-architect`, `--dev-sandbox`
