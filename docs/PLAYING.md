# Playing maggiedaggie (test build)

Double-click **maggiedaggie.exe**, or the **Play maggiedaggie** shortcut in the project folder.
The window title shows the build (commit + date), so you can tell which version you're on.
Your quicksave lives in `saves/` next to the game and is kept when the build updates.

You start as a young wanderer at the entrance of a three-floor **secret realm**. Explore,
fight, cultivate, and defeat the guardian on the last floor to conquer the realm.

## Controls

| Action | Keys | Mouse |
|---|---|---|
| Move / attack | WASD + QEZC, arrows, hjklyubn, numpad | right-click a tile → Walk here / Attack |
| Wait | `.` or Space | own tile → Wait a turn |
| Pick up | `g` or `,` | own tile → Pick up … |
| Inventory | `i` (letters pick an item, PgUp/PgDn pages, Esc closes) | own tile → Inventory… |
| Character profile | `f` | own tile → Character profile… / right-click anyone → Profile of … |
| Look around | `x` (Enter opens the tile menu, `t` travels) | right-click → Inspect |
| Meditate (restore qi and HP, then cultivate) | `m` | own tile → Meditate |
| Cultivation menu (breakthrough, techniques) | `v` | own tile → Cultivation… |
| Use technique 1-9 | `1`-`9` then aim (Tab cycles targets) | aim with the mouse, left-click |
| Auto-explore | `o` | own tile → Explore |
| Auto-collect rules | `p` | own tile → Auto-collect rules… |
| Stairs down / up | `>` / `<` | stand on stairs → Descend / Climb |
| Save / load | F2 / F3 | Esc menu |
| New world | F5 | Esc menu |
| Menus | 1-9 / 0, or arrows + Enter, PgUp/PgDn, Esc | click, mouse wheel |

## Tips

- Meditate when hurt. Kills grant insight toward your next cultivation stage.
- At the bottleneck of a realm, fill your qi and attempt a breakthrough (`v`). Failure causes a
  qi deviation: it hurts, halves your progress, and may mutate you, for better or worse.
- Wear what you find. Heaven-opening pills improve breakthrough odds.
- Launch options: `--seed <n>`, `--biome weeping_jade_caverns|fallen_immortal_ruins`, `--permadeath`, `--load`.
