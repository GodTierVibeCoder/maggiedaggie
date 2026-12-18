//! Godot bridge: exposes the pure-Rust `frontend::Frontend` (which owns `sim_core::Simulation`)
//! to Godot as `XianluSim`.
//!
//! All game rules stay in `sim_core`; all input/menu/UI state stays in `frontend`;
//! Godot only renders what this class reports and forwards input events.

#![allow(clippy::result_large_err)]

mod view_models;

use frontend::{Frontend, Key as FeKey, SpriteIndexLibrary, default_save_path};
use view_models::{
    CompendiumEntryVm, DaoCompendiumVm, EndScreenVm, GaugeVm, HudVm, InventoryRowVm, InventoryVm, MenuRowVm, MenuVm,
    ModalVm, ProfileVm, TextSlotVm, TutorialChapterVm, TutorialUiVm,
};
use godot::global::Key as GKey;
use godot::prelude::*;
use sim_core::components::Sex;
use sim_core::content::{BiomeKind, BiomeRoles, ContentRegistry, ModValidationReport, PhysiqueKind, PortraitSlot, REFERENCE_PALETTE};
use sim_core::portrait::PortraitOverride;
use sim_core::rng::SimRng;
use sim_core::species::PlayableSpecies;
use sim_core::{CharacterSpec, GridPos, SaveGame, Tile, WorldConfig, character_backgrounds};
use std::path::{Path, PathBuf};

struct XianluExtension;

#[gdextension]
unsafe impl ExtensionLibrary for XianluExtension {}

mod tile_code {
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

struct PreloadedMods {
    mods_dir: String,
    content: ContentRegistry,
    mod_report: ModValidationReport,
    sprites: SpriteIndexLibrary,
}

struct HistoryWeaverPreview {
    seed: u64,
    grid: sim_core::worldgen::OverworldGrid,
    sites: Vec<sim_core::world_sim::OverworldSite>,
    ledger: sim_core::world_history::WorldHistoryLedger,
}

#[derive(GodotClass)]
#[class(base = RefCounted)]
pub struct XianluSim {
    fe: Option<Frontend>,
    preloaded: Option<PreloadedMods>,
    weaver: Option<HistoryWeaverPreview>,
    save_path_override: Option<PathBuf>,
    vi_keys_override: bool,
    touch_mode_override: bool,
    touch_tap_mode_override: u8,
    stop_explore_harvest_override: bool,
    stop_explore_npc_override: bool,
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

fn dict_roles(r: BiomeRoles) -> Dictionary {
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

fn title_palette_and_roles(content: &ContentRegistry) -> Option<(&[sim_core::content::Rgb8], BiomeRoles, &str)> {
    let biome = content
        .biomes
        .values()
        .find(|b| b.kind == BiomeKind::Settlement)
        .or_else(|| content.biomes.values().next())?;
    Some((biome.palette.as_slice(), biome.roles, biome.name.as_str()))
}

fn title_ui_slots(pre: Option<&PreloadedMods>) -> (u8, u8, u8, u8) {
    if let Some(p) = pre
        && let Some((_, r, _)) = title_palette_and_roles(&p.content)
    {
        (r.ui_text.0, r.ui_text_dim.0, r.ui_highlight.0, r.ui_danger.0)
    } else {
        (31, 10, 29, 26)
    }
}

fn dict_str(spec: &Dictionary, key: &str) -> String {
    spec.get(key)
        .and_then(|v| v.try_to::<GString>().ok())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn dict_bool(spec: &Dictionary, key: &str, default: bool) -> bool {
    spec.get(key).and_then(|v| v.try_to::<bool>().ok()).unwrap_or(default)
}

fn dict_i64(spec: &Dictionary, key: &str, default: i64) -> i64 {
    spec.get(key).and_then(|v| v.try_to::<i64>().ok()).unwrap_or(default)
}

fn portrait_slot_label(slot: PortraitSlot) -> &'static str {
    match slot {
        PortraitSlot::Aura => "Qi Aura Backdrop",
        PortraitSlot::Body => "Body & Shoulders",
        PortraitSlot::Neck => "Collar & Robes",
        PortraitSlot::HairBack => "Back Hair",
        PortraitSlot::Ears => "Ears & Audio",
        PortraitSlot::Face => "Face Contour",
        PortraitSlot::FaceShade => "Cheekbone Shading",
        PortraitSlot::Blush => "Blush & Freckles",
        PortraitSlot::Mouth => "Mouth",
        PortraitSlot::Nose => "Nose",
        PortraitSlot::Sclera => "Sclera & Catchlight",
        PortraitSlot::Eyes => "Irises (L/R)",
        PortraitSlot::Lashes => "Eyelashes",
        PortraitSlot::Brows => "Eyebrows",
        PortraitSlot::Beard => "Facial Hair",
        PortraitSlot::Mark => "Marks & Scars",
        PortraitSlot::HairFront => "Front Hair",
        PortraitSlot::Headwear => "Headwear & Veils",
        PortraitSlot::Overlay => "Overlay",
    }
}

fn spec_from_dict(spec: &Dictionary) -> CharacterSpec {
    let name_s = dict_str(spec, "name");
    let sex_s = dict_str(spec, "sex");
    let sex = if sex_s.eq_ignore_ascii_case("female") {
        Some(Sex::Female)
    } else if sex_s.eq_ignore_ascii_case("male") {
        Some(Sex::Male)
    } else {
        None
    };
    let age_val = dict_i64(spec, "age", 0);
    let age = (age_val > 0).then_some(age_val as u32);
    let root_s = dict_str(spec, "spirit_root");
    let spirit_root = (!root_s.is_empty() && root_s != "random").then_some(root_s);
    let traits_csv = dict_str(spec, "traits");
    let traits: Vec<String> = traits_csv
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    let phys_s = dict_str(spec, "physique");
    let physique = if phys_s.is_empty() || phys_s == "random" {
        None
    } else {
        Some(phys_s)
    };
    let portrait_seed_val = dict_i64(spec, "portrait_seed", -1);
    let portrait_seed = (portrait_seed_val >= 0).then_some(portrait_seed_val as u64);
    let bg_s = dict_str(spec, "background");
    let background = (!bg_s.is_empty()).then_some(bg_s);
    let sp_s = dict_str(spec, "species");
    let species = (!sp_s.is_empty()).then_some(PlayableSpecies::from_id(&sp_s));
    let sc_s = dict_str(spec, "scenario");
    let scenario = (!sc_s.is_empty()).then_some(sc_s);
    let unbound_sandbox = dict_bool(spec, "unbound_sandbox", false);
    let tutorial = spec.get("tutorial").and_then(|v| v.try_to::<bool>().ok());

    let parts_csv = dict_str(spec, "portrait_parts");
    let slot_parts: Vec<String> = if parts_csv.trim().is_empty() {
        Vec::new()
    } else {
        parts_csv.split(',').map(|s| s.trim().to_string()).collect()
    };
    let color_opt = |key: &str| -> Option<u8> {
        let v = dict_i64(spec, key, -1);
        (v >= 0).then_some(v as u8)
    };
    let skin = color_opt("portrait_skin");
    let hair = color_opt("portrait_hair");
    let eyes = color_opt("portrait_eyes");
    let eyes_right = color_opt("portrait_eyes_right");
    let cloth = color_opt("portrait_cloth");
    let portrait_override = if slot_parts.iter().all(|s| s.is_empty())
        && skin.is_none()
        && hair.is_none()
        && eyes.is_none()
        && eyes_right.is_none()
        && cloth.is_none()
    {
        None
    } else {
        Some(PortraitOverride { slot_parts, skin, hair, eyes, eyes_right, cloth })
    };

    let clan_s = dict_str(spec, "clan_name");
    let clan_name = (!clan_s.trim().is_empty()).then(|| clan_s.trim().to_string());
    let mut custom_family = Vec::new();
    if let Some(arr) = spec.get("custom_family").and_then(|v| v.try_to::<Array<Dictionary>>().ok()) {
        for item in arr.iter_shared() {
            let sex_m = if dict_str(&item, "sex").eq_ignore_ascii_case("male") {
                sim_core::components::Sex::Male
            } else {
                sim_core::components::Sex::Female
            };
            let sr = dict_str(&item, "spirit_root");
            let spirit_root_m = (!sr.trim().is_empty() && sr != "random").then(|| sr.trim().to_string());
            custom_family.push(sim_core::CustomFamilyMemberSpec {
                name: dict_str(&item, "name"),
                sex: sex_m,
                age: dict_i64(&item, "age", 20).clamp(12, 120) as u32,
                relation: sim_core::CustomFamilyRelation::from_id(&dict_str(&item, "relation")),
                spirit_root: spirit_root_m,
                obsessive: dict_bool(&item, "obsessive", false),
                placement: sim_core::FamilyStartPlacement::from_id(&dict_str(&item, "placement")),
            });
        }
    }

    let tut_ch = dict_i64(spec, "tutorial_chapter", 0);
    let tutorial_chapter = (1..=6).contains(&tut_ch).then_some(tut_ch as u8);
    let tutorial_safe_practice = spec.get("tutorial_safe_practice").and_then(|v| v.try_to::<bool>().ok());
    CharacterSpec {
        name: (!name_s.trim().is_empty()).then(|| name_s.trim().to_string()),
        sex,
        age,
        spirit_root,
        traits,
        physique,
        portrait_seed,
        background,
        species,
        scenario,
        portrait_override,
        persona_override: None,
        unbound_sandbox,
        tutorial,
        tutorial_chapter,
        tutorial_safe_practice,
        clan_name,
        custom_family,
    }
}

#[godot_api]
impl XianluSim {
    fn ensure_preloaded(&mut self, mods_dir: &str) -> Result<&PreloadedMods, String> {
        let needs_load = self.preloaded.as_ref().is_none_or(|p| p.mods_dir != mods_dir);
        if needs_load {
            let path = Path::new(mods_dir);
            let (content, mod_report) =
                sim_core::content::load_mods_dir_or_embedded(path).map_err(|e| e.to_string())?;
            let sprites = match content.palettes.get(REFERENCE_PALETTE) {
                Some(reference) => SpriteIndexLibrary::load(path, &reference.colors),
                None => SpriteIndexLibrary::default(),
            };
            self.preloaded = Some(PreloadedMods {
                mods_dir: mods_dir.to_string(),
                content,
                mod_report,
                sprites,
            });
        }
        Ok(self.preloaded.as_ref().expect("preloaded just populated"))
    }

    fn resolved_save_path(&self, mods_str: &str) -> PathBuf {
        self.save_path_override
            .clone()
            .unwrap_or_else(|| default_save_path(Path::new(mods_str)))
    }

    fn saves_dir_for(&self, mods_str: &str) -> PathBuf {
        self.resolved_save_path(mods_str)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map_or_else(|| PathBuf::from("saves"), PathBuf::from)
    }

    fn sanitize_slot_id(raw: &str) -> String {
        let mut s: String = raw
            .trim()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .take(48)
            .collect();
        if s.is_empty() {
            s = "quicksave".to_string();
        }
        s
    }

    fn next_copy_slot_id(dir: &Path) -> String {
        let now = frontend::game::now_unix_sec();
        for n in 1..=999 {
            let candidate = format!("copy_{now}_{n}");
            if !dir.join(format!("{candidate}.json")).exists() {
                return candidate;
            }
        }
        format!("copy_{now}_backup")
    }

    fn format_unix_ts(unix_sec: u64) -> String {
        if unix_sec == 0 {
            return "Unknown time".to_string();
        }
        let days = (unix_sec / 86400) as i64;
        let secs = unix_sec % 86400;
        let hour = secs / 3600;
        let minute = (secs % 3600) / 60;
        // Howard Hinnant civil-from-days (UTC)
        let z = days + 719468;
        let era = if z >= 0 { z } else { z - 146096 } / 146097;
        let doe = (z - era * 146097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = y + if m <= 2 { 1 } else { 0 };
        format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02} UTC")
    }

    fn file_unix_mtime(path: &Path) -> u64 {
        std::fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs())
    }

    fn collect_save_slots(&self, mods_str: &str) -> Vec<(String, PathBuf, SaveGame, u64)> {
        let dir = self.saves_dir_for(mods_str);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if stem == "xianlu_backup" {
                continue;
            }
            if let Ok(save) = SaveGame::read_from(&path) {
                let ts = if save.saved_unix_sec > 0 {
                    save.saved_unix_sec
                } else {
                    Self::file_unix_mtime(&path)
                };
                found.push((stem.to_string(), path, save, ts));
            }
        }
        found.sort_by(|a, b| {
            let rank = |id: &str| match id {
                "quicksave" => 0_u8,
                "autosave" => 1_u8,
                _ => 2_u8,
            };
            rank(&a.0)
                .cmp(&rank(&b.0))
                .then_with(|| b.3.cmp(&a.3))
                .then_with(|| a.0.cmp(&b.0))
        });
        found
    }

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
        let p = self.saves_dir_for(&mods_dir.to_string());
        GString::from(p.to_string_lossy().as_ref())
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
        let mut out = Dictionary::new();
        self.preloaded = None;
        let mods_str = mods_dir.to_string();
        match self.ensure_preloaded(&mods_str) {
            Ok(pre) => {
                let ids: Vec<&str> = pre.mod_report.loaded_mods.iter().map(|m| m.id.as_str()).collect();
                let count = ids.len() as i64;
                let err_count = pre.mod_report.errors.len() as i64;
                let msg = if err_count == 0 {
                    format!("Loaded {count} mod(s): {}", ids.join(", "))
                } else {
                    format!("Loaded {count} mod(s) with {err_count} warning(s): {}", ids.join(", "))
                };
                out.set("ok", true);
                out.set("mod_count", count);
                out.set("mod_errors", err_count);
                out.set("message", GString::from(msg.as_str()));
            }
            Err(e) => {
                out.set("ok", false);
                out.set("mod_count", 0_i64);
                out.set("mod_errors", 1_i64);
                out.set("message", GString::from(e.as_str()));
            }
        }
        out
    }

