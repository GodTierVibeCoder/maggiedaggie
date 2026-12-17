//! Engine-agnostic game session wrapper over [`sim_core::Simulation`].

use sim_core::content::{BiomeRoles, Rgb8};
use sim_core::{Action, AdvanceOutcome, CharacterSpec, ContentRegistry, SaveGame, SimError, Simulation, WorldConfig};
use std::path::PathBuf;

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
    /// Loaded mods, overrides, and any quarantined broken-mod diagnostics.
    pub mod_report: sim_core::content::ModValidationReport,
}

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
            mod_report: sim_core::content::ModValidationReport::default(),
        })
    }

    /// Submit a player action and run the world until input is needed (or 1 interactive auto-step).
    pub fn act(&mut self, action: Action) {
        if self.outcome == AdvanceOutcome::PlayerDead {
            return;
        }
        let floor_before = self.sim.current_floor();
        let ow_before = self.sim.world_state().player_overworld_pos();
        let zone_before = self.sim.zone_name().to_string();
        self.outcome = self.sim.start_interactive_action(action);
        if self.sim.current_floor() != floor_before
            || self.sim.world_state().player_overworld_pos() != ow_before
            || self.sim.zone_name() != zone_before
        {
            self.generation += 1;
        }
        if self.outcome == AdvanceOutcome::PlayerDead && self.permadeath {
            let _ = std::fs::remove_file(&self.save_path);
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
        let floor_before = self.sim.current_floor();
        let ow_before = self.sim.world_state().player_overworld_pos();
        let zone_before = self.sim.zone_name().to_string();
        self.outcome = self.sim.step_auto_once();
        if self.sim.current_floor() != floor_before
            || self.sim.world_state().player_overworld_pos() != ow_before
            || self.sim.zone_name() != zone_before
        {
            self.generation += 1;
        }
        if self.outcome == AdvanceOutcome::PlayerDead && self.permadeath {
            let _ = std::fs::remove_file(&self.save_path);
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
        if let Some(parent) = self.save_path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        self.sim.save().write_to(&self.save_path).map_err(|e| e.to_string())?;
        Ok(format!("Saved to {}.", self.save_path.display()))
    }

    /// Serialize the live run into JSON for clipboard backup or Web download.
    pub fn export_save_json(&mut self) -> Result<String, String> {
        if self.outcome == AdvanceOutcome::PlayerDead {
            return Err("The dead cannot export a save.".to_string());
        }
        Ok(self.sim.save().to_json())
    }

    /// Validate and load a save JSON string into the live session and quicksave slot.
    pub fn import_save_json(&mut self, json: &str) -> Result<String, String> {
        let save = SaveGame::from_json(json).map_err(|e| e.to_string())?;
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
        &self.sim.biome().palette
    }

    pub fn palette_roles(&self) -> BiomeRoles {
        self.sim.biome().roles
    }
}

/// Default quicksave path next to a `mods` folder: `<parent>/saves/quicksave.json`.
pub fn default_save_path(mods_dir: &std::path::Path) -> PathBuf {
    mods_dir.parent().map(PathBuf::from).unwrap_or_default().join("saves").join("quicksave.json")
}
