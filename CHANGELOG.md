# Xianlu (仙路) — Changelog

## v0.5.10 (2026-12-17) — Android Touch HUD, UI Scaling & External Modding

### Android & Touch Controls
- **8-Way Virtual D-Pad & Context Quick-Action Bar**: Added an on-screen 8-way D-Pad (bottom-left) with hold-to-repeat movement, a center **Wait (`●`)** button, and smart contextual quick-action buttons (`Talk: <Name>`, `NPC ☰` / `Use: <Object>`, `Get (<N>)`, `Descend` / `Ascend` / `Enter Area`, `Here ☰`, `Center`, `✕ Back`, and collapsible `Log`).
- **Smart Map Tap & Misclick Prevention**:
  - Tapping **yourself** opens your own-tile action menu directly (Pick Up, Meditate, Stairs, Actions).
  - Tapping an **adjacent friendly villager or interactive prop/station** opens its interaction menu (`Talk`, `Trade`, `Bonds`, etc.) instead of printing `"blocking the path"`.
  - Added **Map Tap Behavior** selector in Settings: **Safe 2-Tap Confirm** (default on mobile — first tap previews destination with a teal frame, second tap walks there), **Single Step Toward Tap**, **Direct Auto-Walk**, or **D-Pad Only**.
- **Touch Gestures**:
  - **Tap & Hold (350 ms)** or **Quick 2-Finger Tap** triggers Right-Click context menus (with a subtle progress ring + haptic pulse).
  - **1-Finger Drag** pans the map camera smoothly (or scrolls open context menus), and **2-Finger Pinch** continuously zooms the camera (`0.45x – 2.50x`).

### UI Scale, Cleaner HUD & Collapsible Drawer
- **Overall UI Scale (100%–200%)**: Added a dedicated slider (`100%–200%`), `-` / `+` step buttons, and quick preset pills (`100%`, `125%`, `150%`, `175%`, `200%`) plus an **Extra Large (130%)** text option. Defaults to **Auto (155%)** on phones.
- **Responsive Phone Landscape Layouts (`~800×360`)**: Title Screen, Settings, Character Creation, and Tutorial Academy now wrap in scrollable containers with pinned action footers and compact portrait frames so buttons are always reachable even at `200%` UI Scale.
- **Hide Keyboard Shortcut Labels**: Added a Settings toggle (enabled by default in Touch HUD mode) to strip `(i)`, `(F6)`, `(Esc)`, `[1]` tags from buttons.
- **Collapsible Action Drawer**: The bottom-right action grid can now collapse into a compact bar with pinned `Inv`, `Status`, `Craft`, `Quests` buttons and a **`☰ Menus`** drawer toggle.

### External `.toml` Modding on Android & Desktop
- **Android Mod Folder & In-Game Importer**: Android builds initialize `user://mods` and sync from `/storage/emulated/0/Android/data/com.nubyll.xianlu/files/mods` on startup (with `README_MODS.txt`), layering custom user `.toml` mods seamlessly over the built-in `core` mod.
- Added **`Import .toml File`**, **`Paste Mod TOML`**, and **`Reload Mods`** buttons inside **Settings** with automatic syntax/schema validation and safe rollback on errors.

### Tutorials, Movable Windows & Dao Compendium
- **Movable Gameplay Windows & Clear Tutorial Layout**: Crafting, Cultivation, Architect, Context Menus, Inventory, Status Profile, World Atlas, Settings, Dao Compendium, Modals, and the Tutorial Banner can now be dragged anywhere by their top grip bar (mouse or touch). Opening Crafting/Menus during tutorials now automatically places them cleanly **below** and **above** the Tutorial Help banner (never hidden behind it), and the Tutorial Banner can also be minimized (`▾`).
- **Step-by-Step Tutorial Fixes (Ch. 1–6) & Mobile Prompts**:
  - Fixed Chapter 2 skipping straight from Step 1 to Step 3 (players now genuinely start with a blocked meridian to mend or Sutra to study at Step 2, meditate on the Spirit Vein `[7,8]` to reach peak Qi-Condensation bottleneck at Step 3, and Break Through at Step 4).
  - Fixed Chapter 3–6 immediate step progression (harvesting, Overworld transitions, dismantling Chapter 4's clashing furnace, and Chapter 6 `[7]` Pure Soul Arts now advance steps immediately; Chapter 4 chambers align symmetrically) and added smart adjacent prop taps (`Harvest` / `Furniture`) in Touch HUD mode.
  - Added platform-adaptive **Mobile / Touch Tutorial prompts** in both the Tutorial Academy and live HUD banner so phone players see **D-Pad**, **`Talk` / `Use` / `Get`**, **`☰ Menus`**, and tap instructions instead of desktop hotkeys.
- **6-Chapter Tutorial Academy**: Accessible from the Title Screen (playable in any order with `[OK]` completion badges, **Safe Practice** lethal-mishap protection, animated map tile/HUD button pulses, and Chapter 1 continuation into the live sandbox world), including live side-by-side comparison chambers.
- **Searchable Dao Compendium (`?` / `F1`)**: 7-tab encyclopedia with keyword filtering, worked examples, and keyboard/touch controls reference.

---

## v0.5.0 (2026-12-16) — Initial Multi-Platform Early Alpha
- Cross-platform Windows, Linux/Steam Deck, macOS Universal, and Android APK builds powered by embedded `mods/core` fallback and `user://saves/quicksave.json` with JSON save Export/Import.
- Full Mortal-to-Immortal cultivation progression, Family & Lineage, Sect Politics, Imperial Court, Four Immortal Planes, Living World History Weaver, 6 Regional Town Architectures, Two-Stage Crafting, and Living Feng Shui.
