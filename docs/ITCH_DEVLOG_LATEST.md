# Ready-to-Post itch.io Devlog (v0.5.10)

> Copy & paste the title and body below into **Dashboard -> Xianlu -> Devlog -> Write a new post** on itch.io.

---

**Post Title:**
`Xianlu v0.5.10 — Android Touch HUD, 100–200% UI Scale, Collapsible Drawer & External Modding`

**Summary / Subtitle:**
`Huge thanks for the phone playtest feedback! Here is v0.5.10 with a full Touch HUD, 100–200% UI Scale, Android .toml modding, and the 6-Chapter Tutorial Academy.`

**Post Body (Markdown):**

Hey cultivators! Thank you so much to everyone testing **Xianlu** and sharing detailed phone-landscape (`~800×360`) feedback! **v0.5.10** is live now with a major Android & Touch HUD usability update alongside desktop & Steam Deck improvements:

### Android & Touch Control Improvements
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
- **In-Game Version & Patch Notes**: Added **`What's New (v0.5.10)`** right on the Title Screen.

### Android External `.toml` Modding Support
External `.toml` modding on Android is supported right now!
1. Drop mod folders (`<mod_id>/mod.toml` + `items.toml` / `creatures.toml` / etc.) into `Android/data/com.nubyll.xianlu/files/mods/` *(Xianlu creates `README_MODS.txt` there on first launch)*, **or**
2. Open **Settings -> External Mods (.toml)** and tap **`Import .toml File`** or **`Paste Mod TOML`** to install and validate a `.toml` mod directly inside the app — layered automatically over the built-in `core` mod.

### 6-Chapter Tutorial Academy, Movable Windows & Searchable Dao Compendium
- **Movable Windows & Non-Overlapping Crafting**: Added draggable title/grip bars (`⠿ Move`) to **Crafting, Context Menus, Inventory, Tutorial Banner (with minimize `▾`), Status Profile, World Atlas, Settings, and Dao Compendium**, and fixed Crafting/Menus appearing behind the top Tutorial Banner during Chapter 3+ lessons.
- **Step-by-Step Tutorial Fixes + Mobile Wording**: Fixed Chapter 2 skipping Step 2 and aligned Steps 1–6 across all chapters (including mobile smart-taps on adjacent trees/stations); tutorial prompts now automatically adapt to **D-Pad / Tap / `☰ Menus`** wording on Touch HUD!
- Tap **Tutorials — 6-Chapter Academy** on the Title Screen to practice survival, Qi cultivation, two-stage crafting, Feng Shui room building (live side-by-side comparison chambers!), Jianghu sects, and alternate Dao paths with **Safe Practice** protection enabled.
- Tap **`?`** anywhere for the searchable **7-Tab Dao Compendium**.

### Note on Supported Platforms
- Going forward, **Xianlu** focuses natively on **Android APK, Windows, Linux / Steam Deck, and macOS** (we've retired the experimental Browser/HTML5 target so saves and external `.toml` mods work reliably everywhere).

---
*Note for returning Android & Desktop testers: Please redownload **v0.5.10** for all new mobile controls, UI scaling, external mod importing, and the Tutorial Academy! Feedback and bug reports in the comments are always welcome.*
