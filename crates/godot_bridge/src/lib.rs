//! Godot bridge: exposes the pure-Rust `frontend::Frontend` (which owns `sim_core::Simulation`)
//! to Godot as `XianluSim`.
//!
//! All game rules stay in `sim_core`; all input/menu/UI state stays in `frontend`;
//! Godot only renders what this class reports and forwards input events.

#![allow(clippy::result_large_err)]

use frontend::{Frontend, Key as FeKey};
use godot::global::Key as GKey;
use godot::prelude::*;
use sim_core::{GridPos, Tile};
use std::path::Path;

struct XianluExtension;

#[gdextension]
unsafe impl ExtensionLibrary for XianluExtension {}

mod tile_code {
    pub const UNEXPLORED: u8 = 0;
    pub const FLOOR: u8 = 1;
    pub const WALL: u8 = 2;
    pub const STAIRS_DOWN: u8 = 3;
    pub const STAIRS_UP: u8 = 4;
}

#[derive(GodotClass)]
#[class(base = RefCounted)]
pub struct XianluSim {
    fe: Option<Frontend>,
    #[base]
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for XianluSim {
    fn init(base: Base<RefCounted>) -> Self {
        Self { fe: None, base }
    }
}

fn color(rgb: sim_core::content::Rgb8) -> Color {
    Color::from_rgba8(rgb.r, rgb.g, rgb.b, 255)
}

fn map_godot_key(code: i64) -> Option<FeKey> {
    let k = GKey::from_ord(code as i32);
    Some(match k {
        GKey::A => FeKey::A,
        GKey::B => FeKey::B,
        GKey::C => FeKey::C,
        GKey::D => FeKey::D,
        GKey::E => FeKey::E,
        GKey::F => FeKey::F,
        GKey::G => FeKey::G,
        GKey::H => FeKey::H,
        GKey::I => FeKey::I,
        GKey::J => FeKey::J,
        GKey::K => FeKey::K,
        GKey::L => FeKey::L,
        GKey::M => FeKey::M,
        GKey::N => FeKey::N,
        GKey::O => FeKey::O,
        GKey::P => FeKey::P,
        GKey::Q => FeKey::Q,
        GKey::R => FeKey::R,
        GKey::S => FeKey::S,
        GKey::T => FeKey::T,
        GKey::U => FeKey::U,
        GKey::V => FeKey::V,
        GKey::W => FeKey::W,
        GKey::X => FeKey::X,
        GKey::Y => FeKey::Y,
        GKey::Z => FeKey::Z,
        GKey::KEY_0 | GKey::KP_0 => FeKey::Digit0,
        GKey::KEY_1 => FeKey::Digit1,
        GKey::KEY_2 => FeKey::Digit2,
        GKey::KEY_3 => FeKey::Digit3,
        GKey::KEY_4 => FeKey::Digit4,
        GKey::KEY_5 => FeKey::Digit5,
        GKey::KEY_6 => FeKey::Digit6,
        GKey::KEY_7 => FeKey::Digit7,
        GKey::KEY_8 => FeKey::Digit8,
        GKey::KEY_9 => FeKey::Digit9,
        GKey::UP => FeKey::Up,
        GKey::DOWN => FeKey::Down,
        GKey::LEFT => FeKey::Left,
        GKey::RIGHT => FeKey::Right,
        GKey::KP_1 => FeKey::Kp1,
        GKey::KP_2 => FeKey::Kp2,
        GKey::KP_3 => FeKey::Kp3,
        GKey::KP_4 => FeKey::Kp4,
        GKey::KP_5 => FeKey::Kp5,
        GKey::KP_6 => FeKey::Kp6,
        GKey::KP_7 => FeKey::Kp7,
        GKey::KP_8 => FeKey::Kp8,
        GKey::KP_9 => FeKey::Kp9,
        GKey::PERIOD => FeKey::Period,
        GKey::COMMA => FeKey::Comma,
        GKey::SPACE => FeKey::Space,
        GKey::ENTER | GKey::KP_ENTER => FeKey::Enter,
        GKey::ESCAPE => FeKey::Escape,
        GKey::TAB => FeKey::Tab,
        GKey::PAGEUP => FeKey::PageUp,
        GKey::PAGEDOWN => FeKey::PageDown,
        GKey::BRACKETLEFT => FeKey::BracketLeft,
        GKey::BRACKETRIGHT => FeKey::BracketRight,
        GKey::F2 => FeKey::F2,
        GKey::F3 => FeKey::F3,
        GKey::F5 => FeKey::F5,
        GKey::F6 => FeKey::F6,
        GKey::F7 => FeKey::F7,
        _ => return None,
    })
}

#[godot_api]
impl XianluSim {
    /// Configure and start a session. Returns "" on success, or an error string.
    #[func]
    fn configure(
        &mut self,
        mods_dir: GString,
        seed: i64,
        biome: GString,
        permadeath: bool,
        load_quicksave: bool,
        open_profile: bool,
    ) -> GString {
        let biome_str = biome.to_string();
        let biome_override = (!biome_str.is_empty()).then_some(biome_str);
        match Frontend::load(
            Path::new(&mods_dir.to_string()),
            seed as u64,
            biome_override,
            permadeath,
            load_quicksave,
            open_profile,
        ) {
            Ok(fe) => {
                self.fe = Some(fe);
                GString::new()
            }
            Err(e) => GString::from(e.as_str()),
        }
    }