    #[func]
    fn install_user_mod_toml(&mut self, mods_dir: GString, suggested_name: GString, toml_text: GString) -> Dictionary {
        let mut out = Dictionary::new();
        let mods_str = mods_dir.to_string();
        let sugg_str = suggested_name.to_string();
        let raw = toml_text.to_string();
        match sim_core::content::install_user_mod_toml_into_dir(Path::new(&mods_str), &sugg_str, &raw) {
            Ok((content, mod_report, mod_id)) => {
                let sprites = match content.palettes.get(REFERENCE_PALETTE) {
                    Some(reference) => SpriteIndexLibrary::load(Path::new(&mods_str), &reference.colors),
                    None => SpriteIndexLibrary::default(),
                };
                let count = mod_report.loaded_mods.len() as i64;
                let errs = mod_report.errors.len() as i64;
                self.preloaded = Some(PreloadedMods {
                    mods_dir: mods_str,
                    content,
                    mod_report,
                    sprites,
                });
                let msg = format!("Installed user mod '{mod_id}' ({count} mods active, {errs} errors).");
                out.set("ok", true);
                out.set("mod_id", GString::from(mod_id.as_str()));
                out.set("mod_count", count);
                out.set("message", GString::from(msg.as_str()));
            }
            Err(e) => {
                out.set("ok", false);
                out.set("mod_count", 0_i64);
                out.set("message", GString::from(e.as_str()));
            }
        }
        out
    }

    #[func]
    fn list_user_mods_summary(&mut self, mods_dir: GString) -> GString {
        let mods_str = mods_dir.to_string();
        match self.ensure_preloaded(&mods_str) {
            Ok(pre) => {
                let names: Vec<String> = pre
                    .mod_report
                    .loaded_mods
                    .iter()
                    .map(|m| format!("{} v{}", m.id, m.version))
                    .collect();
                let s = format!(
                    "Active mods ({}, {} errs): {}",
                    names.len(),
                    pre.mod_report.errors.len(),
                    names.join(", ")
                );
                GString::from(s.as_str())
            }
            Err(e) => GString::from(e.as_str()),
        }
    }

    #[func]
    fn export_save_json(&mut self, mods_dir: GString) -> GString {
        if let Some(fe) = self.fe.as_mut()
            && let Ok(json) = fe.game.export_save_json()
        {
            return GString::from(json.as_str());
        }
        let path = self.resolved_save_path(&mods_dir.to_string());
        if path.exists()
            && let Ok(raw) = std::fs::read_to_string(&path)
            && SaveGame::from_json(&raw).is_ok()
        {
            return GString::from(raw.as_str());
        }
        GString::new()
    }

    #[func]
    fn import_save_json(&mut self, mods_dir: GString, json_text: GString) -> Dictionary {
        let mut out = Dictionary::new();
        let mods_str = mods_dir.to_string();
        if let Err(e) = self.ensure_preloaded(&mods_str) {
            out.set("ok", false);
            out.set("message", GString::from(e.as_str()));
            return out;
        }
        let save_path = self.resolved_save_path(&mods_str);
        let raw = json_text.to_string();
        if let Some(fe) = self.fe.as_mut() {
            fe.game.save_path = save_path;
            match fe.game.import_save_json(&raw) {
                Ok(msg) => {
                    fe.reset_to_gameplay();
                    out.set("ok", true);
                    out.set("message", GString::from(msg.as_str()));
                }
                Err(e) => {
                    out.set("ok", false);
                    out.set("message", GString::from(e.as_str()));
                }
            }
            return out;
        }

        let pre = self.preloaded.as_ref().expect("preloaded");
        let mut save = match SaveGame::from_json(&raw) {
            Ok(s) => s,
            Err(e) => {
                out.set("ok", false);
                out.set("message", GString::from(format!("Invalid save JSON: {e}").as_str()));
                return out;
            }
        };
        save.locked = false;
        if let Err(e) = sim_core::Simulation::load(pre.content.clone(), &save) {
            out.set("ok", false);
            out.set("message", GString::from(format!("Incompatible save data: {e}").as_str()));
            return out;
        }
        if let Some(parent) = save_path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(e) = save.write_to(&save_path) {
            out.set("ok", false);
            out.set("message", GString::from(format!("Could not write quicksave: {e}").as_str()));
            return out;
        }
        let pname = save
            .entities
            .iter()
            .find(|e| e.player || e.commander_cursor)
            .and_then(|e| e.name.as_deref())
            .unwrap_or("Wanderer");
        let msg = format!("Imported {pname} · Turn {} · {} into quicksave slot.", save.ticks, save.zone_name);
        out.set("ok", true);
        out.set("message", GString::from(msg.as_str()));
        out
    }

    #[func]
    fn preload_mods(&mut self, mods_dir: GString) -> GString {
        match self.ensure_preloaded(&mods_dir.to_string()) {
            Ok(_) => GString::new(),
            Err(e) => GString::from(e.as_str()),
        }
    }

    #[func]
    fn export_save_slot_json(&mut self, mods_dir: GString, slot_id: GString) -> GString {
        let sid = slot_id.to_string();
        if sid.trim().is_empty() {
            return self.export_save_json(mods_dir);
        }
        let clean = Self::sanitize_slot_id(&sid);
        let path = self.saves_dir_for(&mods_dir.to_string()).join(format!("{clean}.json"));
        if path.exists()
            && let Ok(raw) = std::fs::read_to_string(&path)
            && SaveGame::from_json(&raw).is_ok()
        {
            return GString::from(raw.as_str());
        }
        GString::new()
    }

    #[func]
    fn list_saves(&mut self, mods_dir: GString) -> Array<Dictionary> {
        let mods_str = mods_dir.to_string();
        let _ = self.ensure_preloaded(&mods_str);
        let content_ref = self.preloaded.as_ref().map(|p| &p.content);
        let slots = self.collect_save_slots(&mods_str);
        let mut out = Array::new();
        for (slot_id, _path, save, ts) in slots {
            let sum = save.summary_with_content(content_ref);
            let kind = match slot_id.as_str() {
                "quicksave" => "quicksave",
                "autosave" => "autosave",
                _ => "copy",
            };
            let default_label = match slot_id.as_str() {
                "quicksave" => "Quicksave (F2)".to_string(),
                "autosave" => "Autosave (Region Travel)".to_string(),
                _ => sum.character_name.clone(),
            };
            let label = if sum.slot_label.trim().is_empty() {
                default_label
            } else {
                sum.slot_label.clone()
            };
            let formatted_time = Self::format_unix_ts(ts);
            let summary_line = format!(
                "{} · {} · Day {} (Turn {}) · {}",
                sum.character_name, sum.realm, sum.day, sum.ticks, sum.zone_name
            );
            let mut d = Dictionary::new();
            d.set("slot_id", GString::from(slot_id.as_str()));
            d.set("kind", GString::from(kind));
            d.set("label", GString::from(label.as_str()));
            d.set("character_name", GString::from(sum.character_name.as_str()));
            d.set("realm", GString::from(sum.realm.as_str()));
            d.set("zone_name", GString::from(sum.zone_name.as_str()));
            d.set("ticks", sum.ticks as i64);
            d.set("day", sum.day as i64);
            d.set("seed", sum.seed as i64);
            d.set("game_version", GString::from(sum.game_version.as_str()));
            d.set("is_legacy", sum.is_legacy);
            d.set("locked", sum.locked && kind == "copy");
            d.set("saved_unix_sec", ts as i64);
            d.set("formatted_time", GString::from(formatted_time.as_str()));
            d.set("summary_line", GString::from(summary_line.as_str()));
            out.push(&d);
        }
        out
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
        let mut out = Dictionary::new();
        let mods_str = mods_dir.to_string();
        let dir = self.saves_dir_for(&mods_str);
        let _ = std::fs::create_dir_all(&dir);
        let raw_id = slot_id.to_string();
        let clean_id = if raw_id.trim().is_empty() || raw_id.trim() == "new_copy" {
            Self::next_copy_slot_id(&dir)
        } else {
            Self::sanitize_slot_id(&raw_id)
        };
        let target_path = dir.join(format!("{clean_id}.json"));
        let is_system_slot = clean_id == "quicksave" || clean_id == "autosave";
        if target_path.exists()
            && let Ok(existing) = SaveGame::read_from(&target_path)
            && existing.locked
            && !allow_overwrite_locked
        {
            out.set("ok", false);
            out.set("slot_id", GString::from(clean_id.as_str()));
            out.set(
                "message",
                GString::from("Save slot is LOCKED (Protected). Unlock it first or create a new copy."),
            );
            return out;
        }
        let Some(fe) = self.fe.as_mut() else {
            out.set("ok", false);
            out.set("message", GString::from("Start or load a run first before saving a new copy."));
            return out;
        };
        if fe.game.outcome == sim_core::AdvanceOutcome::PlayerDead {
            out.set("ok", false);
            out.set("message", GString::from("The dead cannot save."));
            return out;
        }
        let content_clone = fe.game.content.clone();
        let mut save = fe.game.stamped_save("", locked && !is_system_slot);
        let pname = save.summary_with_content(Some(&content_clone)).character_name;
        let lbl_trim = label.to_string().trim().to_string();
        save.slot_label = if !lbl_trim.is_empty() {
            lbl_trim
        } else if clean_id == "quicksave" {
            "Quicksave".to_string()
        } else if clean_id == "autosave" {
            "Autosave (Region Travel)".to_string()
        } else if save.locked {
            format!("{pname} (Protected Copy)")
        } else {
            format!("{pname} (Save Slot)")
        };
        match save.write_to(&target_path) {
            Ok(()) => {
                let tag = if save.locked { " [LOCKED]" } else { "" };
                let msg = format!("Saved '{}'{} ({}).", save.slot_label, tag, sim_core::save::GAME_VERSION_STR);
                out.set("ok", true);
                out.set("slot_id", GString::from(clean_id.as_str()));
                out.set("message", GString::from(msg.as_str()));
            }
            Err(e) => {
                out.set("ok", false);
                out.set("message", GString::from(format!("Could not write save: {e}").as_str()));
            }
        }
        out
    }

