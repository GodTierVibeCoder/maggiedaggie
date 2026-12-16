//! Godot bridge: exposes the headless `sim_core` simulation to Godot as the `XianluSim` class.
//!
//! All game rules stay in `sim_core`; Godot only renders what this class reports and submits
//! the player's actions. The API is deliberately small and data-oriented (packed arrays and
//! dictionaries) so GDScript can draw a frame from a handful of calls.

// `#[godot_api]` generates closures returning godot's large call-error type.
#![allow(clippy::result_large_err)]

use godot::prelude::*;
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Direction, GridPos, Simulation, Tile, WorldConfig};

struct XianluExtension;

#[gdextension]
unsafe impl ExtensionLibrary for XianluExtension {}

/// Tile codes returned by [`XianluSim::tiles`].
mod tile_code {
    pub const UNEXPLORED: u8 = 0;
    pub const FLOOR: u8 = 1;
    pub const WALL: u8 = 2;
    pub const STAIRS_DOWN: u8 = 3;
    pub const STAIRS_UP: u8 = 4;
}

/// The running game, owned by a Godot scene.
#[derive(GodotClass)]
#[class(base = RefCounted)]
pub struct XianluSim {
    content: Option<ContentRegistry>,
    sim: Option<Simulation>,
    outcome: Option<AdvanceOutcome>,
    /// Bumped whenever simulation state may have changed (Godot redraws on change).
    revision: i64,
    /// Bumped when the map itself changes (new world or floor).
    map_revision: i64,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for XianluSim {
    fn init(base: Base<RefCounted>) -> Self {
        Self { content: None, sim: None, outcome: None, revision: 0, map_revision: 0, base }
    }
}

fn color(rgb: sim_core::content::Rgb8) -> Color {
    Color::from_rgba8(rgb.r, rgb.g, rgb.b, 255)
}

#[godot_api]
impl XianluSim {
    /// Load the mods folder (absolute path). Returns an error message, or "" on success.
    #[func]
    fn load_mods(&mut self, mods_dir: GString) -> GString {
        match sim_core::load_mods_dir(std::path::Path::new(&mods_dir.to_string())) {
            Ok(content) => {
                self.content = Some(content);
                GString::new()
            }
            Err(e) => GString::from(e.to_string()),
        }
    }

    /// Start a new world. Returns an error message, or "" on success.
    #[func]
    fn new_game(&mut self, seed: i64) -> GString {
        let Some(content) = self.content.clone() else { return GString::from("mods are not loaded") };
        match Simulation::new(content, WorldConfig { seed: seed as u64, ..Default::default() }) {
            Ok(mut sim) => {
                self.outcome = Some(sim.advance_until_input());
                self.sim = Some(sim);
                self.revision += 1;
                self.map_revision += 1;
                GString::new()
            }
            Err(e) => GString::from(e.to_string()),
        }
    }

    fn act(&mut self, action: Action) {
        let Some(sim) = self.sim.as_mut() else { return };
        if self.outcome == Some(AdvanceOutcome::PlayerDead) {
            return;
        }
        let floor = sim.current_floor();
        sim.submit(action);
        self.outcome = Some(sim.advance_until_input());
        if sim.current_floor() != floor {
            self.map_revision += 1;
        }
        self.revision += 1;
    }

    /// Step (or bump-attack) in a direction; dx/dy in -1..=1.
    #[func]
    fn act_move(&mut self, dx: i32, dy: i32) {
        let to = GridPos::new(dx.signum(), dy.signum());
        if let Some(dir) = Direction::toward(GridPos::new(0, 0), to) {
            self.act(Action::Move(dir));
        }
    }

    #[func]
    fn act_wait(&mut self) {
        self.act(Action::Wait);
    }

    #[func]
    fn act_explore(&mut self) {
        self.act(Action::Explore);
    }

    #[func]
    fn act_meditate(&mut self) {
        self.act(Action::Meditate);
    }

    #[func]
    fn act_descend(&mut self) {
        self.act(Action::Descend);
    }

    #[func]
    fn act_ascend(&mut self) {
        self.act(Action::Ascend);
    }

    /// Walk to a cell over several turns.
    #[func]
    fn act_travel(&mut self, x: i32, y: i32) {
        self.act(Action::TravelTo(GridPos::new(x, y)));
    }

    /// Pick up the first item underfoot. Returns false if there is none.
    #[func]
    fn act_pick_up(&mut self) -> bool {
        let Some(sim) = self.sim.as_mut() else { return false };
        let Some(pos) = sim.player_pos() else { return false };
        let Some(item) = sim.items_at(pos).first().map(|i| i.entity) else { return false };
        self.act(Action::PickUp(item));
        true
    }

    #[func]
    fn revision(&self) -> i64 {
        self.revision
    }

    #[func]
    fn map_revision(&self) -> i64 {
        self.map_revision
    }

