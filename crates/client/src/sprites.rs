//! Palette-indexed sprites.
//!
//! Every `mods/<mod>/sprites/*.png` is loaded once and each pixel is snapped to the nearest
//! color of the `reference` palette, storing only the *slot* (0-31). Whenever the active biome
//! changes, textures are rebuilt by painting each slot with that biome's color. Result: one
//! sprite recolours per biome, and no sprite can ever use a color outside the biome palette.
//!
//! A sprite's key is its file name without extension; later mods override earlier ones.

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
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

#[derive(Resource, Default)]
pub struct SpriteLibrary {
    sources: BTreeMap<String, IndexedSprite>,
    textures: BTreeMap<String, Handle<Image>>,
    built_for_generation: Option<u64>,
    /// Problems found while loading (unreadable files etc.), reported at startup.
    pub problems: Vec<String>,
}

impl SpriteLibrary {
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

    /// Texture for `key` in the current biome palette, if such a sprite exists.
    pub fn get(&self, key: &str) -> Option<Handle<Image>> {
        self.textures.get(key).cloned()
    }

    /// First existing key among `keys`.
    pub fn first(&self, keys: &[&str]) -> Option<Handle<Image>> {
        keys.iter().find_map(|k| self.get(k))
    }

    /// Repaint all sprites with `palette` (once per world generation).
    pub fn rebuild(&mut self, generation: u64, palette: &[Rgb8], images: &mut Assets<Image>) {
        if self.built_for_generation == Some(generation) {
            return;
        }
        self.built_for_generation = Some(generation);
        for handle in std::mem::take(&mut self.textures).into_values() {
            images.remove(&handle);
        }
        for (key, sprite) in &self.sources {
            let mut data = Vec::with_capacity(sprite.pixels.len() * 4);
            for px in &sprite.pixels {
                match px.and_then(|slot| palette.get(slot as usize)) {
                    Some(c) => data.extend_from_slice(&[c.r, c.g, c.b, 255]),
                    None => data.extend_from_slice(&[0, 0, 0, 0]),
                }
            }
            let mut image = Image::new(
                Extent3d { width: sprite.width, height: sprite.height, depth_or_array_layers: 1 },
                TextureDimension::D2,
                data,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::default(),
            );
            image.sampler = ImageSampler::nearest();
            self.textures.insert(key.clone(), images.add(image));
        }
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

/// Keep textures in sync with the active biome.
pub fn rebuild_sprite_textures(
    game: Res<crate::game::Game>,
    mut library: ResMut<SpriteLibrary>,
    mut images: ResMut<Assets<Image>>,
) {
    let generation = game.generation;
    let palette = game.sim.biome().palette.clone();
    library.rebuild(generation, &palette, &mut images);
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
}
