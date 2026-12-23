//! Engine-agnostic game session wrapper over [`sim_core::Simulation`].

use sim_core::content::{BiomeRoles, Rgb8};
use sim_core::{Action, AdvanceOutcome, CharacterSpec, ContentRegistry, SaveGame, SimError, Simulation, WorldConfig};
use std::path::PathBuf;

pub fn now_unix_sec() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Running game state plus persistence metadata.
pub struct Game {
    pub sim: Simulation,
    pub content: ContentRegistry,
    pub seed: u64,
    pub biome_override: Option<String>,
    pub sect_mode: bool,
    pub character: Option<CharacterSpec>,
    pub outcome: AdvanceOutcome,
    /// Bumped whenever the active floor or world changes.
    pub generation: u64,
    /// Bumped whenever simulation state may have changed.
    pub revision: u64,
    /// Quicksave location.
    pub save_path: PathBuf,
    /// Permadeath: deletes quicksave when the protagonist dies.
    pub permadeath: bool,
    /// Whether automatic region/floor travel saves to `autosave.json` in [`Self::saves_dir`].
    pub autosave_enabled: bool,
    /// Loaded mods, overrides, and any quarantined broken-mod diagnostics.
    pub mod_report: sim_core::content::ModValidationReport,
}

const OVERWORLD_PALETTE: [Rgb8; 32] = [
    // 0..=7: deep ink & cobalt-indigo ocean shadows
    Rgb8 { r: 0x08, g: 0x0c, b: 0x14 },
    Rgb8 { r: 0x0e, g: 0x17, b: 0x26 },
    Rgb8 { r: 0x15, g: 0x24, b: 0x3b },
    Rgb8 { r: 0x1d, g: 0x33, b: 0x54 },
    Rgb8 { r: 0x26, g: 0x44, b: 0x6e },
    Rgb8 { r: 0x31, g: 0x57, b: 0x8a },
    Rgb8 { r: 0x41, g: 0x6c, b: 0xa3 },
    Rgb8 { r: 0x56, g: 0x84, b: 0xbd },
    // 8..=11: weathered stone, basalt & cobble road
    Rgb8 { r: 0x36, g: 0x31, b: 0x2b },
    Rgb8 { r: 0x4a, g: 0x43, b: 0x3b },
    Rgb8 { r: 0x61, g: 0x58, b: 0x4d },
    Rgb8 { r: 0x7a, g: 0x70, b: 0x62 },
    // 12..=15: violet miasma (12) + warm desert sandstone/ochre/sand (13..=15)
    Rgb8 { r: 0x6e, g: 0x4d, b: 0x82 },
    Rgb8 { r: 0x9c, g: 0x78, b: 0x44 },
    Rgb8 { r: 0xc2, g: 0x99, b: 0x5b },
    Rgb8 { r: 0xe3, g: 0xbf, b: 0x82 },
    // 16..=23: lush emerald greens (16..=20), spirit-jade (21), frost-ice (22..=23)
    Rgb8 { r: 0x1b, g: 0x47, b: 0x30 },
    Rgb8 { r: 0x28, g: 0x63, b: 0x41 },
    Rgb8 { r: 0x39, g: 0x82, b: 0x55 },
    Rgb8 { r: 0x52, g: 0xa3, b: 0x6c },
    Rgb8 { r: 0x76, g: 0xc4, b: 0x8a },
    Rgb8 { r: 0xa4, g: 0xe0, b: 0xb0 },
    Rgb8 { r: 0xcf, g: 0xee, b: 0xf5 },
    Rgb8 { r: 0xee, g: 0xfa, b: 0xff },
    // 24..=29: volcanic crimson -> imperial vermilion -> amber -> gold
    Rgb8 { r: 0x5c, g: 0x1a, b: 0x22 },
    Rgb8 { r: 0x8f, g: 0x28, b: 0x33 },
    Rgb8 { r: 0xbf, g: 0x3f, b: 0x49 },
    Rgb8 { r: 0xe3, g: 0x64, b: 0x54 },
    Rgb8 { r: 0xeb, g: 0x9b, b: 0x4b },
    Rgb8 { r: 0xf5, g: 0xcc, b: 0x58 },
    // 30: vivid azure-turquoise river/qi, 31: pure snow & white-jade highlight
    Rgb8 { r: 0x54, g: 0xd2, b: 0xeb },
    Rgb8 { r: 0xfd, g: 0xf9, b: 0xef },
];

