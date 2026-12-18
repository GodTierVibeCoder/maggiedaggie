# Xianlu (仙路) — Changelog

## v0.5.11 (2026-12-17) — Save Manager & Cross-Version Saves, Draggable Windows, Scalable Technique Bar & Settings

### Multi-Slot Save Manager, Cross-Version Compatibility & Protected Copies
- **Main Menu `Load & Manage Saves` + In-Game `Saves` Modal**: Browse and load any save directly from the Title Screen or pause menu—no longer restricted to a single quicksave! Every save slot displays Character Name, Cultivation Realm, Location, Day/Turn, Timestamp, and **Game Version (`[v0.5.11]` or `[Legacy <=v0.5.10]`)**.
- **Separate Travel Autosave + Quicksave (`F2`) + Protected `[LOCKED]` Save Copies**:
  - Moving between dungeon floors, local regions, or the Continental Overworld automatically saves to an independent `autosave.json` slot (while keeping Tutorial Academy sessions isolated so they never overwrite your real run).
  - Create unlimited named manual slots or **`[LOCKED]` Protected Copies** (from live play or via `Copy & Lock` on Quicksave/Autosave/older saves) that **cannot** be overwritten by `F2` Quicksave, Autosave, or accidental deletion unless you explicitly **Unlock** them first.
- **Cross-Version Save Compatibility & Persistent Save Transfer Across Updates**:
  - Older save snapshots (`v1..v11`) now migrate forward gracefully with `#[serde(default)]` defaults and safe fallbacks if optional mod items, techniques, or biomes change or get removed in later updates.
  - Unified cross-platform `user://saves/` storage automatically imports any existing portable `saves/*.json` files on Desktop, and Android releases now use a persistent signing keystore (`com.nubyll.xianlu`) so APK updates upgrade in-place and preserve mobile saves cleanly.

### Tutorial Academy Fix & Scalable Technique / Action Bar
- **Fixed Tutorial Academy Chapter Selection & Display**: Fixed lesson chapter details failing to populate or update cleanly on selection, framed the right-hand lesson pane with explicit scrollable wrapping, and added defensive version-safe fallbacks.
- **Scalable Technique & Action Bar (`70%–160%`) Across Desktop & Mobile**: Resize the bottom-right Technique Hotbar (`[1]..[8]`) and Action Drawer from **Settings -> Windows & HUD** (`75% / 100% / 125% / 150%` presets + slider) or directly from the compact **`- / 100% / +`** controls inside the expanded `☰ Menus` drawer.

### Universal Draggable Windows & Non-Overlapping Default Layout
- **Cross-Platform Mouse + Touch Window Dragging**: Every gameplay window and HUD card—**Crafting (`r`)**, **Cultivation / System / Action Menus (`v`)**, **Inventory (`i`)**, **Status Profile (`f`)**, **Save Manager**, **Settings**, **World Atlas (`Shift+M`)**, **Dao Compendium (`?`)**, **Tutorial Help Banner (`▾` minimize)**, **Cultivator Plaque**, **Mini-Atlas**, **Chronicle Log**, and popup modals—now supports both desktop mouse dragging and Android/iOS 1-finger touch dragging by its `⠿` grip bar without triggering double-speed movement or panning the map underneath.
- **Separate Crafting & Non-Overlapping Defaults**: Moved **Crafting & Refinement (`r`)** into its own independent Left-Middle slot directly below the Cultivator Plaque so it never hides behind the top-center Academy Tutorial Help Banner; placed **Inventory (`i`)** cleanly on Right-Middle, **Action Menus (`v`, `F9`)** in Center, and staggered **Status Profile**, **Save Manager**, **Modals**, and **Settings** so windows don't pile on top of each other.
- **Persistent Window Positions**: Added optional automatic saving of dragged window offsets across sessions plus a 1-click **`Reset All Window Positions`** button in Settings.
- **Readable Patch Notes (`What's New`)**: Fixed the dark-on-dark modal text color bug in `What's New (v0.5.11)` so headings render in bright Jade-Gold and bullets render in crisp Ivory.

### Mobile D-Pad Controls & 5-Tab Expanded Settings
- **Separate Virtual D-Pad Size Slider (`60%–160%`)**: Independently resize the bottom Virtual D-Pad and quick-action pills with `-` / `+` buttons and `75% / 100% / 125% / 150%` presets without resizing the rest of the UI.
- **5-Tab Organized Settings**:
  - **Display**: Overall UI Scale (`100%–200%`), UI Text Size, Window Mode, Default Map Zoom, **Map Tile Grid Overlay**, and **Combat Flash VFX** toggle.
  - **Touch & D-Pad**: Touch HUD mode, **Virtual D-Pad Size (`60%–160%`)**, **D-Pad Opacity (`35%–100%`)**, **Left/Right-Handed Screen Side Swap**, Map Tap Behavior, **Long-Press Delay (`200–600 ms`)**, and **Touch Haptics** toggle.
  - **Windows & HUD**: **Technique Bar Scale (`70%–160%`)**, **Reset All Window Positions**, Remember Window Positions toggle, **HUD Opacity (`60%–100%`)**, **Chronicle Log Size (`Compact / Standard / Tall / Hidden`)**, Mini-Atlas toggle, Toolbar & Collapsible Drawer toggles, Hide Keybinds, Health Bars, and Tile Hover toggle.
  - **Gameplay & Audio**: SFX Volume, Hold / Auto-Explore Speed (including **Turbo**), **Auto-Explore Stop Rules** (pause near spotted herbs/harvestables or neutral NPCs), Tutorial Safe Practice, Default Permadeath, Vi-Keys, **Reset Tutorial Badges**, and **Reset All Settings**.
  - **Mods & Saves**: Quick button to open **Save Manager**, JSON Save Export / Clipboard Import, and External `.toml` Mod File/Paste Importer.

---

## v0.5.10 (2026-12-17) — Tutorial Academy, Android Touch HUD & Multi-Platform Alpha
- Added **Title-Screen 6-Chapter Tutorial Academy** with Live Comparison Chambers, step-by-step progression fixes, mobile-adaptive wording, animated tile/button pulses, Safe Practice protection, and **7-Tab Searchable Dao Compendium (`?` / `F1`)**.
- Added **Android Touch HUD** (8-way D-Pad, smart context pills, Safe 2-Tap Confirm, adjacent NPC/prop interaction taps, `350 ms` tap-and-hold, 1-finger pan, 2-finger pinch zoom), `100%–200%` UI Scale, Collapsible `☰ Menus` drawer, and Android `user://mods` external `.toml` importer.

## v0.5.0 (2026-12-16) — Initial Multi-Platform Early Alpha
- Cross-platform Windows, Linux/Steam Deck, macOS Universal, and Android APK builds powered by embedded `mods/core` fallback and `user://saves/quicksave.json`.