    #[func]
    fn duplicate_save_slot(
        &mut self,
        mods_dir: GString,
        source_slot_id: GString,
        new_label: GString,
        locked: bool,
    ) -> Dictionary {
        let mut out = Dictionary::new();
        let mods_str = mods_dir.to_string();
        let dir = self.saves_dir_for(&mods_str);
        let _ = std::fs::create_dir_all(&dir);
        let src_id = Self::sanitize_slot_id(&source_slot_id.to_string());
        let src_path = dir.join(format!("{src_id}.json"));
        let Ok(mut save) = SaveGame::read_from(&src_path) else {
            out.set("ok", false);
            out.set("message", GString::from("Source save slot could not be read."));
            return out;
        };
        let _ = self.ensure_preloaded(&mods_str);
        let content_ref = self.preloaded.as_ref().map(|p| &p.content);
        let pname = save.summary_with_content(content_ref).character_name;
        let lbl_trim = new_label.to_string().trim().to_string();
        save.slot_label = if !lbl_trim.is_empty() {
            lbl_trim
        } else if locked {
            format!("{pname} (Protected Copy)")
        } else {
            format!("{pname} (Copy)")
        };
        save.locked = locked;
        save.saved_unix_sec = frontend::game::now_unix_sec();
        let new_id = Self::next_copy_slot_id(&dir);
        let dst_path = dir.join(format!("{new_id}.json"));
        match save.write_to(&dst_path) {
            Ok(()) => {
                let lock_note = if locked { "Protected [LOCKED] copy created" } else { "Save copy created" };
                let msg = format!("{lock_note}: '{}' ({})", save.slot_label, save.effective_game_version());
                out.set("ok", true);
                out.set("slot_id", GString::from(new_id.as_str()));
                out.set("message", GString::from(msg.as_str()));
            }
            Err(e) => {
                out.set("ok", false);
                out.set("message", GString::from(format!("Could not write copy: {e}").as_str()));
            }
        }
        out
    }

    #[func]
    fn set_save_slot_locked(&mut self, mods_dir: GString, slot_id: GString, locked: bool) -> Dictionary {
        let mut out = Dictionary::new();
        let clean_id = Self::sanitize_slot_id(&slot_id.to_string());
        if clean_id == "quicksave" || clean_id == "autosave" {
            out.set("ok", false);
            out.set(
                "message",
                GString::from("System Quicksave & Autosave stay writable — click 'Copy & Lock' to make a protected backup copy!"),
            );
            return out;
        }
        let path = self.saves_dir_for(&mods_dir.to_string()).join(format!("{clean_id}.json"));
        let Ok(mut save) = SaveGame::read_from(&path) else {
            out.set("ok", false);
            out.set("message", GString::from("Save file not found or unreadable."));
            return out;
        };
        save.locked = locked;
        match save.write_to(&path) {
            Ok(()) => {
                let state = if locked { "LOCKED (Protected)" } else { "Unlocked" };
                out.set("ok", true);
                out.set("message", GString::from(format!("Slot '{}' is now {state}.", clean_id).as_str()));
            }
            Err(e) => {
                out.set("ok", false);
                out.set("message", GString::from(format!("Failed to update lock: {e}").as_str()));
            }
        }
        out
    }

    #[func]
    fn delete_save_slot(&mut self, mods_dir: GString, slot_id: GString) -> Dictionary {
        let mut out = Dictionary::new();
        let clean_id = Self::sanitize_slot_id(&slot_id.to_string());
        let path = self.saves_dir_for(&mods_dir.to_string()).join(format!("{clean_id}.json"));
        if !path.exists() {
            out.set("ok", false);
            out.set("message", GString::from("Save file already removed."));
            return out;
        }
        if let Ok(save) = SaveGame::read_from(&path)
            && save.locked
        {
            out.set("ok", false);
            out.set("message", GString::from("This save copy is LOCKED. Unlock it first before deleting."));
            return out;
        }
        match std::fs::remove_file(&path) {
            Ok(()) => {
                out.set("ok", true);
                out.set("message", GString::from(format!("Deleted save slot '{clean_id}'.").as_str()));
            }
            Err(e) => {
                out.set("ok", false);
                out.set("message", GString::from(format!("Delete failed: {e}").as_str()));
            }
        }
        out
    }

    #[func]
    fn load_save_slot(&mut self, mods_dir: GString, slot_id: GString, permadeath: bool) -> Dictionary {
        let mut out = Dictionary::new();
        let mods_str = mods_dir.to_string();
        if let Err(e) = self.ensure_preloaded(&mods_str) {
            out.set("ok", false);
            out.set("message", GString::from(e.as_str()));
            return out;
        }
        let dir = self.saves_dir_for(&mods_str);
        let clean_id = Self::sanitize_slot_id(&slot_id.to_string());
        let slot_path = dir.join(format!("{clean_id}.json"));
        let save = match SaveGame::read_from(&slot_path) {
            Ok(s) => s,
            Err(e) => {
                out.set("ok", false);
                out.set("message", GString::from(format!("Cannot load save: {e}").as_str()));
                return out;
            }
        };
        let pre = self.preloaded.as_ref().expect("preloaded");
        let sum = save.summary_with_content(Some(&pre.content));
        let quicksave_path = dir.join("quicksave.json");
        let load_note = if sum.is_legacy {
            format!(
                "Loaded {} (migrated {} -> {}).",
                sum.character_name,
                sum.game_version,
                sim_core::save::GAME_VERSION_STR
            )
        } else {
            format!("Loaded {} · Turn {} · {}.", sum.character_name, sum.ticks, sum.zone_name)
        };
        match Frontend::from_save(
            pre.content.clone(),
            pre.mod_report.clone(),
            pre.sprites.clone(),
            quicksave_path,
            &save,
            permadeath,
            Some(load_note.clone()),
        ) {
            Ok(mut fe) => {
                fe.ui.vi_keys = self.vi_keys_override;
                fe.set_touch_options(self.touch_mode_override, self.touch_tap_mode_override);
                fe.set_explore_stop_prefs(self.stop_explore_harvest_override, self.stop_explore_npc_override);
                fe.game.autosave_enabled = true;
                self.fe = Some(fe);
                out.set("ok", true);
                out.set("migrated", sum.is_legacy);
                out.set("message", GString::from(load_note.as_str()));
            }
            Err(e) => {
                out.set("ok", false);
                out.set("message", GString::from(format!("Save load failed: {e}").as_str()));
            }
        }
        out
    }

    #[func]
    fn title_info(&mut self, mods_dir: GString) -> Dictionary {
        let mut d = Dictionary::new();
        let mods_str = mods_dir.to_string();
        if self.ensure_preloaded(&mods_str).is_err() {
            return d;
        }
        let slots = self.collect_save_slots(&mods_str);
        let pre = self.preloaded.as_ref().expect("loaded");
        if let Some((colors, roles, biome_name)) = title_palette_and_roles(&pre.content) {
            let pcols: Vec<Color> = colors.iter().map(|c| color(*c)).collect();
            d.set("palette", PackedColorArray::from(pcols.as_slice()));
            d.set("roles", dict_roles(roles));
            d.set("biome_name", GString::from(biome_name));
        }
        d.set("mod_count", pre.mod_report.loaded_mods.len() as i64);
        d.set("mod_errors", pre.mod_report.errors.len() as i64);

        let save_count = slots.len() as i64;
        let latest = slots
            .iter()
            .max_by_key(|(id, _, _, ts)| (*ts, u8::from(id == "quicksave")));
        let mut has_quicksave = false;
        let mut quicksave_summary = String::new();
        let mut latest_slot_id = String::new();
        if let Some((sid, _path, save, _ts)) = latest {
            has_quicksave = true;
            latest_slot_id = sid.clone();
            let sum = save.summary_with_content(Some(&pre.content));
            let lock_tag = if sum.locked && sid != "quicksave" && sid != "autosave" {
                " [LOCKED]"
            } else {
                ""
            };
            quicksave_summary = format!(
                "{} · {} · Turn {} · {} [{}]{}",
                sum.character_name, sum.realm, sum.ticks, sum.zone_name, sum.game_version, lock_tag
            );
        }
        d.set("has_quicksave", has_quicksave);
        d.set("save_count", save_count);
        d.set("latest_slot_id", GString::from(latest_slot_id.as_str()));
        d.set("quicksave_summary", GString::from(quicksave_summary.as_str()));
        d
    }