impl Game {
    pub fn new(
        content: ContentRegistry,
        seed: u64,
        biome_override: Option<String>,
        save_path: PathBuf,
        permadeath: bool,
    ) -> Result<Self, SimError> {
        let config = WorldConfig { seed, biome: biome_override, ..Default::default() };
        Self::new_with_config(content, config, save_path, permadeath)
    }

    pub fn new_with_config(
        content: ContentRegistry,
        config: WorldConfig,
        save_path: PathBuf,
        permadeath: bool,
    ) -> Result<Self, SimError> {
        let seed = config.seed;
        let biome_override = config.biome.clone();
        let sect_mode = config.sect_mode;
        let character = config.character.clone();
        let mut sim = Simulation::new(content.clone(), config)?;
        let outcome = sim.advance_until_input();
        Ok(Self {
            sim,
            content,
            seed,
            biome_override,
            sect_mode,
            character,
            outcome,
            generation: 1,
            revision: 1,
            save_path,
            permadeath,
            autosave_enabled: false,
            mod_report: sim_core::content::ModValidationReport::default(),
        })
    }

    /// Directory containing quicksave/autosave/protected save slots.
    pub fn saves_dir(&self) -> Option<PathBuf> {
        self.save_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(PathBuf::from)
    }

    /// Snapshot with player-facing slot metadata & timestamp stamped.
    pub fn stamped_save(&mut self, slot_label: &str, locked: bool) -> SaveGame {
        let mut save = self.sim.save();
        save.slot_label = slot_label.to_string();
        save.locked = locked;
        save.saved_unix_sec = now_unix_sec();
        save
    }

    /// Separate region/floor-travel autosave into `autosave.json` without touching manual or locked copies.
    pub fn autosave(&mut self) -> Result<PathBuf, String> {
        if !self.autosave_enabled || self.outcome == AdvanceOutcome::PlayerDead {
            return Err("Autosave inactive.".to_string());
        }
        if self.sim.tutorial_state().active
            || self.sim.tutorial_state().academy_mode
            || self.sim.in_dev_arena()
        {
            return Err("Tutorial/Dev-Arena sessions do not overwrite adventure autosave.".to_string());
        }
        let Some(dir) = self.saves_dir() else {
            return Err("No saves directory configured.".to_string());
        };
        let _ = std::fs::create_dir_all(&dir);
        let auto_path = dir.join("autosave.json");
        let save = self.stamped_save("Autosave (Region Travel)", false);
        save.write_to(&auto_path).map_err(|e| e.to_string())?;
        Ok(auto_path)
    }

    /// Location key used to detect real map/floor/site transitions for autosave & view resets.
    pub fn travel_loc_key(&self) -> (bool, u16, u8, String) {
        (
            self.sim.in_overworld_map(),
            self.sim.world_state().current_site,
            self.sim.current_floor(),
            self.sim.zone_name().to_string(),
        )
    }

    /// Submit a player action and run the world until input is needed (or 1 interactive auto-step).
    pub fn act(&mut self, action: Action) {
        if self.outcome == AdvanceOutcome::PlayerDead {
            return;
        }
        let loc_before = self.travel_loc_key();
        self.outcome = self.sim.start_interactive_action(action);
        if self.travel_loc_key() != loc_before {
            self.generation += 1;
        }
        if self.outcome == AdvanceOutcome::PlayerDead && self.permadeath {
            if self.sim.diyu_continuity().diyu_revival_exhausted {
                let _ = std::fs::remove_file(&self.save_path);
                if let Some(dir) = self.saves_dir() {
                    let _ = std::fs::remove_file(dir.join("autosave.json"));
                }
            } else {
                let _ = self.stamped_save("Fallen (Diyu Trial Pending)", false).write_to(&self.save_path);
                let _ = self.autosave();
            }
        }
        self.revision += 1;
    }

    pub fn is_auto_running(&mut self) -> bool {
        self.outcome != AdvanceOutcome::PlayerDead && self.sim.is_auto_running()
    }

    pub fn step_auto(&mut self) {
        if !self.is_auto_running() {
            return;
        }
        let loc_before = self.travel_loc_key();
        self.outcome = self.sim.step_auto_once();
        if self.travel_loc_key() != loc_before {
            self.generation += 1;
        }
        if self.outcome == AdvanceOutcome::PlayerDead && self.permadeath {
            if self.sim.diyu_continuity().diyu_revival_exhausted {
                let _ = std::fs::remove_file(&self.save_path);
                if let Some(dir) = self.saves_dir() {
                    let _ = std::fs::remove_file(dir.join("autosave.json"));
                }
            } else {
                let _ = self.stamped_save("Fallen (Diyu Trial Pending)", false).write_to(&self.save_path);
                let _ = self.autosave();
            }
        }
        self.revision += 1;
    }

