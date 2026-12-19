# Playing Xianlu

Double-click **xianlu.exe** (Windows), **`./xianlu.x86_64`** (Linux / Steam Deck), **`Xianlu.app`** (macOS Desktop — Apple Silicon & Intel), or install **`xianlu-android-arm64-v0512.apk`** on Android.
*(Note: `xianlu-macos-universal-*.zip` / `Xianlu.app` is strictly for **macOS Desktop computers**, not iPhone/iPad iOS — iOS blocks direct `.app` files in the Files app. Mobile play is currently on Android `.apk`.)*
The window title shows the build (commit + date). Saves now live in persistent cross-version `user://saves/` storage across all platforms (older desktop `saves/*.json` files import automatically, and Android APKs upgrade in-place without wiping saves).

## Title Screen, Save Manager, Character Creation & Settings

From the **Title Screen** (`仙 路 · XIANLU`) you can:
- **Continue Journey** from your newest quicksave or saved slot (showing Character, Realm, Turn, Location & Game Version).
- **Load & Manage Saves**: open the multi-slot **Save Manager** to load any Quicksave, Region-Travel Autosave, or **`[LOCKED]` Protected Copy**, inspect `[v0.5.12]` / `[v0.5.11]` / `[Legacy <=v0.5.10]` version tags, duplicate saves into protected backups, or Export/Import JSON.
- **New Journey — Character Creation**: customize your Name, Sex, Age, 96×96 pixel-art portrait, Starting Origin, Spirit Root, compatible Personality Traits, optional Innate Physique / Bloodline, Family & Clan ties, World & History Weaver, Starting Mode (*Wanderer* or *Sect Founder*), Death Mode (*Checkpoint & Lineage* vs *Permadeath*), and World Seed.
- **Found a Sect — Colony Mode**: start immediately in colony-focus management.
- **Tutorials — 6-Chapter Academy**: guided hands-on lessons playable in any order with Safe Practice protection.
- **Dao Compendium & Controls (`?` / `F1`)**: search every mechanic and keybinding at any time.
- **Settings & Community**: 5 organized tabs (**Display**, **Touch & D-Pad**, **Windows & HUD**, **Gameplay & Audio**, **Mods & Saves**) including Overall UI Scale (`100%–200%`), **Technique Bar Scale (`70%–160%`)**, **Virtual D-Pad Size (`60%–160%`)**, draggable window resets, Auto-Explore pause rules, external `.toml` mod importing (`user://settings.cfg`), and a Title-Screen **Join Discord** button (`https://discord.gg/2wW9WBNRtT`).

## Controls

| Action | Keys | Mouse / Toolbar |
|---|---|---|
| Move / attack | `WASD+QEZC`, arrows, numpad (optional `hjklyubn` Vi-keys toggle in Settings) | Left-click tile to walk; Right-click tile for menu |
| Wait | `.` or `Space` | Own tile → Wait a turn |
| Pick up | `g` or `,` | Own tile → Pick up … |
| Inventory & Relics | `i` (`a-z` picks item, `PgUp`/`PgDn` pages) | `[Inv (i)]` button; Refine/Inscribe/Socket/Blood-Bind in item menu |
| Character profile & Meridians | `f` | Tap HUD character portrait, `[Status (f)]` button, or right-click creature |
| Look / Inspect | `x` (`Enter` menu, `t` travel) | Touch HUD `Look 🔍` cursor mode + D-Pad `✓` / `Inspect ☰`, or right-click tile |
| Meditate / Cultivation | `m` / `v` (breakthrough, 1y/5y Seclusion) | `[Med (m)]` / `[Cult (v)]` buttons |
| Techniques 1–9 | `1`–`9` then aim (`Tab` cycles targets) | Left-click to cast; Right-click / `Esc` cancels |
| Crafting & Alchemy | `r` (pills, forging, arrays, herbs, puppets, beast taming) | `[Craft (r)]` button |
| Family, Romance & Succession | `t` | `[Clan (t)]` button; Right-click adjacent NPC to court, swear bonds, marry |
| Quest Journal & Contracts | `j` (or `Shift+J`) | `[Quests (j)]` button |
| Jianghu Overworld / Chronicles | `Tab` / `F7` | `[Overworld (Tab)]` / `[Chronicles (F7)]` buttons |
| Sect Mode (Colony) | `F6` (Right-click tiles to designate facilities) | `[Sect (F6)]` button |
| Heavenly Court & Planes | `]` (Tribulation Ascension, Celestial Exam, Offices, Edicts) | `[Court (])]` button |
| Auto-explore / Auto-collect | `o` / `p` | Own tile menu |
| Stairs down / up | `>` / `<` | Stand on stairs → Descend / Climb |
| Controls Guide | `?` or `F1` | **`[Controls (?)]`** button or Title Screen |
| Mod Validation Report | `[` | Title Screen or `Esc` System Menu |
| Save / Load / New World | `F2` / `F3` / `F5` | `[Save (F2)]` / `Esc` System Menu |
| Zoom Camera | `-` / `+` | Mouse wheel |

## Launch Options

Pass after `--` when launching `xianlu.exe` from terminal:
- `--seed=<n>`, `--biome=weeping_jade_caverns|fallen_immortal_ruins`, `--permadeath`, `--load`, `--profile`
- `--skip-title`, `--screen=title|charcreate|settings|controls|game`, `--screenshot=<path.png>`
