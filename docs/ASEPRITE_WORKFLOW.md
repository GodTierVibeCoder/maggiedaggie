# Aseprite Sprite & Portrait Workflow

Xianlu supports two-way editing with Aseprite (`1.3.x+`) using the exact same 32-color `reference` palette, 64-color portrait palette, and biome palettes defined in `mods/core/*.toml`. All `485` core sprites (including `96x96` `2x2` apex bosses, character overlays, and `9-slice` UI frames) are authored through this pipeline.

## 1. One-Command Setup

Run once (and again anytime you edit `palettes.toml`, `portraits.toml`, or `biomes.toml`):

```powershell
powershell -ExecutionPolicy Bypass -File scripts/aseprite_setup.ps1
```

This does four things:
1. Syncs `mods/core/palettes.toml`, `mods/core/portraits.toml`, and `mods/core/biomes.toml` into `art/palettes/` (`.gpl` files plus `xianlu_palettes.lua`).
2. Installs the `xianlu-palettes` extension under `%APPDATA%\Aseprite\extensions\xianlu-palettes\`.
3. Installs interactive scripts into `%APPDATA%\Aseprite\scripts\Xianlu\`.
4. Creates reusable layered templates in `art/aseprite/` (`_template_48x48.aseprite` and `_template_96x96_portrait.aseprite`).

If Aseprite was already open during setup, click `File -> Scripts -> Rescan Scripts Folder` (or restart Aseprite).

## 2. Inside the Aseprite UI

- **Palettes:** Open the Palette Options menu -> `Presets`:
  - `Xianlu 32 Reference` (standard game tiles, items, entities, bosses)
  - `Xianlu 64 Portraits` (`96x96` portrait parts)
  - `Xianlu Biome: <Biome Name>` (every biome from `mods/core/biomes.toml`)
- **Scripts** (`File -> Scripts -> Xianlu`):
  - `New Xianlu Sprite`: creates a layered file (`Sketch (Hidden)`, `Outline`, `Shadows`, `Base`, `Highlights`, `Glow`) with the right grid and palette.
  - `Export to Xianlu Game`: snaps visible non-guide layers to exact Xianlu palette colors, writes `mods/core/sprites/<name>.png` (or `mods/core/portraits/<name>.png`), and optionally saves an editable copy in `art/aseprite/<name>.aseprite`.
  - `Preview Biome Palette`: opens a non-destructive preview tab recolored into any biome's 32-color palette.
  - `Snap to Xianlu 32-Color Palette`: quantizes the active cel or all visible cels to exact reference slots with binary alpha.
  - `Add Slot-0 Ink Outline`: generates a 4-neighbor `#0b0a12` outline on an `Outline` layer beneath `Base`.

Layers whose names start with `Sketch` or `Guide` are ignored during export, so you can keep rough linework right inside your `.aseprite` source file.

## 3. UI 9-Slice Frames & Title Art

The 5-material dark-mode pixel UI (`lacquer`, `silk`, `jade`, `vermilion`, `obsidian` outer frames, cards, button states, and `chop_seal`) and the `320x180` animated twilight title panorama live under `art/aseprite/` and build scripts in `scripts/aseprite/` (such as `build_phase16_ui_frames.lua` and `build_phase17_title_art.lua`).

## 4. CLI Workflows

### Import an existing sprite for hand-editing
```powershell
powershell -ExecutionPolicy Bypass -File scripts/aseprite_export.ps1 -Import starfall_heaven_jian -Open
```
This splits slot-0 ink pixels onto `Outline` and remaining pixels onto `Base` inside `art/aseprite/starfall_heaven_jian.aseprite`.

### Export one sprite (or batch-export all)
```powershell
# Single sprite
powershell -ExecutionPolicy Bypass -File scripts/aseprite_export.ps1 -Name starfall_heaven_jian

# Overworld landmark with transparent top-left corner check
powershell -ExecutionPolicy Bypass -File scripts/aseprite_export.ps1 -Name ow_market_town -RequireTransparentCorner

# Batch-export every non-template file in art/aseprite/
powershell -ExecutionPolicy Bypass -File scripts/aseprite_export.ps1
```

### Convert external concept art to Xianlu palette
Note: Aseprite requires `--script-param` arguments **before** `--script`.
```powershell
& "C:\Program Files\Aseprite\Aseprite.exe" -b `
  --script-param in=concept.png `
  --script-param out=art/aseprite/new_relic.aseprite `
  --script-param width=48 `
  --script-param height=48 `
  --script-param mode=reference `
  --script-param outline=true `
  --script scripts/aseprite/cli/quantize_to_xianlu.lua
```

### Resync palettes after editing TOML
```powershell
python scripts/aseprite_sync_palettes.py
```

## 5. Interaction with `sprite_tool`

`crates/sprite_tool` automatically detects editable sources in `art/aseprite/<name>.aseprite` (or `.ase`). Whenever an Aseprite source exists for a sprite, `sprite_tool` preserves its exported `mods/core/sprites/<name>.png` instead of overwriting it from `art/sprites/<name>.txt`, and still includes it on biome preview sheets.

Remember: `crates/frontend/build.rs` embeds every `.png` inside `mods/core/sprites/` at compile time, so keep scratch exports outside that folder.
