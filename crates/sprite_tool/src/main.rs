//! Sprite compiler.
//!
//! Reads `art/sprites/*.txt` text grids and writes `mods/core/sprites/<name>.png` using the
//! `reference` palette, plus `art/preview_<biome>.png` contact sheets showing every sprite
//! recoloured with each biome's palette.
//!
//! Text format: one row per line, one character per pixel.
//! `.` = transparent, `0`-`9` = palette slots 0-9, `a`-`v` = slots 10-31.
//! Lines starting with `#` are comments. All rows of a sprite must have the same width.
//!
//! Usage: `cargo run -p sprite_tool`

use image::{Rgba, RgbaImage};
use sim_core::content::{REFERENCE_PALETTE, Rgb8};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A decoded text sprite: `None` = transparent, `Some(slot)` = palette slot.
struct TextSprite {
    name: String,
    width: u32,
    height: u32,
    pixels: Vec<Option<u8>>,
}

fn slot_of(c: char) -> Option<u8> {
    match c {
        '0'..='9' => Some(c as u8 - b'0'),
        'a'..='v' => Some(c as u8 - b'a' + 10),
        _ => None,
    }
}

fn parse(name: &str, text: &str) -> Result<TextSprite, String> {
    let rows: Vec<&str> = text.lines().map(str::trim_end).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    if rows.is_empty() {
        return Err(format!("{name}: no pixel rows"));
    }
    let width = rows[0].chars().count();
    let mut pixels = Vec::with_capacity(width * rows.len());
    for (y, row) in rows.iter().enumerate() {
        if row.chars().count() != width {
            return Err(format!("{name}: row {y} has {} pixels, expected {width}", row.chars().count()));
        }
        for (x, c) in row.chars().enumerate() {
            match c {
                '.' => pixels.push(None),
                c => pixels.push(Some(slot_of(c).ok_or_else(|| format!("{name}: bad character `{c}` at ({x}, {y})"))?)),
            }
        }
    }
    Ok(TextSprite { name: name.to_string(), width: width as u32, height: rows.len() as u32, pixels })
}

fn quantize_rgba(rgba: [u8; 4], reference: &[Rgb8]) -> Option<u8> {
    if rgba[3] < 128 {
        return None;
    }
    let dist = |c: &Rgb8| {
        let (dr, dg, db) = (c.r as i32 - rgba[0] as i32, c.g as i32 - rgba[1] as i32, c.b as i32 - rgba[2] as i32);
        2 * dr * dr + 4 * dg * dg + 3 * db * db
    };
    reference.iter().enumerate().min_by_key(|(_, c)| dist(c)).map(|(i, _)| i as u8)
}

fn has_aseprite_source(aseprite_dir: &Path, name: &str) -> bool {
    aseprite_dir.join(format!("{name}.aseprite")).is_file() || aseprite_dir.join(format!("{name}.ase")).is_file()
}

fn load_png_as_text_sprite(name: &str, png_path: &Path, reference: &[Rgb8]) -> Result<TextSprite, String> {
    let img = image::open(png_path).map_err(|e| format!("read {}: {e}", png_path.display()))?.to_rgba8();
    let width = img.width();
    let height = img.height();
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for px in img.pixels() {
        pixels.push(quantize_rgba(px.0, reference));
    }
    Ok(TextSprite { name: name.to_string(), width, height, pixels })
}

fn render(sprite: &TextSprite, palette: &[Rgb8]) -> RgbaImage {
    let mut img = RgbaImage::new(sprite.width, sprite.height);
    for (i, px) in sprite.pixels.iter().enumerate() {
        let (x, y) = (i as u32 % sprite.width, i as u32 / sprite.width);
        let color = match px {
            Some(slot) => {
                let c = palette[*slot as usize];
                Rgba([c.r, c.g, c.b, 255])
            }
            None => Rgba([0, 0, 0, 0]),
        };
        img.put_pixel(x, y, color);
    }
    img
}

/// Contact sheet: every sprite scaled ×`scale` on the biome background, in a grid.
fn preview(sprites: &[TextSprite], palette: &[Rgb8], background: Rgb8, scale: u32) -> RgbaImage {
    let max_dim = sprites.iter().map(|s| s.width.max(s.height)).max().unwrap_or(16);
    let scale = if max_dim >= 48 { scale.min(2) } else { scale };
    let cell = max_dim * scale + 8;
    let cols = 8u32;
    let rows = (sprites.len() as u32).div_ceil(cols).max(1);
    let mut sheet = RgbaImage::from_pixel(cols * cell + 8, rows * cell + 8, Rgba([background.r, background.g, background.b, 255]));
    for (i, sprite) in sprites.iter().enumerate() {
        let (ox, oy) = (8 + (i as u32 % cols) * cell, 8 + (i as u32 / cols) * cell);
        for (p, px) in sprite.pixels.iter().enumerate() {
            let Some(slot) = px else { continue };
            let c = palette[*slot as usize];
            let (x, y) = (p as u32 % sprite.width, p as u32 / sprite.width);
            for dy in 0..scale {
                for dx in 0..scale {
                    sheet.put_pixel(ox + x * scale + dx, oy + y * scale + dy, Rgba([c.r, c.g, c.b, 255]));
                }
            }
        }
    }
    sheet
}

