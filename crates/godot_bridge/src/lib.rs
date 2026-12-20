//! Godot bridge: exposes the pure-Rust `frontend::Frontend` (which owns `sim_core::Simulation`)
//! to Godot as `XianluSim`.
//!
//! All game rules stay in `sim_core`; all input/menu/UI state stays in `frontend`;
//! Godot only renders what this class reports and forwards input events.

#![allow(clippy::result_large_err)]

mod char_weaver;
mod saves_mods;
mod snapshots_atlas;
mod view_models;

use frontend::{Frontend, Key as FeKey, SpriteIndexLibrary};
use godot::global::Key as GKey;
use godot::prelude::*;
use sim_core::content::{BiomeKind, BiomeRoles, ContentRegistry, ModValidationReport};
use std::path::PathBuf;

struct XianluExtension;

#[gdextension]
unsafe impl ExtensionLibrary for XianluExtension {}

pub(crate) mod tile_code {
    pub const UNEXPLORED: u8 = 0;
    pub const FLOOR: u8 = 1;
    pub const WALL: u8 = 2;
    pub const STAIRS_DOWN: u8 = 3;
    pub const STAIRS_UP: u8 = 4;
    pub const WINDOW: u8 = 20;
    pub const PAVED_ROAD: u8 = 21;
    pub const WOOD_FLOOR: u8 = 22;
    pub const JADE_FLOOR: u8 = 23;
    pub const BRIDGE: u8 = 24;
    pub const CANAL_WATER: u8 = 25;
    pub const SWIFT_RIVER: u8 = 26;
    pub const HOT_SPRING: u8 = 27;
}

pub(crate) struct PreloadedMods {
    pub(crate) mods_dir: String,
    pub(crate) content: ContentRegistry,
    pub(crate) mod_report: ModValidationReport,
    pub(crate) sprites: SpriteIndexLibrary,
}

pub(crate) struct HistoryWeaverPreview {
    pub(crate) seed: u64,
    pub(crate) grid: sim_core::worldgen::OverworldGrid,
    pub(crate) sites: Vec<sim_core::world_sim::OverworldSite>,
    pub(crate) ledger: sim_core::world_history::WorldHistoryLedger,
}

#[derive(GodotClass)]
#[class(base = RefCounted)]
pub struct XianluSim {
    pub(crate) fe: Option<Frontend>,
    pub(crate) preloaded: Option<PreloadedMods>,
    pub(crate) weaver: Option<HistoryWeaverPreview>,
    pub(crate) save_path_override: Option<PathBuf>,
    pub(crate) vi_keys_override: bool,
    pub(crate) touch_mode_override: bool,
    pub(crate) touch_tap_mode_override: u8,
    pub(crate) stop_explore_harvest_override: bool,
    pub(crate) stop_explore_npc_override: bool,
    #[base]
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for XianluSim {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            fe: None,
            preloaded: None,
            weaver: None,
            save_path_override: None,
            vi_keys_override: false,
            touch_mode_override: false,
            touch_tap_mode_override: 0,
            stop_explore_harvest_override: false,
            stop_explore_npc_override: false,
            base,
        }
    }
}

pub(crate) fn color(rgb: sim_core::content::Rgb8) -> Color {
    Color::from_rgba8(rgb.r, rgb.g, rgb.b, 255)
}

pub(crate) fn map_godot_key(code: i64) -> Option<FeKey> {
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
        GKey::SLASH => FeKey::Slash,
        GKey::SPACE => FeKey::Space,
        GKey::ENTER | GKey::KP_ENTER => FeKey::Enter,
        GKey::ESCAPE => FeKey::Escape,
        GKey::TAB => FeKey::Tab,
        GKey::PAGEUP => FeKey::PageUp,
        GKey::PAGEDOWN => FeKey::PageDown,
        GKey::BRACKETLEFT => FeKey::BracketLeft,
        GKey::BRACKETRIGHT => FeKey::BracketRight,
        GKey::F1 => FeKey::F1,
        GKey::F2 => FeKey::F2,
        GKey::F3 => FeKey::F3,
        GKey::F5 => FeKey::F5,
        GKey::F6 => FeKey::F6,
        GKey::F7 => FeKey::F7,
        GKey::F8 => FeKey::F8,
        GKey::F9 => FeKey::F9,
        _ => return None,
    })
}

