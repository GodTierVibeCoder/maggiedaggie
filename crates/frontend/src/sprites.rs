//! Engine-agnostic palette-indexed sprite library with modifier hooks (overlay & tint).
//!
//! Every `mods/<mod>/sprites/*.png` is loaded once (`core` first, then alphabetical) and
//! quantized to slots `0..=31` of the `reference` palette. The Godot front-end draws an
//! index-encoded image (`R = G = B = slot`, `A = 255` or `0`) and recolors it per-pixel on the
//! GPU with the active biome's 32-color palette shader.

use sim_core::content::{CORE_MOD, Rgb8};
use std::collections::BTreeMap;
use std::path::Path;

mod embedded_sprites {
    include!(concat!(env!("OUT_DIR"), "/embedded_sprites.rs"));
}

/// A sprite stored as palette slots (`None` = transparent).
#[derive(Debug, Clone)]
pub struct IndexedSprite {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<Option<u8>>,
}

#[derive(Debug, Clone, Default)]
pub struct SpriteIndexLibrary {
    sources: BTreeMap<String, IndexedSprite>,
    /// Problems found while loading (unreadable files etc.), reported at startup.
    pub problems: Vec<String>,
}

fn embedded_core_bytes(key: &str) -> Option<&'static [u8]> {
    embedded_sprites::EMBEDDED_CORE_SPRITES
        .binary_search_by_key(&key, |&(k, _)| k)
        .ok()
        .map(|i| embedded_sprites::EMBEDDED_CORE_SPRITES[i].1)
        .or_else(|| {
            embedded_sprites::EMBEDDED_CORE_SPRITES
                .iter()
                .find_map(|&(k, b)| (k == key).then_some(b))
        })
}

fn quantize_rgba_image(rgba: &image::RgbaImage, reference: &[Rgb8]) -> Vec<Option<u8>> {
    let mut out = Vec::with_capacity((rgba.width() * rgba.height()) as usize);
    let mut cache: std::collections::HashMap<[u8; 4], Option<u8>> = std::collections::HashMap::with_capacity(64);
    let mut last: Option<([u8; 4], Option<u8>)> = None;
    for p in rgba.pixels() {
        let px = p.0;
        let slot = match last {
            Some((prev, cached)) if prev == px => cached,
            _ => {
                let q = *cache.entry(px).or_insert_with(|| quantize(px, reference));
                last = Some((px, q));
                q
            }
        };
        out.push(slot);
    }
    out
}

impl SpriteIndexLibrary {
    /// Decode compile-time embedded `mods/core/sprites/*.png` directly into palette indices.
    pub fn load_embedded(reference: &[Rgb8]) -> Self {
        let mut library = Self::default();
        for &(key, bytes) in embedded_sprites::EMBEDDED_CORE_SPRITES {
            match image::load_from_memory_with_format(bytes, image::ImageFormat::Png) {
                Ok(img) => {
                    let rgba = img.to_rgba8();
                    let pixels = quantize_rgba_image(&rgba, reference);
                    library
                        .sources
                        .insert(key.to_string(), IndexedSprite { width: rgba.width(), height: rgba.height(), pixels });
                }
                Err(e) => library.problems.push(format!("embedded sprites/{key}.png: {e}")),
            }
        }
        library
    }

    /// Load every mod's sprites (`embedded core` baseline, overlaid by disk `core` then alphabetical user mods).
    pub fn load(mods_dir: &Path, reference: &[Rgb8]) -> Self {
        let mut library = Self::load_embedded(reference);
        if mods_dir.as_os_str().is_empty() {
            return library;
        }
        let Ok(entries) = std::fs::read_dir(mods_dir) else { return library };
        let mut mods: Vec<(String, std::path::PathBuf)> = entries
            .filter_map(Result::ok)
            .filter(|e| e.path().is_dir())
            .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
            .collect();
        mods.sort_by(|(a, _), (b, _)| (a != CORE_MOD, a).cmp(&(b != CORE_MOD, b)));

        for (mod_name, dir) in mods {
            let Ok(files) = std::fs::read_dir(dir.join("sprites")) else { continue };
            let mut files: Vec<_> = files
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")))
                .collect();
            files.sort();
            for path in files {
                let key = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let bytes = match std::fs::read(&path) {
                    Ok(b) => b,
                    Err(e) => {
                        library.problems.push(format!("mods/{mod_name}/sprites/{key}.png: {e}"));
                        continue;
                    }
                };
                if mod_name == CORE_MOD && embedded_core_bytes(&key) == Some(bytes.as_slice()) {
                    continue;
                }
                match image::load_from_memory(&bytes) {
                    Ok(img) => {
                        let rgba = img.to_rgba8();
                        let pixels = quantize_rgba_image(&rgba, reference);
                        library
                            .sources
                            .insert(key, IndexedSprite { width: rgba.width(), height: rgba.height(), pixels });
                    }
                    Err(e) => library.problems.push(format!("mods/{mod_name}/sprites/{key}.png: {e}")),
                }
            }
        }
        library
    }

