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
    let cell = 16 * scale + 8;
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
    let mut errors = Vec::new();
    for file in &files {
        let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(file).map_err(|e| format!("read {}: {e}", file.display()))?;
        match parse(&name, &text) {
            Ok(sprite) => sprites.push(sprite),
            Err(e) => errors.push(e),
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }

    for sprite in &sprites {
        let path = out_dir.join(format!("{}.png", sprite.name));
        save(&render(sprite, reference), &path)?;
    }
    for biome in content.biomes.values() {
        let bg = biome.color(biome.roles.ui_background);
        let path = root.join(format!("art/preview_{}.png", biome.id));
        save(&preview(&sprites, &biome.palette, bg, 4), &path)?;
    }
    println!("compiled {} sprites into {}", sprites.len(), out_dir.display());
    Ok(())
}

fn save(img: &RgbaImage, path: &Path) -> Result<(), String> {
    img.save(path).map_err(|e| format!("write {}: {e}", path.display()))
}