pub(crate) fn dict_roles(r: BiomeRoles) -> Dictionary {
    let mut d = Dictionary::new();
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

pub(crate) fn title_palette_and_roles(content: &ContentRegistry) -> Option<(&[sim_core::content::Rgb8], BiomeRoles, &str)> {
    let biome = content
        .biomes
        .values()
        .find(|b| b.kind == BiomeKind::Settlement)
        .or_else(|| content.biomes.values().next())?;
    Some((biome.palette.as_slice(), biome.roles, biome.name.as_str()))
}

pub(crate) fn title_ui_slots(pre: Option<&PreloadedMods>) -> (u8, u8, u8, u8) {
    if let Some(p) = pre
        && let Some((_, r, _)) = title_palette_and_roles(&p.content)
    {
        (r.ui_text.0, r.ui_text_dim.0, r.ui_highlight.0, r.ui_danger.0)
    } else {
        (31, 10, 29, 26)
    }
}

pub(crate) fn dict_str(spec: &Dictionary, key: &str) -> String {
    spec.get(key)
        .and_then(|v| v.try_to::<GString>().ok())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

pub(crate) fn dict_bool(spec: &Dictionary, key: &str, default: bool) -> bool {
    spec.get(key).and_then(|v| v.try_to::<bool>().ok()).unwrap_or(default)
}

pub(crate) fn dict_i64(spec: &Dictionary, key: &str, default: i64) -> i64 {
    spec.get(key).and_then(|v| v.try_to::<i64>().ok()).unwrap_or(default)
}

#[godot_api]
impl XianluSim {
    #[func]
    fn set_save_path(&mut self, save_path: GString) {
        let trimmed = save_path.to_string();
        let pb = (!trimmed.trim().is_empty()).then(|| PathBuf::from(trimmed.trim()));
        if let (Some(fe), Some(path)) = (self.fe.as_mut(), pb.as_ref()) {
            fe.game.save_path = path.clone();
        }
        self.save_path_override = pb;
    }

    #[func]
    fn saves_directory_path(&self, mods_dir: GString) -> GString {
        GString::from(self.saves_dir_for(&mods_dir.to_string()).to_string_lossy().as_ref())
    }

    #[func]
    fn set_vi_keys(&mut self, enabled: bool) {
        self.vi_keys_override = enabled;
        if let Some(fe) = self.fe.as_mut() {
            fe.ui.vi_keys = enabled;
            fe.ui.revision = fe.ui.revision.saturating_add(1);
        }
    }

    #[func]
    fn set_touch_options(&mut self, touch_mode: bool, tap_mode: i64) {
        let clamped_tap = tap_mode.clamp(0, 3) as u8;
        self.touch_mode_override = touch_mode;
        self.touch_tap_mode_override = clamped_tap;
        if let Some(fe) = self.fe.as_mut() {
            fe.set_touch_options(touch_mode, clamped_tap);
        }
    }

    #[func]
    fn set_explore_stop_prefs(&mut self, stop_on_harvest: bool, stop_on_npc: bool) {
        self.stop_explore_harvest_override = stop_on_harvest;
        self.stop_explore_npc_override = stop_on_npc;
        if let Some(fe) = self.fe.as_mut() {
            fe.set_explore_stop_prefs(stop_on_harvest, stop_on_npc);
        }
    }

    #[func]
    fn set_viewport_size(&mut self, vw: f32, vh: f32) {
        if let Some(fe) = self.fe.as_mut() {
            fe.set_viewport_size(vw, vh);
        }
    }

    #[func]
    fn reload_mods(&mut self, mods_dir: GString) -> Dictionary {
        self.reload_mods_impl(mods_dir)
    }

    #[func]
    fn install_user_mod_toml(&mut self, mods_dir: GString, suggested_name: GString, toml_text: GString) -> Dictionary {
        self.install_user_mod_toml_impl(mods_dir, suggested_name, toml_text)
    }

    #[func]
    fn list_user_mods_summary(&mut self, mods_dir: GString) -> GString {
        self.list_user_mods_summary_impl(mods_dir)
    }

    #[func]
    fn export_save_json(&mut self, mods_dir: GString) -> GString {
        self.export_save_json_impl(mods_dir)
    }

    #[func]
    fn import_save_json(&mut self, mods_dir: GString, json_text: GString) -> Dictionary {
        self.import_save_json_impl(mods_dir, json_text)
    }

    #[func]
    fn preload_mods(&mut self, mods_dir: GString) -> GString {
        self.preload_mods_impl(mods_dir)
    }

    #[func]
    fn export_save_slot_json(&mut self, mods_dir: GString, slot_id: GString) -> GString {
        self.export_save_slot_json_impl(mods_dir, slot_id)
    }

    #[func]
    fn list_saves(&mut self, mods_dir: GString) -> Array<Dictionary> {
        self.list_saves_impl(mods_dir)
    }

    #[func]
    fn save_to_slot(
        &mut self,
        mods_dir: GString,
        slot_id: GString,
        label: GString,
        locked: bool,
        allow_overwrite_locked: bool,
    ) -> Dictionary {
        self.save_to_slot_impl(mods_dir, slot_id, label, locked, allow_overwrite_locked)
    }

    #[func]
    fn duplicate_save_slot(
        &mut self,
        mods_dir: GString,
        source_slot_id: GString,
        new_label: GString,
        locked: bool,
    ) -> Dictionary {
        self.duplicate_save_slot_impl(mods_dir, source_slot_id, new_label, locked)
    }

    #[func]
    fn set_save_slot_locked(&mut self, mods_dir: GString, slot_id: GString, locked: bool) -> Dictionary {
        self.set_save_slot_locked_impl(mods_dir, slot_id, locked)
    }

    #[func]
    fn delete_save_slot(&mut self, mods_dir: GString, slot_id: GString) -> Dictionary {
        self.delete_save_slot_impl(mods_dir, slot_id)
    }

    #[func]
    fn load_save_slot(&mut self, mods_dir: GString, slot_id: GString, permadeath: bool) -> Dictionary {
        self.load_save_slot_impl(mods_dir, slot_id, permadeath)
    }

    #[func]
    fn title_info(&mut self, mods_dir: GString) -> Dictionary {
        self.title_info_impl(mods_dir)
    }

    #[func]
    fn mod_report_preview(&self) -> Dictionary {
        self.mod_report_preview_impl()
    }

    #[func]
    fn controls_preview(&self) -> Dictionary {
        self.controls_preview_impl()
    }

    #[func]
    fn character_options(&self) -> Dictionary {
        self.character_options_impl()
    }

    #[func]
    fn evaluate_character_spec(&self, spec: Dictionary) -> Dictionary {
        self.evaluate_character_spec_impl(spec)
    }

    #[func]
    fn preview_character_actor(&self, spec: Dictionary) -> Dictionary {
        self.preview_character_actor_impl(spec)
    }

    #[func]
    fn player_portrait_rgba(&mut self) -> Dictionary {
        self.player_portrait_rgba_impl()
    }

    #[func]
    fn minimap_rgba(&mut self) -> Dictionary {
        self.minimap_rgba_impl()
    }

    #[func]
    fn roll_random_name(&self, seed: i64) -> GString {
        self.roll_random_name_impl(seed)
    }

    #[func]
    fn preview_character_portrait(&self, world_seed: i64, portrait_seed: i64, sex: GString, age: i32, physique: GString) -> Dictionary {
        self.preview_character_portrait_impl(world_seed, portrait_seed, sex, age, physique)
    }

    #[func]
    fn start_custom_game(&mut self, mods_dir: GString, spec: Dictionary) -> GString {
        self.start_custom_game_impl(mods_dir, spec)
    }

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
        self.configure_impl(mods_dir, seed, biome, permadeath, load_quicksave, open_profile)
    }

    #[func]
    fn revision(&self) -> i64 {
        self.fe.as_ref().map_or(0, |fe| fe.ui_revision() as i64)
    }

    #[func]
    fn sim_revision(&self) -> i64 {
        self.fe.as_ref().map_or(0, |fe| fe.game.revision as i64)
    }

    #[func]
    fn trigger_ui_action(&mut self, action: GString) {
        if let Some(fe) = self.fe.as_mut() {
            fe.trigger_action(&action.to_string());
        }
    }

    #[func]
    fn hover_summary(&mut self, tx: i32, ty: i32) -> GString {
        match self.fe.as_mut() {
            Some(fe) => GString::from(fe.hover_summary(tx, ty).as_str()),
            None => GString::new(),
        }
    }

    #[func]
    fn is_auto_running(&mut self) -> bool {
        self.fe.as_mut().is_some_and(Frontend::is_auto_running)
    }

    #[func]
    fn step_auto(&mut self) {
        if let Some(fe) = self.fe.as_mut() {
            fe.step_auto();
        }
    }

    #[func]
    fn drain_audio_cues(&mut self) -> PackedStringArray {
        let Some(fe) = self.fe.as_mut() else { return PackedStringArray::new() };
        if !fe.has_audio_cues() {
            return PackedStringArray::new();
        }
        let cues: Vec<GString> = fe.drain_audio_cues().into_iter().map(GString::from).collect();
        PackedStringArray::from(cues.as_slice())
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
    fn activate_menu_item(&mut self, index: i32) {
        if index >= 0
            && let Some(fe) = self.fe.as_mut()
        {
            fe.activate_menu_index(index as usize);
        }
    }

    #[func]
    fn activate_inventory_row(&mut self, index: i32) {
        if index >= 0
            && let Some(fe) = self.fe.as_mut()
        {
            fe.activate_inventory_index(index as usize);
        }
    }

    #[func]
    fn map_size(&self) -> Vector2i {
        self.map_size_impl()
    }

    #[func]
    fn tiles(&self) -> PackedByteArray {
        self.tiles_impl()
    }

    #[func]
    fn visibility(&self) -> PackedByteArray {
        self.visibility_impl()
    }

    #[func]
    fn entities(&mut self) -> Array<Dictionary> {
        self.entities_impl()
    }

    #[func]
    fn overlays(&self) -> Array<Dictionary> {
        self.overlays_impl()
    }

    #[func]
    fn sprite_index_image(&self, key: GString, tags_csv: GString) -> Dictionary {
        self.sprite_index_image_impl(key, tags_csv)
    }

    #[func]
    fn palette(&self) -> PackedColorArray {
        self.palette_impl()
    }

    #[func]
    fn roles(&self) -> Dictionary {
        self.roles_impl()
    }

    #[func]
    fn biome_id(&self) -> GString {
        self.biome_id_impl()
    }

    #[func]
    fn player_pos(&mut self) -> Vector2i {
        self.player_pos_impl()
    }

    #[func]
    fn hud(&mut self) -> Dictionary {
        self.hud_impl()
    }

    #[func]
    fn cursor(&self) -> Dictionary {
        self.cursor_impl()
    }

    #[func]
    fn targeting_overlay(&mut self) -> Dictionary {
        self.targeting_overlay_impl()
    }

    #[func]
    fn menu(&self) -> Dictionary {
        self.menu_impl()
    }

    #[func]
    fn inventory_panel(&mut self, vw: f32, vh: f32) -> Dictionary {
        self.inventory_panel_impl(vw, vh)
    }

    #[func]
    fn profile_panel(&mut self) -> Dictionary {
        self.profile_panel_impl()
    }

    #[func]
    fn end_screen(&mut self) -> Dictionary {
        self.end_screen_impl()
    }

    #[func]
    fn modal_panel(&mut self) -> Dictionary {
        self.modal_panel_impl()
    }

    #[func]
    fn hud_json(&mut self) -> GString {
        self.hud_json_impl()
    }

    #[func]
    fn menu_json(&self) -> GString {
        self.menu_json_impl()
    }

    #[func]
    fn inventory_panel_json(&mut self, vw: f32, vh: f32) -> GString {
        self.inventory_panel_json_impl(vw, vh)
    }

    #[func]
    fn set_window_position(&mut self, kind: GString, x: f32, y: f32, vw: f32, vh: f32) {
        self.set_window_position_impl(kind, x, y, vw, vh)
    }

    #[func]
    fn profile_portrait_rgba(&mut self) -> PackedByteArray {
        self.profile_portrait_rgba_impl()
    }

    #[func]
    fn profile_panel_json(&mut self) -> GString {
        self.profile_panel_json_impl()
    }

    #[func]
    fn end_screen_json(&mut self) -> GString {
        self.end_screen_json_impl()
    }

    #[func]
    fn modal_panel_json(&mut self) -> GString {
        self.modal_panel_json_impl()
    }

    #[func]
    fn tutorial_chapters_json(&self) -> GString {
        self.tutorial_chapters_json_impl()
    }

    #[func]
    fn tutorial_chapters_json_for(&self, mobile: bool) -> GString {
        self.tutorial_chapters_json_for_impl(mobile)
    }

    #[func]
    fn tutorial_ui_json(&mut self) -> GString {
        self.tutorial_ui_json_impl()
    }

    #[func]
    fn set_tutorial_safe_practice(&mut self, enabled: bool) {
        self.set_tutorial_safe_practice_impl(enabled)
    }

    #[func]
    fn continue_tutorial_in_sandbox(&mut self) {
        self.continue_tutorial_in_sandbox_impl()
    }

    #[func]
    fn dao_compendium_json(&self, category: i32, query: GString) -> GString {
        self.dao_compendium_json_impl(category, query)
    }

    #[func]
    fn world_atlas_data(&mut self, overlay_mode: i32) -> Dictionary {
        self.world_atlas_data_impl(overlay_mode)
    }

    #[func]
    fn atlas_tile_info(&self, tx: i32, ty: i32) -> GString {
        self.atlas_tile_info_impl(tx, ty)
    }

    #[func]
    fn atlas_travel_to(&mut self, tx: i32, ty: i32) -> GString {
        self.atlas_travel_to_impl(tx, ty)
    }

    #[func]
    fn atlas_teleport_array(&mut self, site_id: i64) -> GString {
        self.atlas_teleport_array_impl(site_id)
    }

    #[func]
    fn weaver_reset(&mut self, seed: i64, continent_size: GString, target_years: i32) -> Dictionary {
        self.weaver_reset_impl(seed, continent_size, target_years)
    }

    #[func]
    fn weaver_configure(&mut self, cfg: Dictionary) -> Dictionary {
        self.weaver_configure_impl(cfg)
    }

    #[func]
    fn roll_random_fate_spec(&self, spec: Dictionary, seed: i64) -> Dictionary {
        self.roll_random_fate_spec_impl(spec, seed)
    }

    #[func]
    fn roll_full_random_spec(&self, spec: Dictionary, seed: i64) -> Dictionary {
        self.roll_full_random_spec_impl(spec, seed)
    }

    #[func]
    fn roll_random_sect_name(&self, seed: i64, tradition: GString) -> GString {
        self.roll_random_sect_name_impl(seed, tradition)
    }

    #[func]
    fn weaver_step(&mut self, delta_years: i32) -> Dictionary {
        self.weaver_step_impl(delta_years)
    }

    #[func]
    fn weaver_encyclopedia(&self, category: i32) -> PackedStringArray {
        self.weaver_encyclopedia_impl(category)
    }

    #[func]
    fn item_quickbar_json(&mut self) -> GString {
        self.item_quickbar_json_impl()
    }

    #[func]
    fn inventory_studio_json(&mut self, tab: GString, sort: GString) -> GString {
        self.inventory_studio_json_impl(tab, sort)
    }

    #[func]
    fn inventory_studio_action(&mut self, act: GString, sid: i64, arg: GString) -> GString {
        self.inventory_studio_action_impl(act, sid, arg)
    }

    #[func]
    fn crafting_studio_json(&mut self) -> GString {
        self.crafting_studio_json_impl()
    }

    #[func]
    fn crafting_studio_action(
        &mut self,
        act: GString,
        target: GString,
        batch: i32,
        material_id: GString,
    ) -> GString {
        self.crafting_studio_action_impl(act, target, batch, material_id)
    }

    #[func]
    fn cultivation_studio_json(&mut self) -> GString {
        self.cultivation_studio_json_impl()
    }

    #[func]
    fn cultivation_studio_action(&mut self, act: GString, arg_str: GString, arg_i: i32) -> GString {
        self.cultivation_studio_action_impl(act, arg_str, arg_i)
    }

    #[func]
    fn drain_ui_notifications_json(&mut self) -> GString {
        self.drain_ui_notifications_json_impl()
    }

    #[func]
    fn entity_portrait_rgba(&mut self, sid: i64) -> PackedByteArray {
        self.entity_portrait_rgba_impl(sid)
    }

    #[func]
    fn trade_studio_json(&mut self, vendor_sid: i64) -> GString {
        self.trade_studio_json_impl(vendor_sid)
    }

    #[func]
    fn trade_studio_action(&mut self, vendor_sid: i64, act: GString, payload_json: GString) -> GString {
        self.trade_studio_action_impl(vendor_sid, act, payload_json)
    }

    #[func]
    fn dialogue_studio_json(&mut self, npc_sid: i64) -> GString {
        self.dialogue_studio_json_impl(npc_sid)
    }

    #[func]
    fn dialogue_studio_action(&mut self, npc_sid: i64, act: GString, arg: GString) -> GString {
        self.dialogue_studio_action_impl(npc_sid, act, arg)
    }

    #[func]
    fn hub_studio_json(&mut self, hub_id: GString, tab_id: GString) -> GString {
        self.hub_studio_json_impl(hub_id, tab_id)
    }

    #[func]
    fn hub_studio_action(&mut self, hub_id: GString, tab_id: GString, cmd: GString) -> GString {
        self.hub_studio_action_impl(hub_id, tab_id, cmd)
    }

    #[func]
    fn dev_sandbox_action(&mut self, cmd: GString, arg: GString) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from(r#"{"ok":false,"message":"No active session."}"#);
        };
        let (ok, message) = match fe.game.sim.dev_sandbox_action(&cmd.to_string(), &arg.to_string()) {
            Ok(msg) => {
                fe.game.revision += 1;
                fe.ui.revision += 1;
                (true, msg)
            }
            Err(err) => (false, err),
        };
        let json = serde_json::json!({ "ok": ok, "message": message }).to_string();
        GString::from(json.as_str())
    }
}