    /// "awaiting_input", "player_dead", ... (or "" before a game starts).
    #[func]
    fn outcome(&self) -> GString {
        let text = match self.outcome {
            None => "",
            Some(AdvanceOutcome::AwaitingInput) => "awaiting_input",
            Some(AdvanceOutcome::PlayerDead) => "player_dead",
            Some(AdvanceOutcome::NoActors) => "no_actors",
            Some(AdvanceOutcome::NoController) => "no_controller",
            Some(AdvanceOutcome::BudgetExhausted) => "budget_exhausted",
        };
        GString::from(text)
    }

    #[func]
    fn map_size(&self) -> Vector2i {
        self.sim.as_ref().map_or(Vector2i::ZERO, |s| Vector2i::new(s.tile_map().width(), s.tile_map().height()))
    }

    /// Row-major tile codes (0 unexplored, 1 floor, 2 wall, 3 stairs down, 4 stairs up).
    #[func]
    fn tiles(&self) -> PackedByteArray {
        let Some(sim) = self.sim.as_ref() else { return PackedByteArray::new() };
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

    /// Row-major visibility (1 = currently visible).
    #[func]
    fn visibility(&self) -> PackedByteArray {
        let Some(sim) = self.sim.as_ref() else { return PackedByteArray::new() };
        let map = sim.tile_map();
        let mut out = Vec::with_capacity((map.width() * map.height()) as usize);
        for y in 0..map.height() {
            for x in 0..map.width() {
                out.push(u8::from(sim.is_visible(GridPos::new(x, y))));
            }
        }
        PackedByteArray::from(out.as_slice())
    }

    /// Visible creatures and items (and the player's own body).
    #[func]
    fn entities(&mut self) -> Array<Dictionary> {
        let mut out = Array::new();
        let Some(sim) = self.sim.as_mut() else { return out };
        for v in sim.entity_views() {
            if !v.visible && !v.is_player {
                continue;
            }
            let mut d = Dictionary::new();
            d.set("id", v.id.0 as i64);
            d.set("x", v.pos.x);
            d.set("y", v.pos.y);
            d.set("name", GString::from(v.name.as_str()));
            d.set("glyph", GString::from(v.glyph.to_string()));
            d.set("sprite", GString::from(v.sprite.clone().or(v.kind.clone()).unwrap_or_default()));
            d.set("palette_index", v.palette_index as i64);
            d.set("is_player", v.is_player);
            d.set("is_creature", v.is_creature);
            d.set("hostile", v.hostile);
            d.set("dead", v.dead);
            if let Some((hp, max)) = v.health {
                d.set("hp", hp);
                d.set("max_hp", max);
            }
            out.push(&d);
        }
        out
    }

    /// The active biome's 32 colors.
    #[func]
    fn palette(&self) -> PackedColorArray {
        let Some(sim) = self.sim.as_ref() else { return PackedColorArray::new() };
        let colors: Vec<Color> = sim.biome().palette.iter().map(|c| color(*c)).collect();
        PackedColorArray::from(colors.as_slice())
    }

    /// Palette slot of each named role (floor, wall, ui_text, ...).
    #[func]
    fn roles(&self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(sim) = self.sim.as_ref() else { return d };
        let r = sim.biome().roles;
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

    /// Biome id (used to pick floor/wall textures).
    #[func]
    fn biome_id(&self) -> GString {
        GString::from(self.sim.as_ref().map_or("", |s| s.biome().id.as_str()))
    }

    /// The last `count` message-log lines, oldest first.
    #[func]
    fn log_lines(&self, count: i64) -> PackedStringArray {
        let Some(sim) = self.sim.as_ref() else { return PackedStringArray::new() };
        let lines: Vec<GString> = sim.log().entries().rev().take(count.max(0) as usize).map(|e| GString::from(e.text.as_str())).collect();
        PackedStringArray::from(lines.into_iter().rev().collect::<Vec<_>>().as_slice())
    }

    /// Player status for the HUD.
    #[func]
    fn hud(&mut self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(sim) = self.sim.as_mut() else { return d };
        d.set("zone", GString::from(sim.zone_name()));
        d.set("biome", GString::from(sim.biome().name.as_str()));
        d.set("floor", sim.current_floor() as i64 + 1);
        d.set("floors", sim.floor_count() as i64);
        d.set("turn", sim.time().ticks as i64);
        d.set("seed", sim.seed() as i64);
        let Some(player) = sim.player() else { return d };
        if let Some(view) = sim.entity_views().into_iter().find(|v| v.entity == player) {
            d.set("name", GString::from(view.name.as_str()));
            d.set("x", view.pos.x);
            d.set("y", view.pos.y);
            if let Some((hp, max)) = view.health {
                d.set("hp", hp);
                d.set("max_hp", max);
            }
            d.set("dead", view.dead);
        }
        if let Some(c) = sim.cultivation(player) {
            d.set("stage", GString::from(c.stage_label.as_str()));
            d.set("qi", c.qi);
            d.set("max_qi", c.max_qi);
            d.set("progress", c.progress as i64);
            d.set("progress_required", c.progress_required as i64);
        }
        d
    }
}