    pub fn cancel_auto(&mut self) {
        if self.is_auto_running() {
            self.sim.cancel_auto();
            self.outcome = AdvanceOutcome::AwaitingInput;
            self.revision += 1;
        }
    }

    /// Write the quicksave. Returns a status line for the UI.
    pub fn save(&mut self) -> Result<String, String> {
        if self.outcome == AdvanceOutcome::PlayerDead {
            return Err("The dead cannot save.".to_string());
        }
        let is_system_slot = self
            .save_path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n == "quicksave.json" || n == "autosave.json");
        let target = if !is_system_slot
            && self.save_path.exists()
            && SaveGame::read_from(&self.save_path).is_ok_and(|existing| existing.locked)
        {
            self.saves_dir()
                .map_or_else(|| self.save_path.clone(), |d| d.join("quicksave.json"))
        } else {
            self.save_path.clone()
        };
        if let Some(parent) = target.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        self.stamped_save("Quicksave", false)
            .write_to(&target)
            .map_err(|e| e.to_string())?;
        Ok(format!("Saved to {} (Quicksave · {}).", target.display(), sim_core::save::GAME_VERSION_STR))
    }

    /// Serialize the live run into JSON for clipboard backup or Web download.
    pub fn export_save_json(&mut self) -> Result<String, String> {
        if self.outcome == AdvanceOutcome::PlayerDead {
            return Err("The dead cannot export a save.".to_string());
        }
        Ok(self.stamped_save("Exported Save", false).to_json())
    }

    /// Validate and load a save JSON string into the live session and quicksave slot.
    pub fn import_save_json(&mut self, json: &str) -> Result<String, String> {
        let mut save = SaveGame::from_json(json).map_err(|e| e.to_string())?;
        save.locked = false;
        let mut sim = Simulation::load(self.content.clone(), &save).map_err(|e| e.to_string())?;
        if !self.save_path.as_os_str().is_empty() {
            if let Some(parent) = self.save_path.parent()
                && !parent.as_os_str().is_empty()
            {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = save.write_to(&self.save_path);
        }
        let pname = save
            .entities
            .iter()
            .find(|e| e.player || e.commander_cursor)
            .and_then(|e| e.name.as_deref())
            .unwrap_or("Wanderer")
            .to_string();
        self.outcome = sim.advance_until_input();
        self.sim = sim;
        self.seed = save.seed;
        self.generation += 1;
        self.revision += 1;
        Ok(format!("Imported {pname} · Turn {} · {}.", save.ticks, save.zone_name))
    }

    /// Replace the current game with the quicksave.
    pub fn load(&mut self) -> Result<String, String> {
        if !self.save_path.exists() {
            return Err(format!("No quicksave yet at {}. Press F2 to save.", self.save_path.display()));
        }
        let save = SaveGame::read_from(&self.save_path).map_err(|e| e.to_string())?;
        let mut sim = Simulation::load(self.content.clone(), &save).map_err(|e| e.to_string())?;
        self.outcome = sim.advance_until_input();
        self.sim = sim;
        self.seed = save.seed;
        self.generation += 1;
        self.revision += 1;
        Ok(format!("Loaded {} (turn {}).", self.save_path.display(), save.ticks))
    }

    /// Generate a fresh world with a new seed.
    pub fn restart(&mut self, seed: u64) -> Result<(), SimError> {
        let mut sim = Simulation::new(
            self.content.clone(),
            WorldConfig {
                seed,
                biome: self.biome_override.clone(),
                sect_mode: self.sect_mode,
                character: self.character.clone(),
                ..Default::default()
            },
        )?;
        self.outcome = sim.advance_until_input();
        self.sim = sim;
        self.seed = seed;
        self.generation += 1;
        self.revision += 1;
        Ok(())
    }

    pub fn palette_colors(&self) -> &[Rgb8] {
        if self.sim.in_overworld_map() {
            &OVERWORLD_PALETTE
        } else {
            &self.sim.biome().palette
        }
    }

    pub fn palette_roles(&self) -> BiomeRoles {
        self.sim.biome().roles
    }
}

/// Default quicksave path next to a `mods` folder: `<parent>/saves/quicksave.json`.
pub fn default_save_path(mods_dir: &std::path::Path) -> PathBuf {
    mods_dir.parent().map(PathBuf::from).unwrap_or_default().join("saves").join("quicksave.json")
}
