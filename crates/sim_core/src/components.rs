//! Flat ECS components. No inheritance: behaviour emerges from which components an entity has.

use crate::content::IntRange;
use crate::fov::TileSet;
use crate::grid::{Direction, GridPos};
use bevy_ecs::prelude::*;

/// Energy required to take one action.
pub const ACTION_COST: i32 = 100;

/// Spawn-order id. Used to break ties deterministically (never rely on `Entity` bit patterns).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StableId(pub u64);

/// Human-readable name (distinct from Bevy's debug `Name`).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct DisplayName(pub String);

/// Renderer-agnostic presentation hints taken from content definitions.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Appearance {
    pub glyph: char,
    /// Slot in the active biome palette.
    pub palette_index: u8,
    /// Optional sprite key; clients fall back to `glyph` if no sprite is registered.
    pub sprite: Option<String>,
}

/// Content id of the creature definition this entity was spawned from.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct CreatureKind(pub String);

/// Content id of the item definition this entity was spawned from.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct ItemKind(pub String);

/// Speed-based scheduling: each world tick adds `speed`; acting costs [`ACTION_COST`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Energy {
    pub current: i32,
    pub speed: i32,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Health {
    pub current: i32,
    pub max: i32,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Combat {
    pub damage: IntRange,
    /// Chance to hit, in percent.
    pub accuracy: u32,
}

#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Faction(pub String);

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vision {
    pub radius: i32,
}

/// Cells this entity can currently see. Recomputed by `update_vision` whenever the entity
/// moves, its vision radius changes, or the terrain changes.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct Viewshed {
    pub visible: TileSet,
    /// Position and radius the cached `visible` set was computed for.
    pub computed_for: Option<(GridPos, i32)>,
}

/// Occupies its cell; other blockers cannot move into it.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct BlocksMovement;

/// The entity's actions come from the human player's command queue.
/// Any creature can gain or lose this; nothing else is player-specific.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct DirectPlayerControl;

/// Autonomous hostile behaviour (chase & attack other factions, wander otherwise).
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct HostileAi;

/// Marks a dead creature; it no longer acts or blocks.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Dead;

/// Something an actor can do with its turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Pass the turn.
    Wait,
    /// Step one cell; bumping a hostile creature attacks it.
    Move(Direction),
    /// Melee an adjacent entity.
    Attack(Entity),
    /// Walk toward a cell over several turns (interrupted when hostiles come into view).
    TravelTo(GridPos),
}

/// The action an actor has chosen for its current turn.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Intent(pub Option<Action>);

/// Multi-turn travel goal (player click-to-travel today, colonist jobs later).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AutoTravel(pub Option<GridPos>);