    #[func]
    fn revision(&self) -> i64 {
        self.fe.as_ref().map_or(0, |fe| fe.ui_revision() as i64)
    }

    #[func]
    fn map_revision(&self) -> i64 {
        self.fe.as_ref().map_or(0, |fe| fe.map_revision() as i64)
    }

    #[func]
    fn blocks_movement_repeat(&self) -> bool {
        self.fe.as_ref().is_some_and(Frontend::blocks_movement_repeat)
    }

    #[func]
    fn key_input(&mut self, keycode: i64, shift: bool) {
        let Some(fe) = self.fe.as_mut() else { return };
        if let Some(key) = map_godot_key(keycode) {
            fe.handle_key(key, shift);
        }
    }

    #[func]
    fn mouse_move(&mut self, cx: f32, cy: f32, tx: i32, ty: i32) {
        if let Some(fe) = self.fe.as_mut() {
            fe.handle_mouse_move((cx, cy), (tx, ty));
        }
    }

    #[func]
    fn mouse_click(&mut self, left: bool, cx: f32, cy: f32, tx: i32, ty: i32, vw: f32, vh: f32) {
        if let Some(fe) = self.fe.as_mut() {
            fe.handle_mouse_click(left, (cx, cy), (tx, ty), (vw, vh));
        }
    }

    #[func]
    fn mouse_wheel(&mut self, delta_y: f32, cx: f32, cy: f32) -> bool {
        self.fe.as_mut().is_some_and(|fe| fe.handle_mouse_wheel(delta_y, (cx, cy)))
    }

    #[func]
    fn map_size(&self) -> Vector2i {
        self.fe
            .as_ref()
            .map_or(Vector2i::ZERO, |fe| Vector2i::new(fe.game.sim.tile_map().width(), fe.game.sim.tile_map().height()))
    }

    #[func]
    fn tiles(&self) -> PackedByteArray {
        let Some(fe) = self.fe.as_ref() else { return PackedByteArray::new() };
        let sim = &fe.game.sim;
        let map = sim.tile_map();
        let mut out = Vec::with_capacity((map.width() * map.height()) as usize);
        for y in 0..map.height() {
            for x in 0..map.width() {
                let pos = GridPos::new(x, y);
                out.push(if !sim.is_explored(pos) {
                    tile_code::UNEXPLORED
                } else {
                    match map.get(pos) {
                        Tile::Wall => tile_code::WALL,
                        Tile::StairsDown => tile_code::STAIRS_DOWN,
                        Tile::StairsUp => tile_code::STAIRS_UP,
                        _ => tile_code::FLOOR,
                    }
                });
            }
        }
        PackedByteArray::from(out.as_slice())
    }

