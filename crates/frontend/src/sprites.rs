//! Engine-agnostic palette-indexed sprite library with modifier hooks (overlay & tint).
//!
//! Every `mods/<mod>/sprites/*.png` is loaded once (`core` first, then alphabetical) and
//! quantized to slots `0..=31` of the `reference` palette. The Godot front-end draws an
//! index-encoded image (`R = G = B = slot`, `A = 255` or `0`) and recolors it per-pixel on the
//! GPU with the active biome's 32-color palette shader.

use sim_core::content::{CORE_MOD, Rgb8};
use std::collections::BTreeMap;
use std::path::Path;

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

impl SpriteIndexLibrary {
    /// Load every mod's sprites (`core` first, then alphabetical; later mods override).
    pub fn load(mods_dir: &Path, reference: &[Rgb8]) -> Self {
        let mut library = Self::default();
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
                match image::open(&path) {
                    Ok(img) => {
                        let rgba = img.to_rgba8();
                        let pixels = rgba.pixels().map(|p| quantize(p.0, reference)).collect();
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

        // Tint modifiers shift organic/skin or highlight slots cleanly inside the 32-color ramp.
        for tag in sprite_tags {
            if let Some(ramp_str) = tag.strip_prefix("cloth_ramp_")
                && let Ok(ramp_idx) = ramp_str.parse::<usize>()
            {
                let target_ramp: [u8; 4] = match ramp_idx % 6 {
                    0 => [12, 13, 14, 15], // jade-sage default
                    1 => [24, 25, 26, 27], // azure silk
                    2 => [20, 21, 22, 23], // crimson cloud
                    3 => [16, 17, 18, 19], // earthen ink
                    4 => [8, 9, 10, 11],   // iron dusk
                    _ => [28, 29, 30, 31], // imperial gold-amber
                };
                for px in &mut pixels {
                    if let Some(s) = *px
                        && (12..=15).contains(&s)
                    {
                        *px = Some(target_ramp[(s - 12) as usize]);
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
    let dist = |c: &Rgb8| {
        let (dr, dg, db) = (c.r as i32 - rgba[0] as i32, c.g as i32 - rgba[1] as i32, c.b as i32 - rgba[2] as i32);
        // Weighted for perceived brightness.
        2 * dr * dr + 4 * dg * dg + 3 * db * db
    };
    reference.iter().enumerate().min_by_key(|(_, c)| dist(c)).map(|(i, _)| i as u8)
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
    }
}
