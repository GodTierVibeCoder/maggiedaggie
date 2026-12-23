//! Fast deterministic spatial occupancy and radius queries for the active chunk.
//!
//! Avoids repeated full-ECS table scans during combat, AI perception, formation ticks, and
//! sealing array enforcement. Always produces [`GridPos`] / [`Entity`] results sorted by
//! deterministic [`StableId`].

use crate::components::{BlocksMovement, Dead, MultiTileFootprint, PlacedFormation, StableId};
use crate::grid::GridPos;
use bevy_ecs::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

/// Ephemeral spatial lookup built from the active `World` on demand or kept as a cache resource.
#[derive(Resource, Debug, Clone, Default)]
pub struct SpatialIndex {
    pub blockers: BTreeMap<GridPos, Entity>,
    pub formations: BTreeMap<GridPos, Vec<Entity>>,
}

impl SpatialIndex {
    /// Build a deterministic spatial snapshot of living blockers and placed formations.
    pub fn snapshot(world: &mut World) -> Self {
        let mut blockers = BTreeMap::new();
        {
            let mut q = world.query_filtered::<(Entity, &GridPos, Option<&MultiTileFootprint>), (With<BlocksMovement>, Without<Dead>)>();
            for (e, pos, fp) in q.iter(world) {
                if let Some(fp) = fp {
                    fp.for_each_tile(*pos, |p| {
                        blockers.insert(p, e);
                    });
                } else {
                    blockers.insert(*pos, e);
                }
            }
        }
        let mut formations: BTreeMap<GridPos, Vec<Entity>> = BTreeMap::new();
        {
            let mut q = world.query::<(Entity, &GridPos, &PlacedFormation)>();
            for (e, pos, _) in q.iter(world) {
                formations.entry(*pos).or_default().push(e);
            }
        }
        Self { blockers, formations }
    }

    pub fn is_blocked(&self, pos: GridPos, except: &[Entity]) -> bool {
        self.blockers.get(&pos).is_some_and(|e| !except.contains(e))
    }

    pub fn blocker_set(&self, except: &[Entity]) -> BTreeSet<GridPos> {
        self.blockers
            .iter()
            .filter(|(_, e)| !except.contains(e))
            .map(|(p, _)| *p)
            .collect()
    }
}

/// Deterministic sorted list of living creatures within Chebyshev `radius` of `center`.
pub fn living_within_radius(world: &mut World, center: GridPos, radius: i32) -> Vec<(Entity, GridPos, u64)> {
    let mut hits: Vec<(Entity, GridPos, u64)> = {
        let mut q = world.query_filtered::<(Entity, &GridPos, &StableId), (With<crate::components::Health>, Without<Dead>)>();
        q.iter(world)
            .filter(|(_, pos, _)| pos.chebyshev(center) <= radius)
            .map(|(e, pos, sid)| (e, *pos, sid.0))
            .collect()
    };
    hits.sort_by_key(|(_, _, sid)| *sid);
    hits
}