fn main() {
    if let Err(e) = run() {
        eprintln!("sprite_tool: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let content = sim_core::load_mods_dir(&root.join("mods")).map_err(|e| e.to_string())?;
    let reference = &content
        .palettes
        .get(REFERENCE_PALETTE)
        .ok_or("mods are missing the `reference` palette (palettes.toml)")?
        .colors;

    let src_dir = root.join("art/sprites");
    let ase_dir = root.join("art/aseprite");
    let out_dir = root.join("mods/core/sprites");
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("create {}: {e}", out_dir.display()))?;

    let mut files: Vec<PathBuf> = std::fs::read_dir(&src_dir)
        .map_err(|e| format!("read {}: {e}", src_dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "txt"))
        .collect();
    files.sort();

    let mut sprites = Vec::new();
    let mut seen_names = BTreeSet::new();
    let mut errors = Vec::new();
    let mut compiled_txt = 0usize;
    let mut aseprite_owned = 0usize;
    for file in &files {
        let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if has_aseprite_source(&ase_dir, &name) {
            let png_path = out_dir.join(format!("{name}.png"));
            if png_path.is_file() {
                match load_png_as_text_sprite(&name, &png_path, reference) {
                    Ok(sprite) => {
                        sprites.push(sprite);
                        seen_names.insert(name);
                        aseprite_owned += 1;
                    }
                    Err(e) => errors.push(e),
                }
            } else {
                seen_names.insert(name);
                aseprite_owned += 1;
            }
            continue;
        }
        let text = std::fs::read_to_string(file).map_err(|e| format!("read {}: {e}", file.display()))?;
        match parse(&name, &text) {
            Ok(sprite) => {
                save(&render(&sprite, reference), &out_dir.join(format!("{}.png", sprite.name)))?;
                seen_names.insert(name);
                sprites.push(sprite);
                compiled_txt += 1;
            }
            Err(e) => errors.push(e),
        }
    }

    if ase_dir.is_dir() {
        let mut ase_files: Vec<PathBuf> = std::fs::read_dir(&ase_dir)
            .map_err(|e| format!("read {}: {e}", ase_dir.display()))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("aseprite") || x.eq_ignore_ascii_case("ase"))
            })
            .collect();
        ase_files.sort();
        for ase_file in ase_files {
            let name = ase_file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            if name.starts_with('_') || seen_names.contains(&name) {
                continue;
            }
            let png_path = out_dir.join(format!("{name}.png"));
            if png_path.is_file() {
                match load_png_as_text_sprite(&name, &png_path, reference) {
                    Ok(sprite) => {
                        sprites.push(sprite);
                        seen_names.insert(name);
                        aseprite_owned += 1;
                    }
                    Err(e) => errors.push(e),
                }
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }

    sprites.sort_by(|a, b| a.name.cmp(&b.name));
    for biome in content.biomes.values() {
        let bg = biome.color(biome.roles.ui_background);
        let path = root.join(format!("art/preview_{}.png", biome.id));
        save(&preview(&sprites, &biome.palette, bg, 4), &path)?;
    }
    println!(
        "compiled {compiled_txt} txt sprites (preserved {aseprite_owned} aseprite-owned) into {}",
        out_dir.display()
    );
    if let Some(style) = &content.portrait_style {
        let path = root.join("art/preview_portraits.png");
        save(&portrait_sheet(&content, style), &path)?;
        println!("wrote portrait preview {}", path.display());
    }
    let icon_txt = root.join("art/icon_32.txt");
    if icon_txt.exists() {
        let text = std::fs::read_to_string(&icon_txt).map_err(|e| format!("read {}: {e}", icon_txt.display()))?;
        let icon_sprite = parse("icon_32", &text)?;
        let small = render(&icon_sprite, reference);
        let tiny_16 = downsample_nearest(&small, 16, 16);
        let mid_48 = resize_nearest(&small, 48, 48);
        let large = upscale_nearest(&small, 8);
        let png_path = root.join("godot/xianlu/icon.png");
        save(&large, &png_path)?;
        let ico_path = root.join("godot/xianlu/icon.ico");
        save_ico(&[&tiny_16, &small, &mid_48, &large], &ico_path)?;
        println!("wrote custom game icon {} & {}", png_path.display(), ico_path.display());
    }
    Ok(())
}

fn downsample_nearest(src: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    resize_nearest(src, w, h)
}

fn resize_nearest(src: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        let sy = (y * src.height()) / h.max(1);
        for x in 0..w {
            let sx = (x * src.width()) / w.max(1);
            out.put_pixel(x, y, *src.get_pixel(sx, sy));
        }
    }
    out
}

fn upscale_nearest(src: &RgbaImage, scale: u32) -> RgbaImage {
    let mut out = RgbaImage::new(src.width() * scale, src.height() * scale);
    for (x, y, px) in src.enumerate_pixels() {
        for dy in 0..scale {
            for dx in 0..scale {
                out.put_pixel(x * scale + dx, y * scale + dy, *px);
            }
        }
    }
    out
}

