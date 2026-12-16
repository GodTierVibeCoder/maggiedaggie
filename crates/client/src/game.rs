//! Bridge between Bevy and the headless [`Simulation`].

use bevy::prelude::*;
use sim_core::content::{BiomeRoles, PALETTE_SIZE};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, SaveGame, SimError, Simulation, WorldConfig};
use std::path::PathBuf;

/// The running game. All rules live in `sim`; this only tracks what the client needs to redraw.
#[derive(Resource)]
pub struct Game {
    pub sim: Simulation,
    pub content: ContentRegistry,
    pub seed: u64,
    pub biome_override: Option<String>,
    pub outcome: AdvanceOutcome,
    /// Bumped when a new world is generated (terrain must be rebuilt).
    pub generation: u64,
    /// Bumped whenever simulation state may have changed (entities / HUD must be refreshed).
    pub revision: u64,
    /// Quicksave location.
    pub save_path: PathBuf,
    /// Permadeath: the save is deleted when the protagonist dies.
    pub permadeath: bool,
}

impl Game {
    pub fn new(
        content: ContentRegistry,
        seed: u64,
        biome_override: Option<String>,
        save_path: PathBuf,
        permadeath: bool,
    ) -> Result<Self, SimError> {
        let mut sim = Simulation::new(
            content.clone(),
            WorldConfig { seed, biome: biome_override.clone(), ..Default::default() },
        )?;
        let outcome = sim.advance_until_input();
        Ok(Self { sim, content, seed, biome_override, outcome, generation: 1, revision: 1, save_path, permadeath })
    }

    /// Submit a player action and run the world until input is needed again.
    pub fn act(&mut self, action: Action) {
        if self.outcome == AdvanceOutcome::PlayerDead {
            return;
        }
        self.sim.submit(action);
        let floor_before = self.sim.current_floor();
        self.outcome = self.sim.advance_until_input();
        if self.sim.current_floor() != floor_before {
            // New terrain: rebuild tiles (and re-palette sprites).
            self.generation += 1;
        }
        if self.outcome == AdvanceOutcome::PlayerDead && self.permadeath {
            let _ = std::fs::remove_file(&self.save_path);
        }
        self.revision += 1;
    }

    /// Write the quicksave. Returns a status line for the UI.
    pub fn save(&mut self) -> Result<String, String> {
        if self.outcome == AdvanceOutcome::PlayerDead {
            return Err("The dead cannot save.".to_string());
        }
        self.sim.save().write_to(&self.save_path).map_err(|e| e.to_string())?;
        Ok(format!("Saved to {}.", self.save_path.display()))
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
            WorldConfig { seed, biome: self.biome_override.clone(), ..Default::default() },
        )?;
        self.outcome = sim.advance_until_input();
        self.sim = sim;
        self.seed = seed;
        self.generation += 1;
        self.revision += 1;
        Ok(())
    }

    pub fn palette(&self) -> Palette {
        let biome = self.sim.biome();
        let mut colors = [Color::BLACK; PALETTE_SIZE];
        for (slot, rgb) in colors.iter_mut().zip(&biome.palette) {
            *slot = Color::srgb_u8(rgb.r, rgb.g, rgb.b);
        }
        Palette { colors, roles: biome.roles }
    }
}

/// The active biome's 32 colors. Every color the client draws comes from here.
#[derive(Resource, Clone)]
pub struct Palette {
    colors: [Color; PALETTE_SIZE],
    pub roles: BiomeRoles,
}

impl Palette {
    pub fn get(&self, index: u8) -> Color {
        self.colors[index as usize % PALETTE_SIZE]
    }

    pub fn role(&self, pick: impl Fn(&BiomeRoles) -> sim_core::content::PaletteIndex) -> Color {
        self.get(pick(&self.roles).0)
    }
}

/// Command-line options: `--seed <u64>`, `--biome <id>`, `--mods <dir>`, `--screenshot <png>`,
/// `--permadeath`, `--load` (start from the quicksave).
pub struct LaunchOptions {
    pub seed: u64,
    pub biome: Option<String>,
    pub mods_dir: PathBuf,
    pub screenshot: Option<PathBuf>,
    pub permadeath: bool,
    pub load: bool,
    /// Open the protagonist's profile screen at startup (for screenshots).
    pub profile: bool,
}

impl LaunchOptions {
    pub fn from_args() -> Result<Self, String> {
        let mut seed = None;
        let mut biome = None;
        let mut mods_dir = None;
        let mut screenshot = None;
        let mut permadeath = false;
        let mut load = false;
        let mut profile = false;
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
            match arg.as_str() {
                "--seed" => seed = Some(value("--seed")?.parse::<u64>().map_err(|e| format!("bad --seed: {e}"))?),
                "--biome" => biome = Some(value("--biome")?),
                "--mods" => mods_dir = Some(PathBuf::from(value("--mods")?)),
                "--screenshot" => screenshot = Some(PathBuf::from(value("--screenshot")?)),
                "--permadeath" => permadeath = true,
                "--load" => load = true,
                "--profile" => profile = true,
                other => {
                    return Err(format!(
                        "unknown argument `{other}` (expected --seed, --biome, --mods, --screenshot, --permadeath, --load, --profile)"
                    ));
                }
            }
        }
        // The seed only needs to differ between launches; the simulation itself stays deterministic.
        let seed = seed.unwrap_or_else(|| {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
        });
        let mods_dir = match mods_dir.or_else(|| std::env::var_os("MAGGIEDAGGIE_MODS").map(PathBuf::from)) {
            Some(dir) => dir,
            None => find_mods_dir().ok_or("could not find a `mods/core` folder; pass --mods <dir>")?,
        };
        Ok(Self { seed, biome, mods_dir, screenshot, permadeath, load, profile })
    }

    /// Quicksave path: `saves/quicksave.json` next to the mods folder.
    pub fn save_path(&self) -> PathBuf {
        self.mods_dir.parent().map(PathBuf::from).unwrap_or_default().join("saves").join("quicksave.json")
    }
}

/// Look for `mods/core` next to the working directory or the executable, walking up parents.
fn find_mods_dir() -> Option<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) {
        roots.push(exe_dir);
    }
    roots
        .into_iter()
        .flat_map(|root| root.ancestors().map(PathBuf::from).collect::<Vec<_>>())
        .map(|dir| dir.join("mods"))
        .find(|mods| mods.join("core").is_dir())
}
