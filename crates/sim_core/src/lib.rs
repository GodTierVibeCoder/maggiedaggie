//! # sim_core
//!
//! Headless, deterministic simulation for Xianlu. Contains every game rule and
//! zero rendering / windowing / audio / input code. The Bevy client (or a test, or a
//! future server) drives it through [`Simulation`].
//!
//! Invariants:
//! - All randomness comes from [`rng::SimRng`] (`ChaCha8Rng`) seeded from [`rng::WorldSeed`].
//! - Content is loaded from `mods/**/*.toml`; nothing gameplay-tunable is hardcoded.
//! - Ordered collections only (`BTreeMap`/`BTreeSet`/`Vec`); never iterate a `HashMap`.
//! - Player control is just a component ([`components::DirectPlayerControl`]).

pub mod ascension_paths;
pub mod atlas_intel;
pub mod biaoju_caravan;
pub mod captivity;
pub mod chaos;
pub mod commerce;
pub mod companions;
pub mod components;
pub mod content;
pub mod continuity;
pub mod crafts;
pub mod crime_justice;
pub mod crucible_soul_depth;
pub mod cultivation;
pub mod dao_creation;
pub mod destiny;
pub mod dev_sandbox;
pub mod diyu_celestial;
pub mod dongfu;
pub mod duels;
pub mod dungeon;
pub mod ecology_phenomena;
pub mod events;
pub mod explore;
pub mod faction_wars;
pub mod family;
pub mod festivals;
pub mod fov;
pub mod furniture;
pub mod gear;
pub mod goldmine;
pub mod grid;
pub mod gu_worms;
pub mod heaven_court_depth;
pub mod immortal;
pub mod interact;
pub mod inventory_view;
pub mod items;
pub mod jianghu_code;
pub mod knowledge;
pub mod legacy_arts;
pub mod living_bonds;
pub mod lore_codex;
pub mod main_saga;
pub mod manuals;
pub mod mapgen;
pub mod martial_arts;
pub mod martial_medicine;
pub mod meridians;
pub mod mishaps;
pub mod mortal_empire;
pub mod names;
pub mod natal_alchemy;
pub mod nemesis;
pub mod non_human_world;
pub mod oaths;
pub mod organs;
pub mod overworld_map;
pub mod persona_stats;
pub mod poi_directory;
pub mod portrait;
pub mod possession;
pub mod profile;
pub mod rng;
pub mod save;
pub mod scene_popups;
pub mod quests;
pub mod regional_factions;
pub mod scenarios;
pub mod sealing;
pub mod sect;
pub mod sect_commander;
pub mod sect_politics;
pub mod sect_trials;
pub mod sim;
pub mod skills;
pub mod social;
pub mod spatial;
pub mod species;
pub mod storage_stacking;
pub mod surfaces;
pub mod swimming;
pub mod teahouse;
pub mod systems;
pub mod tactical_ai;
pub mod tactical_realms;
pub mod tianji_scrolls;
pub mod titles_epithets;
pub mod tutorial;
pub mod proc_events;
pub mod proc_systems;
pub mod wacky_mini;
pub mod weiya;
pub mod world_depth;
pub mod world_history;
pub mod world_sim;
pub mod worldgen;
pub mod wulin_assembly;

pub use components::Action;
pub use content::{ContentErrors, ContentRegistry, load_mods_dir, load_sources};
pub use grid::{Direction, GridPos, Tile, TileMap};
pub use inventory_view::{EquipSlotView, InventoryView, ItemView};
pub use sim::{
    AdvanceOutcome, BackgroundPreset, CharacterSpec, CustomFamilyMemberSpec, CustomFamilyRelation,
    EntityView, FamilyMemberTier, FamilyStartPlacement, SimError, Simulation, WorldConfig,
    character_backgrounds,
};
pub use save::{ReplayLog, SaveError, SaveGame};

/// Re-exported so clients can name `Entity` without depending on `bevy_ecs` directly.
pub use bevy_ecs::entity::Entity;
