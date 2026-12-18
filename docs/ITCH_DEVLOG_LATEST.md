# Ready-to-Post itch.io Devlog (v0.5.11)

> Copy & paste the title and body below into **Dashboard -> Xianlu -> Devlog -> Write a new post** on itch.io.

---

**Post Title:**
`Xianlu v0.5.11 — Save Manager & Protected Copies, Cross-Version Saves, Draggable Windows & Scalable Technique Bar`

**Summary / Subtitle:**
`Load any save from the Main Menu, make [LOCKED] protected save copies, keep saves across updates on PC & Android, scale the Technique Bar on all platforms, drag every window anywhere, and browse the fixed Tutorial Academy!`

**Post Body (Markdown):**

Hey cultivators! I've been hard at work polishing **v0.5.11** based on everyone's desktop and phone feedback—and alongside draggable windows, a mobile D-Pad size slider, and 5-tab Settings, this update now includes a full **Multi-Slot Save Manager**, **Cross-Version Save Compatibility**, a **Scalable Technique Bar**, and a **Tutorial Academy display fix**.

### What's New in `v0.5.11`
- **Touch HUD, Scrollable Context Menus & Balance Fixes**:
  - **Scrollable Touch Context Menus & Windows**: Fixed "Show More" panels lacking scrollbars and closing on touch drag — Context Menus, Sub-Menus (`▸`), Crafting, Inventory, Settings, Save Manager, and Character Creation now scroll smoothly with a `220 ms` debounce guard against click-through, submenu bounce, and Cancel loops, plus a persistent floating `☰` toggle fallback even when hiding the bottom menu bar.
  - **Touch `Look 🔍` Cursor, HUD Portrait Tap & World Atlas 2-Tap**: Added an on-screen `Look 🔍` pill to steer the yellow inspection cursor via the D-Pad (`✓` confirm / `Inspect ☰` menu), tapping the top-left HUD portrait plaque opens Status Profile (`f`), and `Safe 2-Tap Confirm` now applies to both adjacent tiles and World Atlas travel.
  - **Title-Screen Discord Button, Weaver `Reset History` & Progression Balance**: Added a **Join Discord** button (`https://discord.gg/2wW9WBNRtT`) on the Title Screen, a **Reset History** button in World History Weaver, decoupled `Reroll World` from customized portraits, and enforced Foundation/Body/Soul/Rep/Deed requirements on Sect Founding plus material/tile rules on Architect Mode structures.
- **Multi-Slot Save Manager (`Load & Manage Saves` on Main Menu + `Saves` In-Game)**: You can now browse and load **whichever save you want** directly from the Title Screen or pause menu on both PC and mobile! Every save card shows your **Character Name**, **Realm**, **Location**, **Day/Turn**, **Timestamp**, and **Game Version badge (`[v0.5.11]` or `[Legacy <=v0.5.10]`)**.
- **Separate Travel Autosave + Quicksave (`F2`) + Protected `[LOCKED]` Copies**: Traveling between regions, floors, or the Overworld now writes to a separate `autosave.json` slot without touching your manual saves. Anytime in-game or in the Save Manager, you can save or click **`Copy & Lock`** to create a **`[LOCKED]` Protected Copy**—neither `F2` Quicksave, Autosave, nor accidental Delete can overwrite or remove a locked slot unless you explicitly unlock it first.
- **Cross-Version Save Compatibility & Save Transfer Across Updates**: Saves now persist in Godot's unified `user://saves/` folder across all platforms (and Desktop automatically imports any older portable `saves/` files), Android APKs now use a permanent release signing key so future APK updates keep your mobile saves intact, and older save formats migrate forward gracefully without breaking when new systems are added or optional mods change.
- **Scalable Technique & Action Bar (`70%–160%`) on All Platforms**: You can resize the bottom-right Technique Hotbar (`[1]..[8]`) and Action Drawer on **both Desktop and Mobile** via **Settings -> Windows & HUD** or directly using the compact **`- / 100% / +`** buttons inside the expanded `☰ Menus` drawer.
- **Tutorial Academy Display & Selection Fix**: Fixed a build/script layout mismatch that caused Tutorial Academy chapter details to display blank or fail to select cleanly.
- **Universal Draggable Windows & Non-Overlapping Spots**: Drag **Crafting (`r`)**, **Action Menus (`v`, `F9`)**, **Inventory (`i`)**, **Status Profile (`f`)**, **Save Manager**, **Settings**, **World Atlas (`Shift+M`)**, **Dao Compendium (`?`)**, **Tutorial Help Banner**, and HUD plaques by their `⠿` grip bar with mouse or 1-finger touch, save window positions automatically, and keep Crafting in Left-Middle clear of the Tutorial Help Banner.
- **Separate Mobile D-Pad Size (`60%–160%`) & 5-Tab Settings**: Added D-Pad size/opacity/left-right swap sliders, custom long-press delay, haptics, HUD opacity, Chronicle log sizing, map tile grid, combat flash toggle, Auto-Explore pause rules (`Harvestables / Neutral NPCs`), Turbo speed, and readable `What's New` Patch Notes.

---

### What's Next — Next Major Update Preview & Expanded Roadmap!
For my **next major update**, I'm planning to overhaul the core gameplay popups into **dedicated, full-featured graphical system windows** (inspired by the 6-tab *Elin*-style Status Screen) plus an **Inventory Revamp** so you don't have to scroll long numbered lists:
- **Dedicated Crafting & Refinement Studio (`r`)**, **Cultivation & Meridians Window (`v`)**, **Five-Element Alchemy Cauldron & Fabao Forge (`Shift+N`)**, **Dual-Pane Trade & Bulletin Boards**, and **Dongfu Architect Brush Palette (`F9`)**.
- **Inventory Revamp & Spatial Storage Rings (*Chuwu Jie*)**: Upgraded graphical inventory tabs/filters alongside realm-tiered **Storage Rings**, **Cosmos Pouches (*Qiankun Dai*)**, lootable enemy Storage Rings, and specialized auto-sorting **Herb Satchels, Pill Gourds, Spirit-Beast Bags, and Sword Boxes**.
- **Expanded *Elin*-Style Life Skills**: Organic learn-by-living skills like Cooking, Fishing, Farming & Herb Gardening, Music/Guqin Performance, Pickpocketing, Appraisal, Weightlifting, Faith Offerings, and Dream-Cultivation.
- **Updated Pixel Art, Deeper World Creation & Wackier Chaos**: Higher-detail sprites and regional tilesets, richer pre-embark World Forge dials, runaway sentient pills, jealous sword spirits, Tribulation lightning-rod arrays, and the *Biaoju* Mercenary Guild!

---

*Check out my separate **Dev's Thoughts** post for a more personal look at where I want to take Xianlu next, and please drop any bug reports or wild ideas in the comments below or [join the Xianlu Discord](https://discord.gg/2wW9WBNRtT)—I read everything!*
