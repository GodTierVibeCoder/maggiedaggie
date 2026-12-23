# Playing Xianlu (仙路)

## 1. Quickstart & Supported Platforms
Double-click **`xianlu.exe`** (Windows `x86_64`), **`./xianlu.x86_64`** (Linux / Steam Deck `x86_64`), **`Xianlu.app`** (macOS Desktop — Apple Silicon & Intel), or install **`xianlu-android-arm64-v0520.apk`** on Android.

> *Note:* `xianlu-macos-universal-*.zip` (`Xianlu.app`) is strictly for **macOS Desktop computers**, not iPhone/iPad iOS — iOS blocks direct `.app` installs from the Files app. Mobile play is on Android `.apk`.

Saves live in persistent cross-version **`user://saves/`** storage across all platforms (older desktop `saves/*.json` import automatically, and Android APKs upgrade in-place without wiping saves). The window title shows your active build commit and timestamp.

## 2. Title Screen & Cross-Version Save Manager
From **`仙 路 · XIANLU`** you can open:
- **Continue Journey** — resume your newest save (Character, Realm, Turn, Location & Game Version).
- **Load & Manage Saves** — browse Quicksaves, Region-Travel Autosaves, and **`[LOCKED]` Protected Copies** tagged with `[v0.5.20]` / `[v0.5.11]` / `[Legacy <=v0.5.10]`, duplicate backups, or Export/Import JSON.
- **New Journey — Character Creation** — **5-Stage Character Creation & World Forge Wizard** (*Origin -> Vessel & 19-Layer Pixel Portrait -> Strict 5-pt Destiny Boons/Flaws -> Clan Family Fate Tiers -> World Forge, Density Sliders & Custom Sect Architect*), plus `Roll Random Fate` and `Randomize All`.
- **Found a Sect — Colony Mode** — jump straight into sect-management gameplay.
- **Tutorials — 12-Chapter Academy** — tabbed **Beginner (`Ch. 1–6`)** & **Advanced Masterclasses (`Ch. 7–12`)** with Safe Practice protection and stationary NPCs.
- **Dao Compendium & Controls (`?` / `F1`)** — 7-tab searchable mechanics encyclopedia.
- **Settings (5 Tabs)** — **Display**, **Touch & D-Pad**, **Windows & HUD**, **Gameplay & Audio**, and **Mods & Saves** (`100%–200%` UI Scale, `70%–160%` Technique Bar Scale, `60%–160%` Virtual D-Pad Size, draggable window resets, Auto-Explore pause rules, external `.toml` mod import).
- **Join Discord** — https://discord.gg/2wW9WBNRtT

## 3. The 10 Consolidated Studios & Keep-Open Inventory
- **Keep-Open Inventory (`i`)** — non-blocking right-side drawer (`Slim/Wide`), category tabs, sort, exact-variant stacking (`×N`), Item Lock (`🔒`), gear deltas, **Cosmos Storage Rings / Specialty Bags**, `Auto-Bag`, and `Q1..Q4` item quickbar pins.
- **Crafting & Refinement Studio (`r`)** — live nearby workstation strip, Five-Element material choices, batch craft (`×1 / ×5 / Max`), `+1..+9` upgrades.
- **Three-Paths Cultivation Studio (`v` / `Shift+B`)** — unified 4-tab studio (*Qi & 14 Meridians*, *Body / Ti Xiu*, *Soul & Mind-Sea*, *Scriptures & Arts*) with `88×104` pixel-art scrolls, chunked training (`1t / 1d / 7d / Until Bottleneck`), *Weiya* stances, and **Split-Seal Breakthrough / Limit-Break / Sect Induction** ceremonies.
- **Stall Trade & Haggle Cart** — open any merchant or physical Market Stall Counter for batch buy/sell, live bargaining, and 3-round Broker Auctions (Desktop & Mobile `800×360`).
- **Mood-Reactive Dialogue & Hub Studios** — talk to NPCs or badged **Gate Examiners / Town Recruiters** for playable Sect Entrance Trials, and open consolidated hubs for **Quests (`j`)**, **Sect (`F6`)**, **Jianghu (`Shift+L` / `t` / `F8`)**, **World (`E` / `Shift+I` / `]`)**, and **System (`Esc`)**.