    pub fn len(&self) -> usize {
        self.sources.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sources.is_empty()
    }

    pub fn has(&self, key: &str) -> bool {
        self.sources.contains_key(key)
    }

    pub fn first_key<'a>(&self, keys: &'a [&str]) -> Option<&'a str> {
        keys.iter().copied().find(|k| self.has(k))
    }

    /// Encode `key` (plus any matching overlay/tint sprite modifiers) as an RGBA8 index image
    /// where `R = G = B = slot` (`0..=31`) and `A = 255` (`0` when transparent).
    pub fn index_rgba(&self, key: &str, sprite_tags: &[String]) -> Option<(u32, u32, Vec<u8>)> {
        let base = self.sources.get(key)?;
        let mut pixels = base.pixels.clone();

        // Tint modifiers shift cloth garments & humanoid skin tones cleanly inside the 32-color ramp.
        for tag in sprite_tags {
            if let Some(ramp_str) = tag.strip_prefix("cloth_ramp_")
                && let Ok(ramp_idx) = ramp_str.parse::<usize>()
            {
                let target_ramp: [u8; 4] = match ramp_idx % 7 {
                    0 => [5, 6, 7, 14],     // indigo-azure cloth
                    1 => [24, 25, 26, 27],  // crimson cloud
                    2 => [16, 17, 18, 19],  // emerald jade
                    3 => [12, 13, 14, 15],  // amethyst-violet
                    4 => [13, 14, 15, 31],  // spirit frost
                    5 => [10, 28, 29, 31],  // imperial gold-amber
                    _ => [8, 9, 10, 11],    // earthen ink / dusk slate
                };
                for px in &mut pixels {
                    if let Some(s) = *px
                        && (12..=15).contains(&s)
                    {
                        *px = Some(target_ramp[(s - 12) as usize]);
                    }
                }
            }
            if let Some(mat_str) = tag.strip_prefix("mat_ramp_")
                && let Ok(mat_idx) = mat_str.parse::<usize>()
            {
                let target_ramp: [u8; 4] = match mat_idx % 10 {
                    0 => [9, 10, 11, 28],   // Pine / Timber wood
                    1 => [16, 18, 20, 22],  // Spirit-Bamboo
                    2 => [24, 25, 26, 28],  // Ironwood / Red lacquer
                    3 => [10, 11, 28, 29],  // Sandstone / Amber clay
                    4 => [13, 14, 15, 31],  // Limestone / Marble
                    5 => [1, 2, 4, 6],      // Basalt / Obsidian slate
                    6 => [4, 6, 14, 30],    // Iron / Star-Iron
                    7 => [8, 28, 29, 31],   // Bronze / Copper
                    8 => [17, 19, 21, 23],  // Spirit-Jade / Frost-Jade
                    _ => [12, 13, 14, 15],  // Spirit-Silk / Amethyst
                };
                for px in &mut pixels {
                    if let Some(s) = *px
                        && (12..=15).contains(&s)
                    {
                        *px = Some(target_ramp[(s - 12) as usize]);
                    }
                }
            }
            if base.width == 48
                && base.height == 48
                && let Some(skin_str) = tag.strip_prefix("skin_ramp_")
                && let Ok(skin_idx) = skin_str.parse::<usize>()
            {
                let target_skin: [u8; 3] = match skin_idx % 7 {
                    0 => [28, 31, 31], // fair porcelain
                    1 => [28, 29, 31], // warm bronze / honey
                    2 => [9, 11, 28],  // deep amber
                    3 => [22, 23, 30], // yin ghost frost
                    4 => [18, 20, 22], // plant spirit jade
                    5 => [10, 28, 29], // automaton bronze
                    _ => [13, 14, 15], // stone/sword spirit
                };
                for (idx, px) in pixels.iter_mut().enumerate() {
                    let x = idx as u32 % base.width;
                    let y = idx as u32 / base.width;
                    let is_eye_sparkle = (x == 21 || x == 26) && y == 12;
                    let in_head = (7..=20).contains(&y) && (16..=32).contains(&x);
                    let in_hand = (29..=33).contains(&y) && !(19..=29).contains(&x);
                    if !is_eye_sparkle
                        && (in_head || in_hand)
                        && let Some(s) = *px
                    {
                        match s {
                            28 => *px = Some(target_skin[0]),
                            29 => *px = Some(target_skin[1]),
                            31 => *px = Some(target_skin[2]),
                            _ => {}
                        }
                    }
                }
            }
            match tag.as_str() {
                "bronze_skin_tint" => {
                    for px in &mut pixels {
                        if matches!(px, Some(22..=23 | 31)) {
                            *px = Some(19); // jade-bronze sheen
                        }
                    }
                }
                "withered_tint" => {
                    for px in &mut pixels {
                        if matches!(px, Some(31)) {
                            *px = Some(13); // ash-pale hollow
                        }
                    }
                }
                "eye_tint" => {
                    for px in &mut pixels {
                        if *px == Some(30) {
                            *px = Some(23); // ghost-pale eyes
                        }
                    }
                }
                _ => {}
            }
            // Overlay / sub-sprite modifier if matching artwork exists (e.g. `overlay_extra_arm`).
            for candidate in [tag.as_str(), &format!("overlay_{tag}")] {
                if let Some(overlay) = self.sources.get(candidate)
                    && overlay.width == base.width
                    && overlay.height == base.height
                {
                    for (dst, src) in pixels.iter_mut().zip(&overlay.pixels) {
                        if src.is_some() {
                            *dst = *src;
                        }
                    }
                }
            }
        }

        let mut rgba = Vec::with_capacity(pixels.len() * 4);
        for px in pixels {
            match px {
                Some(slot) => rgba.extend_from_slice(&[slot, slot, slot, 255]),
                None => rgba.extend_from_slice(&[0, 0, 0, 0]),
            }
        }
        Some((base.width, base.height, rgba))
    }

    #[cfg(test)]
    pub(crate) fn insert_test(&mut self, key: &str, sprite: IndexedSprite) {
        self.sources.insert(key.to_string(), sprite);
    }
}

