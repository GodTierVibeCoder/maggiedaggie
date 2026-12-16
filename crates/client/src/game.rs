//! Bridge between Bevy and the headless [`Simulation`].

use bevy::prelude::*;
use sim_core::content::{BiomeRoles, PALETTE_SIZE};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, SimError, Simulation, WorldConfig};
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
}

impl Game {
    pub fn new(content: ContentRegistry, seed: u64, biome_override: Option<String>) -> Result<Self, SimError> {
        let mut sim = Simulation::new(
            content.clone(),
            WorldConfig { seed, biome: biome_override.clone(), ..Default::default() },
        )?;
        let outcome = sim.advance();
        Ok(Self { sim, content, seed, biome_override, outcome, generation: 1, revision: 1 })
    }

    /// Submit a player action and run the world until input is needed again.
    pub fn act(&mut self, action: Action) {
        if self.outcome == AdvanceOutcome::PlayerDead {
            return;
        }
        self.sim.submit(action);
        self.outcome = self.sim.advance();
        while self.outcome == AdvanceOutcome::BudgetExhausted {
            self.outcome = self.sim.advance();
        }
        self.revision += 1;
    }

    /// Generate a fresh world with a new seed.
    pub fn restart(&mut self, seed: u64) -> Result<(), SimError> {
        let mut sim = Simulation::new(
            self.content.clone(),
            WorldConfig { seed, biome: self.biome_override.clone(), ..Default::default() },
        )?;
        self.outcome = sim.advance();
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

/// Command-line options: `--seed <u64>`, `--biome <id>`, `--mods <dir>`, `--screenshot <png>`.
pub struct LaunchOptions {
    pub seed: u64,
    pub biome: Option<String>,
    pub mods_dir: PathBuf,
    pub screenshot: Option<PathBuf>,
}

impl LaunchOptions {
    pub fn from_args() -> Result<Self, String> {
        let mut seed = None;
        let mut biome = None;
        let mut mods_dir = None;
        let mut screenshot = None;
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
            match arg.as_str() {
                "--seed" => seed = Some(value("--seed")?.parse::<u64>().map_err(|e| format!("bad --seed: {e}"))?),
                "--biome" => biome = Some(value("--biome")?),
                "--mods" => mods_dir = Some(PathBuf::from(value("--mods")?)),
                "--screenshot" => screenshot = Some(PathBuf::from(value("--screenshot")?)),
                other => return Err(format!("unknown argument `{other}` (expected --seed, --biome, --mods, --screenshot)")),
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
        Ok(Self { seed, biome, mods_dir, screenshot })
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