    #[func]
    fn mod_report_preview(&self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(pre) = self.preloaded.as_ref() else { return d };
        let (t, dm, h, dg) = title_ui_slots(Some(pre));
        let (text, dim, hi, danger) = (t as i64, dm as i64, h as i64, dg as i64);
        let r = &pre.mod_report;
        d.set("active", true);
        d.set(
            "title",
            GString::from(format!("Mod Load & Validation Report ({} loaded, {} error(s))", r.loaded_mods.len(), r.errors.len()).as_str()),
        );
        d.set("footer", GString::from("Esc or Close to return"));
        let mut lines = Array::new();
        let push_line = |lines: &mut Array<Dictionary>, txt: String, slot: i64| {
            let mut row = Dictionary::new();
            row.set("text", GString::from(txt.as_str()));
            row.set("slot", slot);
            lines.push(&row);
        };
        push_line(&mut lines, "Loaded Mods (in dependency order):".to_string(), hi);
        for m in &r.loaded_mods {
            let deps = if m.dependencies.is_empty() {
                String::new()
            } else {
                format!(" [requires: {}]", m.dependencies.join(", "))
            };
            let desc = if m.description.is_empty() { String::new() } else { format!(" — {}", m.description) };
            push_line(&mut lines, format!("  {} v{} ({}){deps}{desc}", m.name, m.version, m.id), text);
        }
        if !r.quarantined_mods.is_empty() {
            push_line(&mut lines, String::new(), text);
            push_line(&mut lines, format!("Quarantined Mods: {}", r.quarantined_mods.join(", ")), danger);
        }
        push_line(&mut lines, String::new(), text);
        push_line(&mut lines, "Validation Errors:".to_string(), if r.errors.is_empty() { hi } else { danger });
        if r.errors.is_empty() {
            push_line(&mut lines, "  All mod files passed validation with 0 errors.".to_string(), text);
        } else {
            for e in &r.errors {
                push_line(&mut lines, format!("  {e}"), danger);
            }
        }
        if !r.overrides.is_empty() {
            push_line(&mut lines, String::new(), text);
            push_line(&mut lines, "Definition Overrides:".to_string(), hi);
            for o in r.overrides.iter().take(12) {
                push_line(&mut lines, format!("  {o}"), dim);
            }
        }
        d.set("lines", lines);
        d
    }

    #[func]
    fn controls_preview(&self) -> Dictionary {
        let mut d = Dictionary::new();
        let (text, dim, hi, _) = title_ui_slots(self.preloaded.as_ref());
        let m = frontend::ui::build_controls_modal(hi, text, dim);
        d.set("active", true);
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
        d
    }

    #[func]
    fn character_options(&self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(pre) = self.preloaded.as_ref() else { return d };
        let reg = &pre.content;

        let mut bgs = Array::new();
        for bg in character_backgrounds() {
            let mut item = Dictionary::new();
            item.set("id", GString::from(bg.id));
            item.set("name", GString::from(bg.name));
            item.set("description", GString::from(bg.description));
            bgs.push(&item);
        }
        d.set("backgrounds", bgs);

        let mut roots: Vec<_> = reg.spirit_roots.values().filter(|r| r.progress_percent > 0).collect();
        roots.sort_by_key(|r| (r.progress_percent, r.id.as_str()));
        let mut root_arr = Array::new();
        for r in roots {
            let mut item = Dictionary::new();
            item.set("id", GString::from(r.id.as_str()));
            item.set("name", GString::from(r.name.as_str()));
            item.set("description", GString::from(r.description.as_str()));
            item.set("progress_percent", r.progress_percent as i64);
            let elems: Vec<&str> = r.elements.iter().map(|e| e.label()).collect();
            item.set("elements", GString::from(elems.join(", ").as_str()));
            root_arr.push(&item);
        }
        d.set("spirit_roots", root_arr);

        let mut trait_arr = Array::new();
        for t in reg.traits.values() {
            let mut item = Dictionary::new();
            item.set("id", GString::from(t.id.as_str()));
            item.set("name", GString::from(t.name.as_str()));
            item.set("description", GString::from(t.description.as_str()));
            item.set("excludes", GString::from(t.excludes.join(",")));
            trait_arr.push(&item);
        }
        d.set("traits", trait_arr);

        let mut phys_arr = Array::new();
        for p in reg.physiques.values() {
            let mut item = Dictionary::new();
            item.set("id", GString::from(p.id.as_str()));
            item.set("name", GString::from(p.name.as_str()));
            let kind_str = match p.kind {
                PhysiqueKind::Physique => "physique",
                PhysiqueKind::Bloodline => "bloodline",
            };
            item.set("kind", GString::from(kind_str));
            item.set("badge", GString::from(p.badge.as_str()));
            item.set("description", GString::from(p.description.as_str()));
            phys_arr.push(&item);
        }
        d.set("physiques", phys_arr);

        let mut scen_arr = Array::new();
        for sc in sim_core::scenarios::sorted_scenarios(reg) {
            let mut item = Dictionary::new();
            item.set("id", GString::from(sc.id.as_str()));
            item.set("name", GString::from(sc.name.as_str()));
            item.set("difficulty", GString::from(sc.difficulty.as_str()));
            item.set("description", GString::from(sc.description.as_str()));
            item.set("destiny_points", sc.destiny_points as i64);
            item.set("species", GString::from(sc.species.as_str()));
            item.set(
                "locked_species",
                GString::from(if sc.locked_species { sc.species.as_str() } else { "" }),
            );
            item.set("tutorial", sc.tutorial_default);
            scen_arr.push(&item);
        }
        d.set("scenarios", scen_arr);

        let mut sp_arr = Array::new();
        for sp in PlayableSpecies::ALL {
            let mut item = Dictionary::new();
            item.set("id", GString::from(sp.id()));
            item.set("name", GString::from(sp.label()));
            item.set("description", GString::from(sp.description()));
            sp_arr.push(&item);
        }
        d.set("species", sp_arr);

        let mut slots_arr = Array::new();
        for slot in PortraitSlot::GENERATED {
            let mut sdict = Dictionary::new();
            sdict.set("slot", GString::from(portrait_slot_label(slot)));
            let mut parts: Vec<_> = reg.portrait_parts.values().filter(|p| p.slot == slot).collect();
            parts.sort_by_key(|p| p.id.as_str());
            let mut parr = Array::new();
            let mut auto_p = Dictionary::new();
            auto_p.set("id", GString::from(""));
            auto_p.set("name", GString::from("(Auto)"));
            parr.push(&auto_p);
            for p in parts {
                let mut pd = Dictionary::new();
                pd.set("id", GString::from(p.id.as_str()));
                pd.set("name", GString::from(p.id.as_str()));
                parr.push(&pd);
            }
            sdict.set("parts", parr);
            slots_arr.push(&sdict);
        }
        d.set("portrait_slots", slots_arr);

        let mut cc = Dictionary::new();
        let mut swatches = Dictionary::new();
        if let Some(style) = reg.portrait_style.as_ref() {
            cc.set("skin", style.skin_tones.len() as i64);
            cc.set("hair", style.hair_colors.len() as i64);
            cc.set("eyes", style.eye_colors.len() as i64);
            cc.set("cloth", style.cloth_colors.len() as i64);
            let slot_col = |idx: u8| {
                let c = style.palette.get(idx as usize).copied().unwrap_or(sim_core::content::Rgb8 { r: 200, g: 200, b: 200 });
                Color::from_rgba8(c.r, c.g, c.b, 255)
            };
            let skin_sw: Vec<Color> = style.skin_tones.iter().map(|r| slot_col(r[0])).collect();
            let hair_sw: Vec<Color> = style.hair_colors.iter().map(|r| slot_col(r[0])).collect();
            let eye_sw: Vec<Color> = style.eye_colors.iter().map(|&idx| slot_col(idx)).collect();
            let cloth_sw: Vec<Color> = style.cloth_colors.iter().map(|r| slot_col(r[0])).collect();
            swatches.set("skin", PackedColorArray::from(skin_sw.as_slice()));
            swatches.set("hair", PackedColorArray::from(hair_sw.as_slice()));
            swatches.set("eyes", PackedColorArray::from(eye_sw.as_slice()));
            swatches.set("cloth", PackedColorArray::from(cloth_sw.as_slice()));
        }
        d.set("color_counts", cc);
        d.set("color_swatches", swatches);
        let mut sizes_arr = Array::new();
        for cs in [
            sim_core::worldgen::ContinentSize::Compact,
            sim_core::worldgen::ContinentSize::Continental,
            sim_core::worldgen::ContinentSize::Grand,
        ] {
            let mut item = Dictionary::new();
            item.set("id", GString::from(cs.id()));
            item.set("label", GString::from(cs.label()));
            let (sw, sh) = cs.dimensions();
            item.set("width", sw as i64);
            item.set("height", sh as i64);
            sizes_arr.push(&item);
        }
        d.set("continent_sizes", sizes_arr);
        d
    }

    #[func]
    fn evaluate_character_spec(&self, spec: Dictionary) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(pre) = self.preloaded.as_ref() else { return d };
        let reg = &pre.content;
        let cspec = spec_from_dict(&spec);
        let (spent, budget, breakdown) = sim_core::scenarios::compute_destiny_points(reg, &cspec);
        let over_budget = !cspec.unbound_sandbox && spent > budget;
        let (resolved_species, _) = sim_core::scenarios::resolve_species_and_template(reg, Some(&cspec));

        d.set("spent", spent as i64);
        d.set("budget", budget as i64);
        d.set("remaining", (budget - spent) as i64);
        d.set("over_budget", over_budget);
        d.set("species", GString::from(resolved_species.id()));
        let bd_str: Vec<String> = breakdown
            .iter()
            .map(|(k, v)| if *v >= 0 { format!("{k} +{v}") } else { format!("{k} {v}") })
            .collect();
        d.set("breakdown", GString::from(bd_str.join(", ").as_str()));