## 4. Desktop Controls

| Action | Keys | Mouse / HUD |
| :--- | :--- | :--- |
| Move / attack | `WASD+QEZC`, arrows, numpad (optional `hjklyubn` Vi-keys in Settings) | Left-click tile to walk; Right-click tile for context menu |
| Wait | `.` or `Space` | Own tile → Wait a turn |
| Pick up | `g` or `,` | Own tile → `Pick Up All` / loot menu |
| Inventory & Quickbar | `i` · `Alt+1`–`4` (use `Q1..Q4` pinned items) | `[Inv (i)]` Keep-Open Drawer; right-click `Q1..Q4` to unpin |
| Character profile & Skills | `f` | Click top-left HUD portrait or `[Status (f)]` |
| Look / Inspect | `x` (`Enter` menu, `t` travel) | Right-click any tile |
| Meditate / Three-Paths Studio | `m` / `v` / `Shift+B` | `[Cult (v)]` button |
| Techniques 1–8 | `1`–`8` then aim (`Tab` cycles targets) | Click slot; Left-click cast; Right-click / `Esc` cancels |
| Crafting & Alchemy | `r` | `[Craft (r)]` Studio |
| Quests & Entrance Trials | `j` | `[Quests (j)]` Hub |
| Overworld / World Atlas | `Tab` / `Shift+M` | `[Map (M)]` Hub |
| Sect Mode / Architect / Feng Shui | `F6` / `F9` / `Shift+F` | `[Sect (F6)]` Hub |
| Clan / Tianji / Nemeses | `t` / `Shift+L` / `F8` | `[Jianghu (L)]` Hub |
| World / Empire / Chronicles / Heaven | `E` / `Shift+I` / `F7` / `]` | `[World (E)]` Hub |
| Auto-explore / Auto-collect | `o` / `p` | Own tile menu |
| Stairs down / up | `>` / `<` | Stand on stairs → Descend / Climb |
| Dao Compendium / Mod Report | `?` or `F1` / `[` | Title Screen or `System` Hub |
| Save / Load / New World | `F2` / `F3` / `F5` | `Saves` button / `System` Hub |
| Zoom Camera / Fullscreen | `-` / `+` / `F11` or `Alt+Enter` | Mouse wheel |

## 5. Android / Touch Controls
- **8-Way Virtual D-Pad** (`60%–160%`, left/right side swap, opacity slider, hold-to-repeat) + center **Wait / ✓ Confirm** button.
- **Smart Context Pills** (`Talk`, `NPC ☰` / `Use`, `Get` + `Pick Up All`, `Stairs`, `Here ☰`, **`Look 🔍`**, **`✓ Proceed`**, `Log`) with independent **Context Pills Size (`70%–140%`)**.
- **Safe 2-Tap Confirm** on both local map tiles and World Atlas destinations; **350 ms Tap-and-Hold** for Right-Click menus; **1-finger pan** & **2-finger pinch-to-zoom**; tap your **HUD portrait** directly for Status Profile (`f`); and a floating **`☰` fallback toggle** stays reachable even if the bottom bar is hidden.

## 6. CLI Launch Options
Pass after `--` when running `xianlu.exe` or `xianlu_console.exe`:
- `--seed=<n>`, `--biome=<id>`, `--mods=<dir>`, `--permadeath`, `--load`, `--profile`, `--skip-title`
- `--screen=title|saves|tutorials|charcreate|weaver|settings|compendium|changelog|game`
- `--char-stage=1..5`, `--tutorial-chapter=1..12`, `--touch-hud`, `--ui-scale=100..200`, `--window-size=<WxH>`, `--screenshot=<path.png>`
- `--open-inv`, `--open-craft`, `--open-cult`, `--cult-tab=qi|body|soul|arts`, `--open-trade`, `--open-dialogue`, `--open-hub=quests|sect|jianghu|world|system`