/// Nearest reference-palette slot for an RGBA pixel; mostly-transparent pixels stay transparent.
pub fn quantize(rgba: [u8; 4], reference: &[Rgb8]) -> Option<u8> {
    if rgba[3] < 128 {
        return None;
    }
    let mut best_i: Option<u8> = None;
    let mut best_d = i32::MAX;
    for (i, c) in reference.iter().enumerate() {
        let dr = c.r as i32 - rgba[0] as i32;
        let dg = c.g as i32 - rgba[1] as i32;
        let db = c.b as i32 - rgba[2] as i32;
        let d = 2 * dr * dr + 4 * dg * dg + 3 * db * db;
        if d == 0 {
            return Some(i as u8);
        }
        if d < best_d {
            best_d = d;
            best_i = Some(i as u8);
        }
    }
    best_i
}

/// Hydrate any `PortraitPartDef.png` external `96x96` pixel-art PNG layers against the active
/// portrait palette (`content.portrait_style.palette`). Missing files are skipped gracefully.
pub fn hydrate_external_portrait_pngs(mods_dir: &Path, content: &mut sim_core::content::ContentRegistry) {
    if mods_dir.as_os_str().is_empty() {
        return;
    }
    let Some(palette) = content.portrait_style.as_ref().map(|s| s.palette.clone()) else {
        return;
    };
    if palette.is_empty() {
        return;
    }
    for part in content.portrait_parts.values_mut() {
        if part.png_pixels.is_some() {
            continue;
        }
        let Some(rel) = part.png.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let candidates = [
            mods_dir.join(&part.source).join(rel),
            mods_dir.join(CORE_MOD).join(rel),
            mods_dir.join(rel),
        ];
        let Some(path) = candidates.into_iter().find(|p| p.is_file()) else {
            continue;
        };
        let Ok(img) = image::open(&path) else {
            continue;
        };
        let rgba = img.to_rgba8();
        let rgba96 = if rgba.width() == 96 && rgba.height() == 96 {
            rgba
        } else {
            image::imageops::resize(&rgba, 96, 96, image::imageops::FilterType::Nearest)
        };
        part.png_pixels = Some((rgba96.width(), rgba96.height(), quantize_rgba_image(&rgba96, &palette)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette() -> Vec<Rgb8> {
        vec![Rgb8 { r: 0, g: 0, b: 0 }, Rgb8 { r: 255, g: 0, b: 0 }, Rgb8 { r: 250, g: 250, b: 250 }]
    }

    #[test]
    fn exact_colors_map_to_their_slot() {
        assert_eq!(quantize([255, 0, 0, 255], &palette()), Some(1));
        assert_eq!(quantize([250, 250, 250, 255], &palette()), Some(2));
    }

    #[test]
    fn off_palette_colors_snap_to_nearest() {
        assert_eq!(quantize([200, 30, 20, 255], &palette()), Some(1));
        assert_eq!(quantize([20, 20, 25, 255], &palette()), Some(0));
    }

    #[test]
    fn transparent_pixels_stay_transparent() {
        assert_eq!(quantize([255, 0, 0, 10], &palette()), None);
    }

    #[test]
    fn sprite_modifier_overlays_and_tints_apply_cleanly() {
        let mut lib = SpriteIndexLibrary::default();
        lib.insert_test("wanderer", IndexedSprite { width: 2, height: 1, pixels: vec![Some(31), None] });
        lib.insert_test("overlay_extra_arm", IndexedSprite { width: 2, height: 1, pixels: vec![None, Some(28)] });

        let (w, h, rgba) = lib.index_rgba("wanderer", &["bronze_skin_tint".into(), "extra_arm".into()]).unwrap();
        assert_eq!((w, h), (2, 1));
        assert_eq!(&rgba[0..4], &[19, 19, 19, 255]);
        assert_eq!(&rgba[4..8], &[28, 28, 28, 255]);
    }

    #[test]
    fn cloth_and_skin_ramps_apply_to_humanoid_sprites_without_touching_eye_sparkle() {
        let mut lib = SpriteIndexLibrary::default();
        let mut pixels = vec![None; 48 * 48];
        // Garment pixel at (24, 24) using slot 12 -> cloth_ramp_1 sets [24,25,26,27] -> 24
        pixels[24 * 48 + 24] = Some(12);
        // Face pixel at (24, 13) using slot 29 -> skin_ramp_2 [9, 11, 28] -> 11
        pixels[13 * 48 + 24] = Some(29);
        // Eye sparkle at (21, 12) using slot 31 -> must remain 31
        pixels[12 * 48 + 21] = Some(31);
        lib.insert_test("wanderer", IndexedSprite { width: 48, height: 48, pixels });

        let (_, _, rgba) = lib.index_rgba("wanderer", &["cloth_ramp_1".into(), "skin_ramp_2".into()]).unwrap();
        assert_eq!(rgba[(24 * 48 + 24) * 4], 24);
        assert_eq!(rgba[(13 * 48 + 24) * 4], 11);
        assert_eq!(rgba[(12 * 48 + 21) * 4], 31);
    }

    #[test]
    fn every_core_biome_creature_and_item_resolves_a_pixel_art_sprite() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let content = sim_core::load_mods_dir(&mods_dir).unwrap();
        let reference = content.palettes.get(sim_core::content::REFERENCE_PALETTE).unwrap();
        let lib = SpriteIndexLibrary::load(&mods_dir, &reference.colors);
        assert!(lib.problems.is_empty(), "sprite load errors: {:?}", lib.problems);

        for req in ["floor", "wall", "stairs_down", "stairs_up", "corpse", "commander_cursor"] {
            assert!(lib.has(req), "missing core shared sprite `{req}`");
        }
        for biome in content.biomes.values() {
            assert!(lib.has(&format!("{}_floor", biome.id)), "biome `{}` missing `{}_floor` sprite", biome.id, biome.id);
            assert!(lib.has(&format!("{}_wall", biome.id)), "biome `{}` missing `{}_wall` sprite", biome.id, biome.id);
        }
        for creature in content.creatures.values() {
            let key = creature.sprite.as_deref().unwrap_or(&creature.id);
            assert!(lib.has(key), "creature `{}` missing sprite `{key}`", creature.id);
        }
        for item in content.items.values() {
            let key = item.sprite.as_deref().unwrap_or(&item.id);
            assert!(lib.has(key), "item `{}` missing sprite `{key}`", item.id);
        }
        for furn in content.furniture.values() {
            assert!(lib.has(&furn.sprite), "furniture `{}` missing sprite `{}`", furn.id, furn.sprite);
        }
        for arch_tile in [
            "tile_window",
            "tile_paved_road",
            "tile_wood_floor",
            "tile_jade_floor",
            "tile_bridge",
            "tile_canal_water",
            "tile_swift_river",
            "tile_hot_spring",
        ] {
            assert!(lib.has(arch_tile), "missing architectural tile sprite `{arch_tile}`");
        }
        let embedded = SpriteIndexLibrary::load_embedded(&reference.colors);
        assert!(embedded.problems.is_empty(), "embedded sprite load errors: {:?}", embedded.problems);
        for phase6_sp in [
            "merchant",
            "herbalist",
            "blacksmith",
            "shadow_broker",
            "monastic_monk",
            "beggar_gaibang",
            "tavern_innkeeper",
            "wandering_physician",
            "node_herb_patch",
            "node_fishing_spot",
            "spirit_crop_sprout",
            "furn_straw_bed",
            "furn_lattice_door",
            "furn_stone_lock",
            "masked_cutthroat",
            "masked_elder_assassin",
            "sealed_ancient_cultivator",
            "monastic_disciple",
            "beggar_disciple",
            "ow_market_town",
            "ow_secret_realm",
            "ow_forbidden_ground",
            "ow_monastery",
            "ow_beggar_camp",
            "ow_village",
            "ow_bandit_stronghold",
            "ow_dongfu_estate",
            "ow_herb_valley",
            "ow_dragon_vein",
            "ow_ancient_tomb",
            "ow_qiyu_stele",
            "ow_sealed_ruin",
            "ow_spirit_valley",
            "ow_bandit_raiders",
            "ow_sect_patrol",
            "ow_nemesis_hunter",
            "furn_alarm_gong",
            "constable_catcher",
            "furn_vanity_mirror",
        ] {
            assert!(embedded.has(phase6_sp), "missing embedded revamped sprite `{phase6_sp}`");
        }
        // Assert every non-terrain overworld landmark/unit has transparent corner pixels (no green-box backgrounds!).
        for ow_lm in [
            "ow_market_town",
            "ow_secret_realm",
            "ow_forbidden_ground",
            "ow_monastery",
            "ow_beggar_camp",
            "ow_village",
            "ow_bandit_stronghold",
            "ow_dongfu_estate",
            "ow_herb_valley",
            "ow_dragon_vein",
            "ow_ancient_tomb",
            "ow_qiyu_stele",
            "ow_sealed_ruin",
            "ow_bandit_raiders",
            "ow_sect_patrol",
            "ow_nemesis_hunter",
            "ow_capital_palace",
            "ow_capital_gate",
            "ow_capital_ministry",
            "ow_capital_tower",
            "ow_sect_gate",
            "ow_sect_hall",
            "ow_sect_forge_pill",
            "ow_sect_quarters",
            "ow_bandit_bastion",
            "ow_immortal_palace",
        ] {
            let (_, _, rgba) = embedded.index_rgba(ow_lm, &[]).unwrap();
            assert_eq!(rgba[3], 0, "overworld landmark `{ow_lm}` must have transparent top-left background");
        }
        // Assert all 10 OverworldTerrain base tiles are fully opaque at their corners (no dark void frames).
        for ow_tr in [
            "ow_plains",
            "ow_bamboo_forest",
            "ow_spirit_marsh",
            "ow_river",
            "ow_deep_water",
            "ow_hills",
            "ow_high_peaks",
            "ow_snow_peaks",
            "ow_spirit_valley",
            "ow_road",
        ] {
            let (_, _, rgba) = embedded.index_rgba(ow_tr, &[]).unwrap();
            assert_eq!(rgba[3], 255, "overworld terrain `{ow_tr}` must have opaque top-left corner");
        }
    }

    #[test]
    fn disk_load_deduplicates_embedded_core_and_honors_custom_overrides() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let content = sim_core::load_mods_dir(&mods_dir).unwrap();
        let reference = content.palettes.get(sim_core::content::REFERENCE_PALETTE).unwrap();
        let embedded = SpriteIndexLibrary::load_embedded(&reference.colors);
        let disk_loaded = SpriteIndexLibrary::load(&mods_dir, &reference.colors);
        assert_eq!(disk_loaded.len(), embedded.len());
        assert!(disk_loaded.problems.is_empty(), "{:?}", disk_loaded.problems);

        // Build a temp mod directory overriding with a custom 2x2 PNG.
        let tmp = std::env::temp_dir().join("xianlu_sprite_dedup_test");
        let _ = std::fs::remove_dir_all(&tmp);
        let sp_dir = tmp.join("zz_custom_test/sprites");
        std::fs::create_dir_all(&sp_dir).unwrap();
        let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 255, 255, 255]));
        img.save(sp_dir.join("custom_override_test.png")).unwrap();

        let with_mod = SpriteIndexLibrary::load(&tmp, &reference.colors);
        assert!(with_mod.has("custom_override_test"));
        assert!(with_mod.len() > embedded.len());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
