# Ready-to-Post itch.io Devlog (v0.5.11-alpha)

> Copy & paste the title and body below into **Dashboard -> Xianlu -> Devlog -> Write a new post** whenever you push a new release on itch.io.

---

**Post Title:**
`Xianlu v0.5.11-alpha — Mobile Touch HUD, 100–200% UI Scale, Collapsible Drawer & Android Modding`

**Summary / Subtitle:**
`Huge thanks for the phone playtest feedback! Here's the full V5.11 Phase 2 Touch HUD update, responsive phone layouts, Android .toml modding support, and V5.10 Tutorial Academy.`

**Post Body (Markdown):**

Hey cultivators! Thank you so much to everyone testing **Xianlu** on desktop, browser, Steam Deck, and Android phones! Following detailed phone-landscape (`~800×360`) feedback, **v0.5.11-alpha** brings a full **Touch HUD** and quality-of-life overhaul across all platforms:

### Mobile & Touch Control Improvements
- **8-Way Virtual D-Pad + Center Wait**: Smooth hold-to-repeat 8-way movement in the bottom-left with a center **`●` Wait** button.
- **Smart Context Quick-Action Pills**: When standing next to a villager, harvestable plant/ore node, chest/station, items on the ground, or stairs/overworld portal, one-tap buttons (**Talk**, **NPC ☰ / Use**, **Get**, **Descend / Enter Area**, **Here ☰**, **✕ Back**) appear right next to the D-Pad.
- **Smart Map Taps (No More "Blocking the Path" or Accidental Walks)**:
  - Tapping **yourself** opens your own-tile menu directly.
  - Tapping an **adjacent friendly NPC or station** opens their interaction menu (`Talk`, `Trade`, etc.) instead of saying they are blocking your path.
  - **Safe 2-Tap Confirm** (on by default in Touch mode; configurable in Settings): tapping a distant tile highlights it first (`Tap again -> Walk`) so you never accidentally march halfway across the map!
- **Full Touch Gestures**:
  - **Tap & Hold (350 ms)** *(or quick 2-finger tap)* opens Right-Click context menus.
  - **1-Finger Drag** pans the camera *(with a quick `Center` button)* or scrolls open menus.
  - **2-Finger Pinch** continuously zooms the camera in and out.

### UI Scale, Cleaner Buttons & Collapsible Menus
- **Overall UI Scale Slider (100%–200%)**: Defaults to **155% Auto** on phones, with preset buttons (`100%` – `200%`) and **Extra Large (130%)** text in **Settings**. Title Screen, Settings, Character Creation, and Tutorial Academy now scroll cleanly at compact phone resolutions.
- **Hide Keyboard Shortcuts Toggle**: Strips `(i)`, `(F6)`, `(Esc)`, `[1]` labels cleanly on touchscreens (auto-enabled in Touch HUD mode).
- **Collapsible `☰ Menus` Drawer**: Keeps only pinned quick buttons + active technique slots visible by default while tucking the full action grid into a compact expandable drawer.
- **Version Stamp & In-Game Patch Notes**: Added **`What's New (v0.5.11-alpha)`** right on the Title Screen.

### Android External `.toml` Modding Support
Yes — **external `.toml` modding on Android is live right now!**
1. Drop mod folders (`<mod_id>/mod.toml` + `items.toml` / `creatures.toml` / etc.) into `Android/data/com.nubyll.xianlu/files/mods/` *(Xianlu creates `README_MODS.txt` there on first launch)*, **or**
2. Open **Settings -> External Mods (.toml)** and tap **`Import .toml File`** or **`Paste Mod TOML`** to install and validate a `.toml` mod directly inside the app — layered automatically over the built-in `core` mod!

### New to Xianlu? Check out the V5.10 Tutorial Academy!
- Tap **Tutorials — 6-Chapter Academy** on the Title Screen to practice survival, Qi cultivation, two-stage crafting, Feng Shui room building (live side-by-side comparison chambers!), Jianghu sects, and Alternate Dao Paths with **Safe Practice** protection enabled.

---
*Note for returning Android & Desktop testers: Please redownload the `v0.5.11-alpha` build (APK / Windows / Linux / macOS) or refresh the Web build for all new mobile controls and UI scaling! Let us know in the comments how it feels on your device!*