    #[func]
    fn visibility(&self) -> PackedByteArray {
        let Some(fe) = self.fe.as_ref() else { return PackedByteArray::new() };
        let sim = &fe.game.sim;
        let map = sim.tile_map();
        let mut out = Vec::with_capacity((map.width() * map.height()) as usize);
        for y in 0..map.height() {
            for x in 0..map.width() {
                out.push(u8::from(sim.is_visible(GridPos::new(x, y))));
            }
        }
        PackedByteArray::from(out.as_slice())
    }

    #[func]
    fn entities(&mut self) -> Array<Dictionary> {
        let mut out = Array::new();
        let Some(fe) = self.fe.as_mut() else { return out };
        for v in fe.game.sim.entity_views() {
            if !v.visible && !v.is_player {
                continue;
            }
            let mut d = Dictionary::new();
            d.set("id", v.id.0 as i64);
            d.set("x", v.pos.x);
            d.set("y", v.pos.y);
            d.set("glyph", GString::from(v.glyph.to_string()));
            d.set("sprite", GString::from(v.sprite.clone().or(v.kind.clone()).unwrap_or_default()));
            d.set("tags", GString::from(v.sprite_tags.join(",")));
            d.set("palette_index", v.palette_index as i64);
            d.set("is_player", v.is_player);
            d.set("is_creature", v.is_creature);
            d.set("dead", v.dead);
            out.push(&d);
        }
        out
    }

    #[func]
    fn overlays(&self) -> Array<Dictionary> {
        let mut out = Array::new();
        let Some(fe) = self.fe.as_ref() else { return out };
        for o in fe.game.sim.overlay_views() {
            let mut d = Dictionary::new();
            d.set("x", o.pos.x);
            d.set("y", o.pos.y);
            d.set("glyph", GString::from(o.glyph.to_string()));
            d.set("palette_index", o.palette_index as i64);
            out.push(&d);
        }
        out
    }

    /// Encode a sprite (and optional comma-separated modifier tags) into an index RGBA image
    /// for `palette.gdshader`. Returns empty Dictionary if the sprite doesn't exist.
    #[func]
    fn sprite_index_image(&self, key: GString, tags_csv: GString) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_ref() else { return d };
        let k = key.to_string();
        if k.is_empty() {
            return d;
        }
        let tags: Vec<String> = tags_csv.to_string().split(',').filter(|s| !s.is_empty()).map(str::to_string).collect();
        if let Some((w, h, rgba)) = fe.sprites.index_rgba(&k, &tags) {
            d.set("width", w as i64);
            d.set("height", h as i64);
            d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        }
        d
    }

    #[func]
    fn palette(&self) -> PackedColorArray {
        let Some(fe) = self.fe.as_ref() else { return PackedColorArray::new() };
        let colors: Vec<Color> = fe.game.palette_colors().iter().map(|c| color(*c)).collect();
        PackedColorArray::from(colors.as_slice())
    }

    #[func]
    fn roles(&self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_ref() else { return d };
        let r = fe.game.palette_roles();
        for (name, slot) in [
            ("floor", r.floor),
            ("floor_alt", r.floor_alt),
            ("wall", r.wall),
            ("floor_remembered", r.floor_remembered),
            ("wall_remembered", r.wall_remembered),
            ("stairs_down", r.stairs_down),
            ("ui_background", r.ui_background),
            ("ui_panel", r.ui_panel),
            ("ui_text", r.ui_text),
            ("ui_text_dim", r.ui_text_dim),
            ("ui_highlight", r.ui_highlight),
            ("ui_danger", r.ui_danger),
        ] {
            d.set(name, slot.0 as i64);
        }
        d
    }

    #[func]
    fn biome_id(&self) -> GString {
        GString::from(self.fe.as_ref().map_or("", |fe| fe.game.sim.biome().id.as_str()))
    }

