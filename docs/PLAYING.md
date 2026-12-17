# Playing Xianlu

Double-click **xianlu.exe**, or the **Play Xianlu** shortcut in the project folder.
The window title shows the build (commit + date), and your quicksave lives in `saves/` next to the game and persists across builds.

## Title Screen, Character Creation & Settings

From the **Title Screen** (`仙 路 · XIANLU`) you can:
- **Continue Journey** from your latest quicksave (when available).
- **New Journey — Character Creation**: customize your Name, Sex, Age, 32×32 pixel-art portrait, Starting Origin (e.g. *River Wanderer*, *Fallen Clan Scion*, *Valley Apothecary*, *Sword-Sect Dropout*, *Demonic Cult Escapee*, *Wandering Banner-Bearer*), Spirit Root, two compatible Personality Traits, optional Innate Physique / Bloodline, Starting Mode (*Wanderer* or *Sect Founder*), Death Mode (*Checkpoint & Lineage* vs *Permadeath*), and World Seed.
- **Found a Sect — Colony Mode**: start immediately in colony-focus management.
- **Controls & Cultivation Guide (`?` / `F1`)**: view every keybinding and game mechanic at any time, from the Title Screen, the Top Action Bar button **`[Controls (?)]`**, or pressing `?` / `F1` in game.
- **Settings**: adjust Window Mode, UI Text Size, Default Map Zoom, Key Hold Repeat Speed, Map Health Bars, Top Quick-Action Toolbar, Tile Hover Summary, and Default Permadeath (`user://settings.cfg`).

## Controls

| Action | Keys | Mouse / Toolbar |
|---|---|---|
| Move / attack | `WASD+QEZC`, arrows, numpad (optional `hjklyubn` Vi-keys toggle in Settings) | Left-click tile to walk; Right-click tile for menu |
| Wait | `.` or `Space` | Own tile → Wait a turn |
| Pick up | `g` or `,` | Own tile → Pick up … |
| Inventory & Relics | `i` (`a-z` picks item, `PgUp`/`PgDn` pages) | `[Inv (i)]` button; Refine/Inscribe/Socket/Blood-Bind in item menu |
| Character profile & Meridians | `f` | `[Profile (f)]` button or right-click creature |
| Look / Inspect | `x` (`Enter` menu, `t` travel) | Right-click tile → Inspect; hover tile for quick summary |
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
