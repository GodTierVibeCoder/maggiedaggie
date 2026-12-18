# Xianlu (仙路) — Changelog

## v0.5.11-alpha (2026-12-17) — Mobile Touch HUD, UI Scaling & Android Modding

### Mobile & Touch Screen Experience (V5.11 Phase 2)
- **8-Way Virtual D-Pad & Context Quick-Action Bar**: Added an on-screen 8-way D-Pad (bottom-left) with hold-to-repeat movement, a center **Wait (`●`)** button, and smart contextual quick-action buttons (`Talk: <Name>`, `NPC ☰` / `Use: <Object>`, `Get (<N>)`, `Descend` / `Ascend` / `Enter Area`, `Here ☰`, `Center`, `✕ Back`, and collapsible `Log`).
- **Smart Map Tap & Misclick Prevention**:
  - Tapping **yourself** opens your own-tile action menu directly (Pick Up, Meditate, Stairs, Actions).
  - Tapping an **adjacent friendly villager or interactive prop/station** opens its interaction menu (`Talk`, `Trade`, `Bonds`, etc.) instead of printing `"blocking the path"`.
  - Added **Map Tap Behavior** selector in Settings: **Safe 2-Tap Confirm** (default on mobile — first tap previews destination with a teal frame, second tap walks there), **Single Step Toward Tap**, **Direct Auto-Walk**, or **D-Pad Only**.
- **Touch Gestures**:
  - **Tap & Hold (350 ms)** or **Quick 2-Finger Tap** triggers Right-Click context menus (with subtle progress ring + haptic pulse).
  - **1-Finger Drag** pans the map camera smoothly (or scrolls open context menus), and **2-Finger Pinch** continuously zooms the camera (`0.45x – 2.50x`).

### UI Scale, Cleaner HUD & Collapsible Drawer
- **Overall UI Scale (100%–200%)**: Added a dedicated slider (`100%–200%`), `-` / `+` step buttons, and quick preset pills (`100%`, `125%`, `150%`, `175%`, `200%`) plus an **Extra Large (130%)** text option. Defaults to **Auto (155%)** on mobile devices.
- **Responsive Phone Landscape Layouts (`~800×360`)**: Title Screen, Settings, Character Creation, and Tutorial Academy now wrap in scrollable containers with pinned action footers and compact portrait frames so buttons are always reachable even at `200%` UI Scale.
- **Hide Keyboard Shortcut Labels**: Added a Settings toggle (enabled by default on Touch HUD) to strip `(i)`, `(F6)`, `(Esc)`, `[1]` tags from buttons.
- **Collapsible Action Drawer**: The bottom-right action grid can now collapse into a compact bar with pinned `Inv`, `Status`, `Craft`, `Quests` buttons and a **`☰ Menus`** drawer toggle.

### Android External `.toml` Modding Support
- **External Mod Folder & In-Game Importer**: Android builds now initialize `user://mods` and sync from `/storage/emulated/0/Android/data/com.nubyll.xianlu/files/mods` on startup (complete with `README_MODS.txt`), layering custom user `.toml` mods seamlessly over the built-in embedded `core` mod.
- Added **`Import .toml File`**, **`Paste Mod TOML`**, and **`Reload Mods`** buttons inside **Settings** with automatic syntax/schema validation and safe rollback on errors.

---

## v0.5.10-alpha — 6-Chapter Tutorial Academy & Dao Compendium
- Added top-level **Tutorials — 6-Chapter Academy** on the Title Screen (playable in any order with `[OK]` badges, Safe Practice shield, animated map tile/HUD pulses, and Chapter 1 continuation into the live world).
- Added live side-by-side comparison chambers (Spirit Vein vs. Barren room, Steady vs. Overdrive alchemy cauldrons, *Supreme Grotto-Heaven* vs. *Baleful Yin Lair* Feng Shui).
- Added searchable **7-Tab Dao Compendium & Controls Encyclopedia (`?` / `F1`)**.