    #[func]
    fn player_pos(&mut self) -> Vector2i {
        self.fe
            .as_mut()
            .and_then(|fe| fe.game.sim.player_pos())
            .map_or(Vector2i::ZERO, |p| Vector2i::new(p.x, p.y))
    }

    #[func]
    fn hud(&mut self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_mut() else { return d };
        let snap = fe.hud_snapshot();
        d.set("status", GString::from(snap.status.as_str()));
        d.set("status_danger", snap.status_danger);
        d.set("help", GString::from(snap.help.as_str()));
        d.set("info", GString::from(snap.info.as_str()));
        let logs: Vec<GString> = snap.log_lines.iter().map(|s| GString::from(s.as_str())).collect();
        d.set("log_lines", PackedStringArray::from(logs.as_slice()));
        d
    }

    #[func]
    fn cursor(&self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_ref() else { return d };
        if let Some((x, y, slot)) = fe.cursor_snapshot() {
            d.set("x", x);
            d.set("y", y);
            d.set("slot", slot as i64);
        }
        d
    }

    #[func]
    fn menu(&self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_ref() else { return d };
        if let Some(m) = fe.menu_snapshot() {
            d.set("x", m.x);
            d.set("y", m.y);
            d.set("width", m.width);
            d.set("row_height", m.row_height);
            d.set("padding", m.padding);
            let mut rows = Array::new();
            for (label, hovered) in m.rows {
                let mut r = Dictionary::new();
                r.set("label", GString::from(label.as_str()));
                r.set("hovered", hovered);
                rows.push(&r);
            }
            d.set("rows", rows);
            if let Some(f) = m.footer {
                d.set("footer", GString::from(f.as_str()));
            }
        }
        d
    }

    #[func]
    fn inventory_panel(&mut self, vw: f32, vh: f32) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_mut() else { return d };
        if let Some(inv) = fe.inventory_snapshot((vw, vh)) {
            d.set("x", inv.x);
            d.set("y", inv.y);
            d.set("width", inv.width);
            d.set("row_height", inv.row_height);
            d.set("padding", inv.padding);
            let mut rows = Array::new();
            for (label, slot) in inv.rows {
                let mut r = Dictionary::new();
                r.set("label", GString::from(label.as_str()));
                r.set("slot", slot as i64);
                rows.push(&r);
            }
            d.set("rows", rows);
        }
        d
    }

    #[func]
    fn profile_panel(&mut self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_mut() else { return d };
        if let Some(p) = fe.profile_snapshot() {
            d.set("title", GString::from(p.title.as_str()));
            d.set("portrait_size", p.portrait_size as i64);
            d.set("portrait_rgba", PackedByteArray::from(p.portrait_rgba.as_slice()));
            d.set("footer", GString::from(p.footer.as_str()));
            let mut lines = Array::new();
            for (text, slot) in p.lines {
                let mut r = Dictionary::new();
                r.set("text", GString::from(text.as_str()));
                r.set("slot", slot as i64);
                lines.push(&r);
            }
            d.set("lines", lines);
        }
        d
    }

    #[func]
    fn end_screen(&mut self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_mut() else { return d };
        if let Some(e) = fe.end_screen_snapshot() {
            d.set("title", GString::from(e.title.as_str()));
            d.set("title_slot", e.title_slot as i64);
            d.set("footer", GString::from(e.footer.as_str()));
            let lines: Vec<GString> = e.lines.iter().map(|s| GString::from(s.as_str())).collect();
            d.set("lines", PackedStringArray::from(lines.as_slice()));
        }
        d
    }

    #[func]
    fn modal_panel(&mut self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_mut() else { return d };
        if let Some(m) = fe.modal_snapshot() {
            d.set("title", GString::from(m.title.as_str()));
            d.set("footer", GString::from(m.footer.as_str()));
            let mut lines = Array::new();
            for (text, slot) in m.lines {
                let mut r = Dictionary::new();
                r.set("text", GString::from(text.as_str()));
                r.set("slot", slot as i64);
                lines.push(&r);
            }
            d.set("lines", lines);
        }
        d
    }
}