        let world_seed = dict_i64(&spec, "seed", 1).max(1) as u64;
        let portrait_seed = cspec.portrait_seed.unwrap_or(1);
        let sex = cspec.sex.unwrap_or(Sex::Male);
        let age = cspec.age.unwrap_or(19);
        if let Some((size, rgba)) = sim_core::portrait::preview_custom_rgba(
            reg,
            world_seed,
            portrait_seed,
            sex,
            age,
            cspec.physique.as_deref(),
            resolved_species,
            cspec.portrait_override.as_ref(),
        ) {
            d.set("size", size as i64);
            d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        }
        let base_stats = sim_core::persona_stats::generate_persona_stats(
            world_seed,
            sim_core::components::StableId(1),
            &cspec.traits,
            cspec.physique.as_deref(),
            resolved_species,
        );
        let pstats = sim_core::persona_stats::apply_character_override(
            base_stats,
            cspec.persona_override.as_ref(),
            cspec.unbound_sandbox,
        );
        let beauty_lock = if cspec.unbound_sandbox { "Sandbox" } else { "Locked Early" };
        let pline = format!(
            "Beauty {:+} ({}) · Pres {} · Wit {} · Con {} · Will {} · Fort {} · San {}",
            pstats.beauty, beauty_lock, pstats.presence, pstats.wit,
            pstats.constitution, pstats.willpower, pstats.fortune, pstats.sanity
        );
        d.set("persona_line", GString::from(pline.as_str()));
        d
    }

    #[func]
    fn preview_character_actor(&self, spec: Dictionary) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(pre) = self.preloaded.as_ref() else { return d };
        let reg = &pre.content;
        let cspec = spec_from_dict(&spec);
        let world_seed = dict_i64(&spec, "seed", 1).max(1) as u64;
        let portrait_seed = cspec.portrait_seed.unwrap_or(1);
        let sex = cspec.sex.unwrap_or(Sex::Male);
        let age = cspec.age.unwrap_or(19);
        let (resolved_species, template) = sim_core::scenarios::resolve_species_and_template(reg, Some(&cspec));
        let sprite_key = reg
            .creatures
            .get(template)
            .and_then(|c| c.sprite.as_deref())
            .unwrap_or(match resolved_species {
                PlayableSpecies::Human => "wanderer",
                PlayableSpecies::SpiritBeast => "player_yao_beast",
                PlayableSpecies::SwordSpirit => "player_sword_spirit",
                PlayableSpecies::YinGhost => "player_jiangshi",
                PlayableSpecies::PlantSpirit => "player_plant_spirit",
                PlayableSpecies::BronzeAutomaton => "player_automaton",
                PlayableSpecies::HeartDemon => "player_heart_demon",
            });
        let persona = sim_core::components::Persona { sex, age: age.max(1) };
        let portrait = sim_core::portrait::build_custom_portrait(
            reg,
            world_seed,
            portrait_seed,
            persona,
            resolved_species,
            cspec.portrait_override.as_ref(),
        );
        let mut tags = Vec::new();
        if let Some(p) = portrait {
            tags.push(format!("cloth_ramp_{}", p.cloth % 7));
            if resolved_species == PlayableSpecies::Human {
                tags.push(format!("skin_ramp_{}", p.skin % 7));
            }
        }
        if matches!(cspec.background.as_deref(), Some("fallen_clan" | "imperial_guard" | "wanderer" | "river_wanderer"))
            || resolved_species == PlayableSpecies::Human
        {
            tags.push("wep_sword".to_string());
        }
        let Some((w, h, idx_rgba)) = pre.sprites.index_rgba(sprite_key, &tags) else {
            return d;
        };
        let Some(ref_pal) = reg.palettes.get(REFERENCE_PALETTE) else {
            return d;
        };
        let mut out_rgba = vec![0u8; (w * h * 4) as usize];
        for (i, ch) in idx_rgba.as_chunks::<4>().0.iter().enumerate() {
            if ch[3] == 0 {
                continue;
            }
            let slot = (ch[0] as usize).min(ref_pal.colors.len().saturating_sub(1));
            let c = ref_pal.colors[slot];
            let k = i * 4;
            out_rgba[k] = c.r;
            out_rgba[k + 1] = c.g;
            out_rgba[k + 2] = c.b;
            out_rgba[k + 3] = 255;
        }
        d.set("width", w as i64);
        d.set("height", h as i64);
        d.set("rgba", PackedByteArray::from(out_rgba.as_slice()));
        d
    }

    #[func]
    fn player_portrait_rgba(&mut self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_mut() else { return d };
        let Some(p) = fe.game.sim.player() else { return d };
        let Some(img) = fe.game.sim.portrait_image(p) else { return d };
        let Some(style) = fe.game.sim.content().portrait_style.as_ref() else { return d };
        let rgba = img.to_rgba(&style.palette);
        d.set("size", img.size as i64);
        d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        d
    }

    #[func]
    fn minimap_rgba(&mut self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_mut() else { return d };
        let views = fe.game.sim.entity_views();
        let sim = &fe.game.sim;
        let map = sim.tile_map();
        let (w, h) = (map.width(), map.height());
        let in_ow = sim.in_overworld_map();
        let ow_grid = in_ow.then(|| &sim.world_state().grid);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let pos = GridPos::new(x, y);
                let idx = ((y * w + x) * 4) as usize;
                let c: [u8; 4] = if !sim.is_explored(pos) {
                    [10, 13, 20, 220]
                } else if let Some(grid) = ow_grid {
                    match grid.get(x, y).tile_code() {
                        13 | 14 => [40, 108, 128, 255],
                        16 | 17 => [110, 120, 138, 255],
                        19 => [156, 128, 84, 255],
                        _ => [46, 86, 64, 255],
                    }
                } else {
                    match map.get(pos) {
                        Tile::Wall => [72, 82, 98, 255],
                        Tile::Window => [138, 178, 198, 255],
                        Tile::StairsDown => [212, 168, 72, 255],
                        Tile::StairsUp => [116, 212, 192, 255],
                        Tile::PavedRoad => [64, 68, 76, 255],
                        Tile::WoodFloor => [88, 62, 42, 255],
                        Tile::JadeFloor => [52, 108, 92, 255],
                        Tile::Bridge => [148, 114, 72, 255],
                        Tile::CanalWater => [44, 112, 134, 255],
                        Tile::SwiftRiver => [54, 146, 182, 255],
                        Tile::HotSpring => [112, 198, 192, 255],
                        Tile::Floor => [28, 36, 48, 255],
                    }
                };
                rgba[idx..idx + 4].copy_from_slice(&c);
            }
        }
        for v in &views {
            if v.dead || (!v.visible && !v.is_player) {
                continue;
            }
            if v.pos.x < 0 || v.pos.x >= w || v.pos.y < 0 || v.pos.y >= h {
                continue;
            }
            let color: Option<[u8; 4]> = if v.is_player {
                Some([127, 232, 240, 255])
            } else if v.is_creature && v.hostile {
                Some([224, 92, 84, 255])
            } else if v.is_creature {
                Some([238, 198, 92, 255])
            } else {
                None
            };
            if let Some(col) = color {
                let rad = if v.is_player { 1 } else { 0 };
                for dy in -rad..=rad {
                    for dx in -rad..=rad {
                        let px = v.pos.x + dx;
                        let py = v.pos.y + dy;
                        if px >= 0 && px < w && py >= 0 && py < h {
                            let idx = ((py * w + px) * 4) as usize;
                            rgba[idx..idx + 4].copy_from_slice(&col);
                        }
                    }
                }
            }
        }
        d.set("width", w as i64);
        d.set("height", h as i64);
        d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        d
    }

    #[func]
    fn roll_random_name(&self, seed: i64) -> GString {
        let Some(pre) = self.preloaded.as_ref() else { return GString::from("Lin Wei") };
        let Some(pool) = pre.content.name_pools.get("jianghu_person") else {
            return GString::from("Lin Wei");
        };
        let mut rng = SimRng::derive(seed as u64, 0x4E41_4D45);
        GString::from(sim_core::names::generate(pool, &mut rng).as_str())
    }

    #[func]
    fn preview_character_portrait(&self, world_seed: i64, portrait_seed: i64, sex: GString, age: i32, physique: GString) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(pre) = self.preloaded.as_ref() else { return d };
        let sex_val = if sex.to_string().eq_ignore_ascii_case("female") { Sex::Female } else { Sex::Male };
        let phys_s = physique.to_string();
        let phys_opt = (!phys_s.is_empty() && phys_s != "none").then_some(phys_s.as_str());
        if let Some((size, rgba)) = sim_core::portrait::preview_rgba(
            &pre.content,
            world_seed as u64,
            portrait_seed as u64,
            sex_val,
            age.max(1) as u32,
            phys_opt,
        ) {
            d.set("size", size as i64);
            d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        }
        d
    }

    #[func]
    fn start_custom_game(&mut self, mods_dir: GString, spec: Dictionary) -> GString {
        let mods_str = mods_dir.to_string();
        if let Err(e) = self.ensure_preloaded(&mods_str) {
            return GString::from(e.as_str());
        }
        let pre = self.preloaded.as_ref().expect("preloaded");

        let seed = dict_i64(&spec, "seed", 1) as u64;
        let biome_s = dict_str(&spec, "biome");
        let biome = (!biome_s.is_empty()).then_some(biome_s);
        let permadeath = dict_bool(&spec, "permadeath", false);
        let sect_mode = dict_bool(&spec, "sect_mode", false);
        let load_quicksave = dict_bool(&spec, "load_quicksave", false);
        let continent_size = sim_core::worldgen::ContinentSize::from_id(&dict_str(&spec, "continent_size"));
        let history_years = dict_i64(&spec, "history_years", 400).clamp(0, 1000) as u32;

        let custom_char = if load_quicksave {
            None
        } else {
            let cspec = spec_from_dict(&spec);
            if !cspec.unbound_sandbox {
                let (spent, budget, _) = sim_core::scenarios::compute_destiny_points(&pre.content, &cspec);
                if spent > budget {
                    let msg = format!(
                        "Destiny points exceeded ({spent}/{budget}). Lower perks or enable Unbound Sandbox."
                    );
                    return GString::from(msg.as_str());
                }
            }
            Some(cspec)
        };

        let config = WorldConfig {
            seed,
            biome,
            protagonist: "wanderer".to_string(),
            sect_mode,
            character: custom_char,
            continent_size,
            history_years,
        };
        let save_path = self.resolved_save_path(&mods_str);
        match Frontend::from_preloaded(
            pre.content.clone(),
            pre.mod_report.clone(),
            pre.sprites.clone(),
            save_path,
            config,
            permadeath,
            load_quicksave,
            false,
        ) {
            Ok(mut fe) => {
                fe.ui.vi_keys = self.vi_keys_override;
                fe.set_touch_options(self.touch_mode_override, self.touch_tap_mode_override);
                fe.set_explore_stop_prefs(self.stop_explore_harvest_override, self.stop_explore_npc_override);
                fe.game.autosave_enabled = true;
                self.fe = Some(fe);
                GString::new()
            }
            Err(e) => GString::from(e.as_str()),
        }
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
        let mods_str = mods_dir.to_string();
        if let Err(e) = self.ensure_preloaded(&mods_str) {
            return GString::from(e.as_str());
        }
        let pre = self.preloaded.as_ref().expect("preloaded");
        let biome_str = biome.to_string();
        let biome_override = (!biome_str.is_empty()).then_some(biome_str);
        let config = WorldConfig { seed: seed as u64, biome: biome_override, ..Default::default() };
        let save_path = self.resolved_save_path(&mods_str);
        match Frontend::from_preloaded(
            pre.content.clone(),
            pre.mod_report.clone(),
            pre.sprites.clone(),
            save_path,
            config,
            permadeath,
            load_quicksave,
            open_profile,
        ) {
            Ok(mut fe) => {
                fe.ui.vi_keys = self.vi_keys_override;
                fe.set_touch_options(self.touch_mode_override, self.touch_tap_mode_override);
                fe.set_explore_stop_prefs(self.stop_explore_harvest_override, self.stop_explore_npc_override);
                fe.game.autosave_enabled = true;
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
        let in_ow = sim.in_overworld_map();
        let ow_grid = in_ow.then(|| &sim.world_state().grid);
        let mut out = Vec::with_capacity((map.width() * map.height()) as usize);
        for y in 0..map.height() {
            for x in 0..map.width() {
                let pos = GridPos::new(x, y);
                out.push(if !sim.is_explored(pos) {
                    tile_code::UNEXPLORED
                } else if let Some(grid) = ow_grid {
                    grid.get(x, y).tile_code()
                } else {
                    match map.get(pos) {
                        Tile::Wall => tile_code::WALL,
                        Tile::StairsDown => tile_code::STAIRS_DOWN,
                        Tile::StairsUp => tile_code::STAIRS_UP,
                        Tile::Window => tile_code::WINDOW,
                        Tile::PavedRoad => tile_code::PAVED_ROAD,
                        Tile::WoodFloor => tile_code::WOOD_FLOOR,
                        Tile::JadeFloor => tile_code::JADE_FLOOR,
                        Tile::Bridge => tile_code::BRIDGE,
                        Tile::CanalWater => tile_code::CANAL_WATER,
                        Tile::SwiftRiver => tile_code::SWIFT_RIVER,
                        Tile::HotSpring => tile_code::HOT_SPRING,
                        Tile::Floor => tile_code::FLOOR,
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
            d.set("hostile", v.hostile);
            d.set("dead", v.dead);
            d.set("hp", v.health.map_or(-1, |(hp, _)| hp));
            d.set("max_hp", v.health.map_or(-1, |(_, max)| max));
            out.push(&d);
        }
        out
    }

    #[func]
    fn overlays(&self) -> Array<Dictionary> {
        let mut out = Array::new();
        let Some(fe) = self.fe.as_ref() else { return out };
        for o in fe.overlay_views() {
            let mut d = Dictionary::new();
            d.set("x", o.pos.x);
            d.set("y", o.pos.y);
            d.set("glyph", GString::from(o.glyph.to_string()));
            d.set("palette_index", o.palette_index as i64);
            d.set("sprite", GString::from(o.sprite.as_deref().unwrap_or("")));
            d.set("banner", GString::from(o.banner.as_deref().unwrap_or("")));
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
        let Some(fe) = self.fe.as_ref() else { return Dictionary::new() };
        dict_roles(fe.game.palette_roles())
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
            d.set("kind", GString::from(m.kind.as_str()));
            d.set("title", GString::from(m.title.as_str()));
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
            d.set("active_tab", p.active_tab as i64);
            d.set("can_probe", p.can_probe);
            let tab_strs: Vec<GString> = p.tabs.iter().map(|s| GString::from(s.as_str())).collect();
            d.set("tabs", PackedStringArray::from(tab_strs.as_slice()));
            let mut gauges = Array::new();
            for g in p.gauges {
                let mut gd = Dictionary::new();
                gd.set("label", GString::from(g.label.as_str()));
                gd.set("value_text", GString::from(g.value_text.as_str()));
                gd.set("ratio", g.ratio as f64);
                gd.set("slot", g.slot as i64);
                gauges.push(&gd);
            }
            d.set("gauges", gauges);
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

    #[func]
    fn hud_json(&mut self) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{}");
        };
        let s = fe.hud_snapshot();
        let views = fe.game.sim.entity_views();
        let player_v = views.iter().find(|v| v.is_player).cloned();
        let time = fe.game.sim.time();
        let day_text = format!("Day {} · {} (T{})", time.day(), time.time_of_day().label(), time.ticks);
        let location_text = format!(
            "{} ({}) · F{}/{}",
            fe.game.sim.zone_name(),
            fe.game.sim.biome().name,
            fe.game.sim.current_floor() + 1,
            fe.game.sim.floor_count()
        );
        let (mut name, mut realm_stage, mut wallet_text, mut beauty_text, mut sanity_label, mut hygiene_label) =
            (String::new(), String::new(), String::from("0c"), String::new(), String::from("Lucid"), String::from("Clean"));
        let (mut hp, mut hp_max, mut qi, mut qi_max, mut progress, mut progress_max) = (0, 0, 0, 0, 0u32, 1u32);
        let (mut sanity, mut hygiene) = (90u8, 85u8);
        let mut hotbar = Vec::new();
        if let Some(pv) = player_v {
            name = pv.name;
            let (chp, mhp) = pv.health.unwrap_or((0, 0));
            hp = chp;
            hp_max = mhp;
            if let Some(c) = fe.game.sim.cultivation(pv.entity) {
                realm_stage = c.stage_label;
                qi = c.qi;
                qi_max = c.max_qi;
                progress = c.progress;
                progress_max = c.progress_required.max(1);
                for t in c.techniques.into_iter().take(8) {
                    hotbar.push(format!("{} [{}]", t.slot + 1, t.name));
                }
            }
            if let Some(w) = fe.game.sim.wallet(pv.entity) {
                wallet_text = w.short_label();
            }
            if let Some(ps) = fe.game.sim.world().get::<sim_core::persona_stats::PersonaStats>(pv.entity).copied() {
                let veiled = sim_core::persona_stats::is_face_veiled(fe.game.sim.world(), pv.entity);
                let imm = sim_core::persona_stats::is_immortal_tier(fe.game.sim.world(), pv.entity);
                beauty_text = sim_core::persona_stats::beauty_label(&ps, veiled, imm);
                sanity = ps.sanity;
                sanity_label = sim_core::persona_stats::sanity_label(ps.sanity).to_string();
                hygiene = ps.hygiene;
                hygiene_label = sim_core::persona_stats::hygiene_label(ps.hygiene).to_string();
            }
        }
        let touch_ctx = fe.touch_context();
        let vm = HudVm {
            status: s.status,
            status_danger: s.status_danger,
            help: s.help,
            info: s.info,
            log_lines: s.log_lines,
            name,
            realm_stage,
            hp,
            hp_max,
            qi,
            qi_max,
            progress,
            progress_max,
            wallet_text,
            location_text,
            day_text,
            beauty_text,
            sanity,
            sanity_label,
            hygiene,
            hygiene_label,
            hotbar,
            adjacent_npc_name: touch_ctx.adjacent_npc_name,
            adjacent_object_name: touch_ctx.adjacent_object_name,
            ground_item_count: touch_ctx.ground_item_count,
            stairs_label: touch_ctx.stairs_label,
            can_cancel: touch_ctx.can_cancel,
            has_pending_tap: touch_ctx.pending_tap.is_some(),
            pending_tap_x: touch_ctx.pending_tap.map_or(0, |p| p.x),
            pending_tap_y: touch_ctx.pending_tap.map_or(0, |p| p.y),
        };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    #[func]
    fn menu_json(&self) -> GString {
        let vm = match self.fe.as_ref().and_then(|fe| fe.menu_snapshot()) {
            Some(m) => MenuVm {
                active: true,
                kind: m.kind,
                title: m.title,
                x: m.x,
                y: m.y,
                width: m.width,
                row_height: m.row_height,
                padding: m.padding,
                footer: m.footer,
                rows: m.rows.into_iter().map(|(label, hovered)| MenuRowVm { label, hovered }).collect(),
            },
            None => MenuVm {
                active: false,
                kind: String::new(),
                title: String::new(),
                x: 0.0,
                y: 0.0,
                width: 0.0,
                row_height: 0.0,
                padding: 0.0,
                footer: None,
                rows: Vec::new(),
            },
        };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    #[func]
    fn inventory_panel_json(&mut self, vw: f32, vh: f32) -> GString {
        let vm = match self.fe.as_mut().and_then(|fe| fe.inventory_snapshot((vw, vh))) {
            Some(inv) => InventoryVm {
                active: true,
                x: inv.x,
                y: inv.y,
                width: inv.width,
                row_height: inv.row_height,
                padding: inv.padding,
                rows: inv.rows.into_iter().map(|(label, slot)| InventoryRowVm { label, slot }).collect(),
            },
            None => InventoryVm {
                active: false,
                x: 0.0,
                y: 0.0,
                width: 0.0,
                row_height: 0.0,
                padding: 0.0,
                rows: Vec::new(),
            },
        };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    #[func]
    fn set_window_position(&mut self, kind: GString, x: f32, y: f32, vw: f32, vh: f32) {
        if let Some(fe) = self.fe.as_mut() {
            fe.set_window_position(&kind.to_string(), x, y, vw, vh);
        }
    }

    #[func]
    fn profile_portrait_rgba(&mut self) -> PackedByteArray {
        self.fe
            .as_mut()
            .and_then(|fe| fe.profile_snapshot())
            .map_or_else(PackedByteArray::new, |p| PackedByteArray::from(p.portrait_rgba.as_slice()))
    }

    #[func]
    fn profile_panel_json(&mut self) -> GString {
        let vm = match self.fe.as_mut().and_then(|fe| fe.profile_snapshot()) {
            Some(p) => ProfileVm {
                active: true,
                title: p.title,
                portrait_size: p.portrait_size,
                active_tab: p.active_tab,
                can_probe: p.can_probe,
                tabs: p.tabs,
                gauges: p
                    .gauges
                    .into_iter()
                    .map(|g| GaugeVm {
                        label: g.label,
                        value_text: g.value_text,
                        ratio: g.ratio,
                        slot: g.slot,
                    })
                    .collect(),
                footer: p.footer,
                lines: p.lines.into_iter().map(|(text, slot)| TextSlotVm { text, slot }).collect(),
            },
            None => ProfileVm {
                active: false,
                title: String::new(),
                portrait_size: 0,
                active_tab: 0,
                can_probe: false,
                tabs: Vec::new(),
                gauges: Vec::new(),
                footer: String::new(),
                lines: Vec::new(),
            },
        };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    #[func]
    fn end_screen_json(&mut self) -> GString {
        let vm = match self.fe.as_mut().and_then(|fe| fe.end_screen_snapshot()) {
            Some(e) => EndScreenVm {
                active: true,
                title: e.title,
                title_slot: e.title_slot,
                footer: e.footer,
                lines: e.lines,
            },
            None => EndScreenVm {
                active: false,
                title: String::new(),
                title_slot: 0,
                footer: String::new(),
                lines: Vec::new(),
            },
        };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    #[func]
    fn modal_panel_json(&mut self) -> GString {
        let vm = match self.fe.as_mut().and_then(|fe| fe.modal_snapshot()) {
            Some(m) => ModalVm {
                active: true,
                title: m.title,
                footer: m.footer,
                lines: m.lines.into_iter().map(|(text, slot)| TextSlotVm { text, slot }).collect(),
            },
            None => ModalVm {
                active: false,
                title: String::new(),
                footer: String::new(),
                lines: Vec::new(),
            },
        };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    #[func]
    fn tutorial_chapters_json(&self) -> GString {
        let mobile = self.fe.as_ref().is_some_and(|fe| fe.ui.touch_mode);
        self.tutorial_chapters_json_for(mobile)
    }

    #[func]
    fn tutorial_chapters_json_for(&self, mobile: bool) -> GString {
        let list: Vec<TutorialChapterVm> = sim_core::tutorial::tutorial_chapters_for(mobile)
            .into_iter()
            .map(|c| TutorialChapterVm {
                chapter: c.chapter,
                title: c.title.to_string(),
                difficulty: c.difficulty.to_string(),
                summary: c.summary.to_string(),
                live_example: c.live_example.to_string(),
                can_continue_sandbox: c.can_continue_sandbox,
                steps: c.steps.iter().map(|s| (*s).to_string()).collect(),
            })
            .collect();
        GString::from(serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string()).as_str())
    }

    #[func]
    fn tutorial_ui_json(&mut self) -> GString {
        let vm = match self.fe.as_mut() {
            Some(fe) => {
                let s = fe.game.sim.tutorial_ui_snapshot_for(fe.ui.touch_mode);
                let (has_target_tile, target_x, target_y) = s
                    .target_tile
                    .map_or((false, 0, 0), |(x, y)| (true, x, y));
                TutorialUiVm {
                    active: s.active,
                    academy_mode: s.academy_mode,
                    chapter: s.chapter,
                    chapter_title: s.chapter_title,
                    completed: s.completed,
                    can_continue_sandbox: s.can_continue_sandbox,
                    safe_practice: s.safe_practice,
                    step_index: s.step_index,
                    step_total: s.step_total,
                    step_title: s.step_title,
                    objective: s.objective,
                    worked_example: s.worked_example,
                    has_target_tile,
                    target_x,
                    target_y,
                    target_tile_label: s.target_tile_label,
                    target_hud_action: s.target_hud_action,
                }
            }
            None => TutorialUiVm {
                active: false,
                academy_mode: false,
                chapter: 1,
                chapter_title: String::new(),
                completed: false,
                can_continue_sandbox: false,
                safe_practice: false,
                step_index: 0,
                step_total: 0,
                step_title: String::new(),
                objective: String::new(),
                worked_example: String::new(),
                has_target_tile: false,
                target_x: 0,
                target_y: 0,
                target_tile_label: String::new(),
                target_hud_action: String::new(),
            },
        };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    #[func]
    fn set_tutorial_safe_practice(&mut self, enabled: bool) {
        if let Some(fe) = self.fe.as_mut() {
            fe.game.sim.set_tutorial_safe_practice(enabled);
            fe.game.revision += 1;
            fe.ui.revision += 1;
        }
    }

    #[func]
    fn continue_tutorial_in_sandbox(&mut self) {
        if let Some(fe) = self.fe.as_mut() {
            fe.game.sim.continue_tutorial_in_sandbox();
            fe.game.revision += 1;
            fe.ui.revision += 1;
        }
    }

    #[func]
    fn dao_compendium_json(&self, category: i32, query: GString) -> GString {
        let q = query.to_string();
        let entries: Vec<CompendiumEntryVm> = sim_core::tutorial::query_dao_compendium(category, &q)
            .into_iter()
            .map(|e| CompendiumEntryVm {
                category: e.category,
                title: e.title.to_string(),
                hotkeys: e.hotkeys.to_string(),
                summary: e.summary.to_string(),
                worked_example: e.worked_example.to_string(),
            })
            .collect();
        let controls = if category <= 0 {
            let ql = q.trim().to_ascii_lowercase();
            let mobile = self.fe.as_ref().is_some_and(|fe| fe.ui.touch_mode);
            let mut combined = Vec::new();
            if mobile {
                for line in [
                    "Touch HUD & Mobile Controls:",
                    "  8-Way D-Pad    Walk step-by-step (center dot waits a turn)",
                    "  Quick Pills    Talk / NPC Menu / Use / Get / Stairs / Here / Back",
                    "  Tap Adjacent   Talk to villagers, strike enemies, harvest/use props",
                    "  Tap Distant    Preview tile (tap again to confirm walk)",
                    "  Tap-and-Hold   Right-click context menu (or 2-finger quick tap)",
                    "  1-Finger Drag  Pan camera or scroll open menu; 2-Finger Pinch: Zoom",
                    "  Drag Bars      Grab top grip bar on Crafting/Inv/Modals to move windows",
                    "",
                ] {
                    combined.push((line.to_string(), 29u8));
                }
            }
            let modal = frontend::ui::build_controls_modal(29, 30, 10);
            combined.extend(modal.lines);
            combined
                .into_iter()
                .filter(|(text, _)| ql.is_empty() || text.to_ascii_lowercase().contains(&ql))
                .map(|(text, slot)| TextSlotVm { text, slot })
                .collect()
        } else {
            Vec::new()
        };
        let vm = DaoCompendiumVm { category, query: q, entries, controls };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    #[func]
    fn world_atlas_data(&mut self, overlay_mode: i32) -> Dictionary {
        use sim_core::worldgen::{ClimateProvince, OverworldTerrain};
        use sim_core::world_sim::SiteKind;
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_ref() else { return d };
        let sim = &fe.game.sim;
        let ws = sim.world_state();
        let (w, h) = (ws.grid.width(), ws.grid.height());
        if w <= 0 || h <= 0 {
            return d;
        }
        let (px, py) = ws.player_overworld_pos();
        let cur_prov = ws.grid.province_at(px, py);
        let cur_ter = ws.grid.get(px, py);
        let has_skiff = sim.player_has_skiff();
        let has_mount = sim.player_has_mount();

        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let t = ws.grid.get(x, y);
                let prov = ws.grid.province_at(x, y);
                let mut col: [u8; 3] = match overlay_mode {
                    1 => {
                        // Faction territory overlay (nearest discovered site within 24 tiles).
                        let mut best_d2 = 24 * 24 + 1;
                        let mut fac = "";
                        for s in &ws.sites {
                            let d2 = (x - s.x) * (x - s.x) + (y - s.y) * (y - s.y);
                            if d2 < best_d2 {
                                best_d2 = d2;
                                fac = s.faction.as_str();
                            }
                        }
                        let base = match t {
                            OverworldTerrain::River | OverworldTerrain::DeepWater => [26u8, 62, 98],
                            OverworldTerrain::HighPeaks | OverworldTerrain::SnowPeaks => [120, 128, 136],
                            _ => match fac {
                                "azure_cloud_sect" => [72, 148, 214],
                                "black_wind_bandits" => [196, 68, 72],
                                "mortal_imperial_court" | "orthodox_court" => [168, 108, 206],
                                "emerald_market" => [76, 178, 122],
                                "willow_ford" | "jianghu" => [194, 148, 78],
                                "censorate_clique" => [116, 178, 212],
                                "void_rebel_host" | "undead" => [156, 76, 132],
                                "beasts" => [118, 162, 74],
                                _ => [64, 72, 70],
                            },
                        };
                        if fac.is_empty() || matches!(t, OverworldTerrain::River | OverworldTerrain::DeepWater) {
                            base
                        } else {
                            let fade = ((best_d2 as f32).sqrt() / 24.0).clamp(0.0, 0.7);
                            [
                                (base[0] as f32 * (1.0 - fade * 0.45)) as u8,
                                (base[1] as f32 * (1.0 - fade * 0.45)) as u8,
                                (base[2] as f32 * (1.0 - fade * 0.45)) as u8,
                            ]
                        }
                    }
                    2 => {
                        // Spirit-vein density heat map.
                        let mut vein = match prov {
                            ClimateProvince::CentralJadePlains | ClimateProvince::SunderedHeavenfallBadlands => 35i32,
                            ClimateProvince::NorthernFrozenPeaks | ClimateProvince::EasternDragonSea => 25,
                            _ => 18,
                        };
                        if t == OverworldTerrain::SpiritValley {
                            vein += 65;
                        } else if t == OverworldTerrain::Road {
                            vein += 12;
                        } else if t == OverworldTerrain::DeepWater {
                            vein = 12;
                        }
                        for &(dx, dy, _) in &ws.dongfu_parcels {
                            let md = (x - dx).abs().max((y - dy).abs());
                            if md < 10 {
                                vein += (10 - md) * 5;
                            }
                        }
                        for s in ws.sites.iter().filter(|s| s.kind == SiteKind::SecretRealm) {
                            let md = (x - s.x).abs().max((y - s.y).abs());
                            if md < 12 {
                                vein += (12 - md) * 4;
                            }
                        }
                        let heat = vein.clamp(0, 100) as f32 / 100.0;
                        [
                            (22.0 + heat * 96.0) as u8,
                            (34.0 + heat * 192.0) as u8,
                            (48.0 + heat * 176.0) as u8,
                        ]
                    }
                    3 => {
                        // Landmarks, Teleport Arrays & Exploration fog.
                        let explored_row = ws.overworld_explored.get(y as usize);
                        let seen = explored_row
                            .and_then(|r| r.as_bytes().get(x as usize))
                            .is_some_and(|&b| b == b'1' || b == b'#');
                        let pcol = prov.atlas_rgba();
                        let base = match t {
                            OverworldTerrain::DeepWater => [26u8, 66, 108],
                            OverworldTerrain::River => [46, 104, 152],
                            OverworldTerrain::Road => [186, 156, 98],
                            OverworldTerrain::HighPeaks | OverworldTerrain::SnowPeaks => [182, 192, 204],
                            OverworldTerrain::SpiritValley => [78, 212, 184],
                            _ => [pcol[0], pcol[1], pcol[2]],
                        };
                        if seen {
                            base
                        } else {
                            [base[0] / 3, base[1] / 3, base[2] / 3]
                        }
                    }
                    _ => {
                        // Terrain & 6 Macro-Provinces.
                        let pcol = prov.atlas_rgba();
                        match t {
                            OverworldTerrain::DeepWater => [24u8, 68, 114],
                            OverworldTerrain::River => [52, 124, 178],
                            OverworldTerrain::Road => [198, 168, 108],
                            OverworldTerrain::SpiritValley => [78, 218, 192],
                            OverworldTerrain::SnowPeaks => [226, 236, 246],
                            OverworldTerrain::HighPeaks => [146, 152, 162],
                            OverworldTerrain::Hills => [
                                ((pcol[0] as u16 + 116) / 2) as u8,
                                ((pcol[1] as u16 + 112) / 2) as u8,
                                ((pcol[2] as u16 + 96) / 2) as u8,
                            ],
                            OverworldTerrain::BambooForest => [
                                (pcol[0] as f32 * 0.65) as u8,
                                ((pcol[1] as u16 + 128) / 2) as u8,
                                (pcol[2] as f32 * 0.72) as u8,
                            ],
                            OverworldTerrain::SpiritMarsh => [
                                (pcol[0] as f32 * 0.72) as u8,
                                ((pcol[1] as u16 + 98) / 2) as u8,
                                ((pcol[2] as u16 + 124) / 2) as u8,
                            ],
                            OverworldTerrain::Plains => [pcol[0], pcol[1], pcol[2]],
                        }
                    }
                };
                if !ws.dongfu_parcels.is_empty() && ws.dongfu_parcels.iter().any(|&(dx, dy, _)| dx == x && dy == y) {
                    col = [242, 206, 92];
                }
                let idx = ((y * w + x) * 4) as usize;
                rgba[idx] = col[0];
                rgba[idx + 1] = col[1];
                rgba[idx + 2] = col[2];
                rgba[idx + 3] = 255;
            }
        }

        let mut paint_marker = |mx: i32, my: i32, rad: i32, col: [u8; 3]| {
            for dy in -rad..=rad {
                for dx in -rad..=rad {
                    let (nx, ny) = (mx + dx, my + dy);
                    if (0..w).contains(&nx) && (0..h).contains(&ny) {
                        let k = ((ny * w + nx) * 4) as usize;
                        rgba[k] = col[0];
                        rgba[k + 1] = col[1];
                        rgba[k + 2] = col[2];
                        rgba[k + 3] = 255;
                    }
                }
            }
        };

        let mut sites_arr = Array::new();
        for s in &ws.sites {
            if !s.discovered && overlay_mode != 2 {
                continue;
            }
            if s.discovered {
                let is_array = s.procedural_tag.as_deref() == Some("provincial_teleport_array");
                let scol = if is_array {
                    [255, 224, 96]
                } else {
                    match s.kind {
                        SiteKind::Village => [236, 226, 178],
                        SiteKind::MarketTown => [246, 198, 92],
                        SiteKind::ImperialCapital => [255, 215, 64],
                        SiteKind::Sect => [116, 204, 248],
                        SiteKind::BanditFortress => [228, 86, 86],
                        SiteKind::SecretRealm => [198, 132, 248],
                        SiteKind::Wilds => [146, 222, 146],
                    }
                };
                paint_marker(s.x, s.y, 1, scol);
                let mut sd = Dictionary::new();
                sd.set("id", s.id as i64);
                sd.set("name", GString::from(s.name.as_str()));
                sd.set("kind", GString::from(s.kind.label()));
                sd.set("tag", GString::from(s.procedural_tag.as_deref().unwrap_or("")));
                sd.set("x", s.x as i64);
                sd.set("y", s.y as i64);
                sd.set("faction", GString::from(s.faction.as_str()));
                sd.set("cleared", s.cleared);
                sd.set("province", GString::from(ws.grid.province_at(s.x, s.y).name()));
                sites_arr.push(&sd);
            }
        }
        paint_marker(px, py, 1, [255, 64, 64]);
        let pidx = ((py.clamp(0, h - 1) * w + px.clamp(0, w - 1)) * 4) as usize;
        rgba[pidx] = 255;
        rgba[pidx + 1] = 255;
        rgba[pidx + 2] = 255;

        d.set("width", w as i64);
        d.set("height", h as i64);
        d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        d.set("player_x", px as i64);
        d.set("player_y", py as i64);
        d.set("province", GString::from(cur_prov.name()));
        d.set("terrain", GString::from(cur_ter.label()));
        d.set("has_skiff", has_skiff);
        d.set("has_mount", has_mount);
        d.set("sword_flight", ws.sword_flight);
        d.set("in_overworld", sim.in_overworld_map());
        d.set("sites", sites_arr);
        d
    }

    #[func]
    fn atlas_tile_info(&self, tx: i32, ty: i32) -> GString {
        let Some(fe) = self.fe.as_ref() else { return GString::new() };
        let ws = fe.game.sim.world_state();
        let (w, h) = (ws.grid.width(), ws.grid.height());
        if tx < 0 || ty < 0 || tx >= w || ty >= h {
            return GString::new();
        }
        let prov = ws.grid.province_at(tx, ty);
        let ter = ws.grid.get(tx, ty);
        let site_note = ws
            .sites
            .iter()
            .filter(|s| s.discovered && (s.x - tx).abs().max((s.y - ty).abs()) <= 2)
            .min_by_key(|s| (s.x - tx).abs() + (s.y - ty).abs())
            .map_or(String::new(), |s| format!(" · {} [{}]", s.name, s.kind.label()));
        let s = format!("[{tx},{ty}] {} · {}{site_note}", prov.name(), ter.label());
        GString::from(s.as_str())
    }

    #[func]
    fn atlas_travel_to(&mut self, tx: i32, ty: i32) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("No active game.");
        };
        if !fe.game.sim.in_overworld_map()
            && let Err(e) = fe.game.sim.enter_overworld()
        {
            return GString::from(e.as_str());
        }
        let (w, h) = fe.game.sim.world_state().ow_dims();
        let goal = GridPos::new(tx.clamp(1, (w - 2).max(1)), ty.clamp(1, (h - 2).max(1)));
        fe.game.sim.submit(sim_core::Action::TravelTo(goal));
        fe.game.outcome = fe.game.sim.advance_until_input();
        fe.ui.mode = frontend::ui::InputMode::Normal;
        fe.game.generation += 1;
        fe.game.revision += 1;
        fe.ui.revision += 1;
        let (px, py) = fe.game.sim.world_state().player_overworld_pos();
        let prov = fe.game.sim.world_state().grid.province_at(px, py).name();
        let msg = format!("Arrived at [{px},{py}] ({prov}). Press '>' to enter local tile.");
        GString::from(msg.as_str())
    }

    #[func]
    fn atlas_teleport_array(&mut self, site_id: i64) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("No active game.");
        };
        match fe.game.sim.travel_provincial_array(site_id as u16) {
            Ok(msg) => {
                fe.game.outcome = fe.game.sim.advance_until_input();
                fe.ui.mode = frontend::ui::InputMode::Normal;
                fe.game.generation += 1;
                fe.game.revision += 1;
                fe.ui.revision += 1;
                GString::from(msg.as_str())
            }
            Err(e) => GString::from(e.as_str()),
        }
    }

    #[func]
    fn weaver_reset(&mut self, seed: i64, continent_size: GString, target_years: i32) -> Dictionary {
        let Some(pre) = self.preloaded.as_ref() else { return Dictionary::new() };
        let wseed = seed.max(1) as u64;
        let csize = sim_core::worldgen::ContinentSize::from_id(&continent_size.to_string());
        let tgt = target_years.clamp(50, 1000) as u32;
        let (grid, sites) = sim_core::worldgen::generate_world_map_sized(
            wseed,
            "Willow Ford",
            sim_core::world_sim::SiteKind::Village,
            "willow_ford",
            "river_village",
            Some("misty_bamboo_forest".to_string()),
            &pre.content,
            csize,
        );
        let ledger = sim_core::world_history::WorldHistoryLedger::new(wseed, tgt);
        self.weaver = Some(HistoryWeaverPreview { seed: wseed, grid, sites, ledger });
        self.weaver_snapshot_dict()
    }

    #[func]
    fn weaver_step(&mut self, delta_years: i32) -> Dictionary {
        let Some(pre) = self.preloaded.as_ref() else { return Dictionary::new() };
        if self.weaver.is_none() {
            return self.weaver_reset(42, GString::from("continental"), 400);
        }
        if let Some(wv) = self.weaver.as_mut() {
            let rem = wv.ledger.target_years.saturating_sub(wv.ledger.current_year);
            let step = (delta_years.max(0) as u32).min(rem);
            if step > 0 {
                wv.ledger.step_years(&pre.content, &mut wv.grid, &mut wv.sites, step);
            }
        }
        self.weaver_snapshot_dict()
    }

    #[func]
    fn weaver_encyclopedia(&self, category: i32) -> PackedStringArray {
        let mut out = PackedStringArray::new();
        let Some(wv) = self.weaver.as_ref() else { return out };
        if category == 5 {
            out.push(&format!(
                "Geography, Climate Provinces & Generated Settlements ({}x{} Continent, {} Sites):",
                wv.grid.width(),
                wv.grid.height(),
                wv.sites.len()
            ));
            for prov in sim_core::worldgen::ClimateProvince::ALL {
                let cnt = wv
                    .sites
                    .iter()
                    .filter(|s| wv.grid.province_at(s.x, s.y) == prov)
                    .count();
                out.push(&format!("  {} — {} site(s) · {}", prov.name(), cnt, prov.weather_hazard_note()));
            }
            out.push("");
            out.push("Discovered Settlements, Sects & Ruins:");
            let mut sorted_sites: Vec<&sim_core::world_sim::OverworldSite> = wv.sites.iter().collect();
            sorted_sites.sort_by_key(|s| (s.id, s.x, s.y));
            for s in sorted_sites.into_iter().take(24) {
                let prov = wv.grid.province_at(s.x, s.y);
                out.push(&format!(
                    "  [{},{}] {} — {:?} ({} · Faction: {})",
                    s.x,
                    s.y,
                    s.name,
                    s.kind,
                    prov.name(),
                    s.faction
                ));
            }
            return out;
        }
        for (line, _) in wv.ledger.encyclopedia_lines(category.max(0) as usize) {
            out.push(&line);
        }
        out
    }

    fn weaver_snapshot_dict(&self) -> Dictionary {
        use sim_core::worldgen::OverworldTerrain;
        use sim_core::world_sim::SiteKind;
        let mut d = Dictionary::new();
        let Some(wv) = self.weaver.as_ref() else { return d };
        let (w, h) = (wv.grid.width(), wv.grid.height());
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let t = wv.grid.get(x, y);
                let pcol = wv.grid.province_at(x, y).atlas_rgba();
                let col = match t {
                    OverworldTerrain::DeepWater => [24u8, 68, 114],
                    OverworldTerrain::River => [52, 124, 178],
                    OverworldTerrain::Road => [198, 168, 108],
                    OverworldTerrain::SpiritValley => [78, 218, 192],
                    OverworldTerrain::SnowPeaks => [226, 236, 246],
                    OverworldTerrain::HighPeaks => [146, 152, 162],
                    OverworldTerrain::Hills => [((pcol[0] as u16 + 116) / 2) as u8, ((pcol[1] as u16 + 112) / 2) as u8, ((pcol[2] as u16 + 96) / 2) as u8],
                    OverworldTerrain::BambooForest => [(pcol[0] as f32 * 0.65) as u8, ((pcol[1] as u16 + 128) / 2) as u8, (pcol[2] as f32 * 0.72) as u8],
                    OverworldTerrain::SpiritMarsh => [(pcol[0] as f32 * 0.72) as u8, ((pcol[1] as u16 + 98) / 2) as u8, ((pcol[2] as u16 + 124) / 2) as u8],
                    OverworldTerrain::Plains => [pcol[0], pcol[1], pcol[2]],
                };
                let k = ((y * w + x) * 4) as usize;
                rgba[k] = col[0];
                rgba[k + 1] = col[1];
                rgba[k + 2] = col[2];
                rgba[k + 3] = 255;
            }
        }
        let mut paint_sq = |mx: i32, my: i32, rad: i32, c: [u8; 3]| {
            for dy in -rad..=rad {
                for dx in -rad..=rad {
                    let (nx, ny) = (mx + dx, my + dy);
                    if (0..w).contains(&nx) && (0..h).contains(&ny) {
                        let k = ((ny * w + nx) * 4) as usize;
                        rgba[k] = c[0];
                        rgba[k + 1] = c[1];
                        rgba[k + 2] = c[2];
                        rgba[k + 3] = 255;
                    }
                }
            }
        };
        for s in &wv.sites {
            let tag = s.procedural_tag.as_deref().unwrap_or("");
            let c = if tag.starts_with("causal_ruin:") {
                [238, 68, 76]
            } else if tag.starts_with("sword_scar_canyon:") || tag.starts_with("thunder_crater:") {
                [216, 134, 255]
            } else if tag == "provincial_teleport_array" {
                [255, 224, 96]
            } else {
                match s.kind {
                    SiteKind::Village | SiteKind::MarketTown => [244, 208, 120],
                    SiteKind::Sect => [116, 204, 248],
                    _ => [164, 224, 152],
                }
            };
            paint_sq(s.x, s.y, if tag.starts_with("causal_ruin:") || tag.starts_with("sword_scar") { 2 } else { 1 }, c);
        }

        let mut events = PackedStringArray::new();
        for (yr, ev) in wv.ledger.timeline.iter().rev().take(12) {
            events.push(&format!("[Yr {yr}] {ev}"));
        }
        d.set("seed", wv.seed as i64);
        d.set("current_year", wv.ledger.current_year as i64);
        d.set("target_years", wv.ledger.target_years as i64);
        d.set("era_name", GString::from(wv.ledger.active_era_name()));
        d.set("era_theme", GString::from(wv.ledger.active_era_theme()));
        d.set("width", w as i64);
        d.set("height", h as i64);
        d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        d.set("recent_events", events);
        d.set("figures_count", wv.ledger.figures.len() as i64);
        d.set("conflicts_count", wv.ledger.conflicts.len() as i64);
        d.set("fallen_count", wv.ledger.fallen_sects.len() as i64);
        d.set("relics_count", wv.ledger.relics.len() as i64);
        d.set("finished", wv.ledger.current_year >= wv.ledger.target_years);
        d
    }
}