fn save_ico(images: &[&RgbaImage], path: &Path) -> Result<(), String> {
    let mut encoded: Vec<(u8, u8, Vec<u8>)> = Vec::with_capacity(images.len());
    for img in images {
        let mut cursor = std::io::Cursor::new(Vec::new());
        img.write_to(&mut cursor, image::ImageFormat::Png)
            .map_err(|e| format!("encode ico png: {e}"))?;
        let w = if img.width() >= 256 { 0 } else { img.width() as u8 };
        let h = if img.height() >= 256 { 0 } else { img.height() as u8 };
        encoded.push((w, h, cursor.into_inner()));
    }
    let count = encoded.len() as u16;
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&count.to_le_bytes());
    let mut offset = 6u32 + 16 * encoded.len() as u32;
    for (w, h, bytes) in &encoded {
        out.push(*w);
        out.push(*h);
        out.push(0);
        out.push(0);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += bytes.len() as u32;
    }
    for (_, _, bytes) in encoded {
        out.extend_from_slice(&bytes);
    }
    std::fs::write(path, out).map_err(|e| format!("write {}: {e}", path.display()))
}

/// 8x3 generated portraits at 4x, ages and sexes varied, a few with deviation overlays.
fn portrait_sheet(content: &sim_core::ContentRegistry, style: &sim_core::content::PortraitStyleDef) -> RgbaImage {
    use sim_core::components::StableId;
    use sim_core::content::IntRange;
    const COLS: u32 = 8;
    const ROWS: u32 = 4;
    let scale: u32 = if style.size >= 64 { 2 } else { 4 };
    let cell = style.size * scale + 8;
    let bg = style.palette.get(12).copied().unwrap_or(Rgb8 { r: 40, g: 40, b: 50 });
    let mut sheet = RgbaImage::from_pixel(COLS * cell + 8, ROWS * cell + 8, Rgba([bg.r, bg.g, bg.b, 255]));
    let deviations = ["ghost_sight", "withered_flesh", "bronze_skin", "cracked_meridians"];
    for i in 0..COLS * ROWS {
        let mut rng = sim_core::portrait::persona_rng(7, StableId(i as u64 + 1));
        let persona = sim_core::portrait::roll_persona(&mut rng, IntRange { min: 16, max: 70 });
        let Some(portrait) = sim_core::portrait::generate(content, persona, &mut rng) else { continue };
        let mutations: Vec<String> =
            if i >= COLS * (ROWS - 1) && (i % 2 == 0) { vec![deviations[(i as usize / 2) % 4].to_string()] } else { Vec::new() };
        let Some(image) = sim_core::portrait::compose(content, &portrait, Some(persona), &mutations) else { continue };
        let rgba = image.to_rgba(&style.palette);
        let (ox, oy) = (8 + (i % COLS) * cell, 8 + (i / COLS) * cell);
        for y in 0..image.size {
            for x in 0..image.size {
                let k = ((y * image.size + x) * 4) as usize;
                if rgba[k + 3] == 0 {
                    continue;
                }
                let px = Rgba([rgba[k], rgba[k + 1], rgba[k + 2], 255]);
                for dy in 0..scale {
                    for dx in 0..scale {
                        sheet.put_pixel(ox + x * scale + dx, oy + y * scale + dy, px);
                    }
                }
            }
        }
    }
    sheet
}

fn save(img: &RgbaImage, path: &Path) -> Result<(), String> {
    img.save(path).map_err(|e| format!("write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_palette() -> Vec<Rgb8> {
        vec![
            Rgb8 { r: 11, g: 10, b: 18 },
            Rgb8 { r: 242, g: 200, b: 91 },
            Rgb8 { r: 127, g: 216, b: 232 },
        ]
    }

    #[test]
    fn has_aseprite_source_detects_aseprite_and_ase_files() {
        let tmp = std::env::temp_dir().join("xianlu_sprite_tool_ase_detect");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        assert!(!has_aseprite_source(&tmp, "hero"));
        std::fs::write(tmp.join("hero.aseprite"), b"stub").unwrap();
        assert!(has_aseprite_source(&tmp, "hero"));
        assert!(!has_aseprite_source(&tmp, "villain"));
        std::fs::write(tmp.join("villain.ase"), b"stub").unwrap();
        assert!(has_aseprite_source(&tmp, "villain"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn load_png_as_text_sprite_round_trips_slots_and_alpha() {
        let tmp = std::env::temp_dir().join("xianlu_sprite_tool_png_roundtrip");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let pal = test_palette();
        let src = TextSprite {
            name: "sample".to_string(),
            width: 2,
            height: 2,
            pixels: vec![None, Some(0), Some(1), Some(2)],
        };
        let png_path = tmp.join("sample.png");
        save(&render(&src, &pal), &png_path).unwrap();

        let loaded = load_png_as_text_sprite("sample", &png_path, &pal).unwrap();
        assert_eq!(loaded.width, 2);
        assert_eq!(loaded.height, 2);
        assert_eq!(loaded.pixels, src.pixels);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
