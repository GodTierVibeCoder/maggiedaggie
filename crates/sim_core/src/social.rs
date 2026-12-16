//! People & relationships foundation (M2): a [`StableId`] → `Entity` index and the
//! [`SocialGraph`] of who thinks what of whom, and why.
//!
//! Relationships are keyed by stable ids (never `Entity`), so they survive saves, floor
//! changes and even the death of either side: a grudge against a dead man is still a grudge.
//! Opinion is never stored directly; it is the sum of remembered reasons, each of which can
//! fade over time, so every number the player sees can be explained.

use crate::components::{DirectPlayerControl, ProperName, StableId};
use crate::content::ContentRegistry;
use crate::sim::Simulation;
use crate::systems::GameTime;
use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Opinion is clamped to this range.
pub const OPINION_LIMIT: i32 = 100;
/// Memories kept per relationship; the faintest are forgotten first.
const MAX_MEMORIES: usize = 32;

/// Every live entity with a [`StableId`], kept up to date by component hooks.
#[derive(Resource, Debug, Clone, Default)]
pub struct StableIndex(BTreeMap<StableId, Entity>);

impl StableIndex {
    pub fn get(&self, id: StableId) -> Option<Entity> {
        self.0.get(&id).copied()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

fn index_on_add(mut world: DeferredWorld, ctx: HookContext) {
    if let Some(id) = world.get::<StableId>(ctx.entity).copied() {
        world.resource_mut::<StableIndex>().0.insert(id, ctx.entity);
    }
}

fn index_on_remove(mut world: DeferredWorld, ctx: HookContext) {
    if let Some(id) = world.get::<StableId>(ctx.entity).copied() {
        let mut index = world.resource_mut::<StableIndex>();
        if index.0.get(&id) == Some(&ctx.entity) {
            index.0.remove(&id);
        }
    }
}

/// Install the index resource and its hooks. Must run before any `StableId` is spawned.
pub(crate) fn install(world: &mut World) {
    world.insert_resource(StableIndex::default());
    world.insert_resource(SocialGraph::default());
    world.register_component_hooks::<StableId>().on_add(index_on_add).on_remove(index_on_remove);
}

/// A lasting kind of relationship, from the holder's point of view
/// (`Master` means "they are my master").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bond {
    Friend,
    Rival,
    SwornSibling,
    Master,
    Disciple,
    Enemy,
    Nemesis,
}

impl Bond {
    pub fn label(self) -> &'static str {
        match self {
            Bond::Friend => "friend",
            Bond::Rival => "rival",
            Bond::SwornSibling => "sworn sibling",
            Bond::Master => "master",
            Bond::Disciple => "disciple",
            Bond::Enemy => "enemy",
            Bond::Nemesis => "nemesis",
        }
    }

    /// The same bond seen from the other side.
    pub fn reciprocal(self) -> Bond {
        match self {
            Bond::Master => Bond::Disciple,
            Bond::Disciple => Bond::Master,
            other => other,
        }
    }
}

/// One remembered reason for an opinion ("saved my life", "insulted my master").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    pub tick: u64,
    pub reason: String,
    /// Opinion change when fresh.
    pub opinion: i32,
    /// Fades to nothing over `rules.memory_fade_ticks`; permanent otherwise.
    pub fades: bool,
}

impl Memory {
    /// Current weight of the memory at `now`.
    pub fn weight(&self, now: u64, fade_ticks: u64) -> i32 {
        if !self.fades || fade_ticks == 0 {
            return self.opinion;
        }
        let age = now.saturating_sub(self.tick);
        if age >= fade_ticks {
            return 0;
        }
        let remaining = (fade_ticks - age) as i64;
        (self.opinion as i64 * remaining / fade_ticks as i64) as i32
    }
}

/// What one person holds toward another.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Relation {
    pub bonds: BTreeSet<Bond>,
    pub memories: Vec<Memory>,
}

impl Relation {
    pub fn opinion(&self, now: u64, fade_ticks: u64) -> i32 {
        let sum: i64 = self.memories.iter().map(|m| m.weight(now, fade_ticks) as i64).sum();
        sum.clamp(-(OPINION_LIMIT as i64), OPINION_LIMIT as i64) as i32
    }
}

/// Directed relationships: `relations[from][to]`. Keys are stable ids.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SocialGraph {
    pub relations: BTreeMap<u64, BTreeMap<u64, Relation>>,
    /// Last known name of everyone in the graph (they may be on another floor, or dead).
    pub names: BTreeMap<u64, String>,
}

impl SocialGraph {
    pub fn get(&self, from: StableId, to: StableId) -> Option<&Relation> {
        self.relations.get(&from.0)?.get(&to.0)
    }

    fn entry(&mut self, from: StableId, to: StableId) -> &mut Relation {
        self.relations.entry(from.0).or_default().entry(to.0).or_default()
    }

    /// Remember a reason for `from`'s opinion of `to`. Repeating the same reason refreshes it
    /// (and keeps the stronger feeling) instead of stacking forever.
    pub fn remember(&mut self, from: StableId, to: StableId, memory: Memory) {
        if from == to {
            return;
        }
        let relation = self.entry(from, to);
        if let Some(old) = relation.memories.iter_mut().find(|m| m.reason == memory.reason) {
            old.tick = memory.tick;
            if memory.opinion.abs() > old.opinion.abs() {
                old.opinion = memory.opinion;
            }
            old.fades = old.fades && memory.fades;
            return;
        }
        relation.memories.push(memory);
        if relation.memories.len() > MAX_MEMORIES {
            // Forget the faintest (oldest first among equals).
            let (i, _) = relation
                .memories
                .iter()
                .enumerate()
                .min_by_key(|(_, m)| (m.opinion.abs(), m.tick))
                .expect("non-empty");
            relation.memories.remove(i);
        }
    }

    /// Add a bond on both sides (each side gets the reciprocal view).
    pub fn bond(&mut self, a: StableId, b: StableId, bond: Bond) {
        if a == b {
            return;
        }
        self.entry(a, b).bonds.insert(bond);
        self.entry(b, a).bonds.insert(bond.reciprocal());
    }

    /// Remove a bond from both sides.
    pub fn break_bond(&mut self, a: StableId, b: StableId, bond: Bond) {
        self.entry(a, b).bonds.remove(&bond);
        self.entry(b, a).bonds.remove(&bond.reciprocal());
    }

    /// Drop memories that have completely faded.
    pub fn forget_faded(&mut self, now: u64, fade_ticks: u64) {
        for targets in self.relations.values_mut() {
            for relation in targets.values_mut() {
                relation.memories.retain(|m| m.weight(now, fade_ticks) != 0 || !m.fades);
            }
            targets.retain(|_, r| !r.bonds.is_empty() || !r.memories.is_empty());
        }
        self.relations.retain(|_, t| !t.is_empty());
    }
}

/// Does this entity form memories? People (named) and anyone player-controlled.
pub(crate) fn has_memory(world: &World, e: Entity) -> bool {
    world.get::<ProperName>(e).is_some() || world.get::<DirectPlayerControl>(e).is_some()
}

/// Record a memory held by entity `from` about entity `to` (both must have stable ids).
pub(crate) fn remember(world: &mut World, from: Entity, to: Entity, reason: &str, opinion: i32, fades: bool) {
    let (Some(a), Some(b)) = (world.get::<StableId>(from).copied(), world.get::<StableId>(to).copied()) else { return };
    let tick = world.resource::<GameTime>().ticks;
    note_names(world, &[from, to]);
    world.resource_mut::<SocialGraph>().remember(a, b, Memory { tick, reason: reason.to_string(), opinion, fades });
}

/// Remember the current names of these entities in the graph.
pub(crate) fn note_names(world: &mut World, who: &[Entity]) {
    let named: Vec<(u64, String)> = who
        .iter()
        .filter_map(|e| Some((world.get::<StableId>(*e)?.0, world.get::<crate::components::DisplayName>(*e)?.0.clone())))
        .collect();
    let mut graph = world.resource_mut::<SocialGraph>();
    for (id, name) in named {
        graph.names.insert(id, name);
    }
}

/// Inspectable summary of one relationship, for UIs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelationView {
    pub opinion: i32,
    pub bonds: Vec<Bond>,
    /// Each remembered reason with its current weight, strongest first.
    pub reasons: Vec<(String, i32)>,
}

impl Simulation {
    /// The live entity with this stable id.
    pub fn entity_by_id(&self, id: StableId) -> Option<Entity> {
        self.world().resource::<StableIndex>().get(id)
    }

    pub fn social(&self) -> &SocialGraph {
        self.world().resource::<SocialGraph>()
    }

    fn fade_ticks(&self) -> u64 {
        self.world().resource::<ContentRegistry>().rules.memory_fade_ticks
    }

    /// What `from` thinks of `to`, and why. `None` if they have no history.
    pub fn relation(&self, from: StableId, to: StableId) -> Option<RelationView> {
        let now = self.time().ticks;
        let fade = self.fade_ticks();
        let relation = self.social().get(from, to)?;
        let mut reasons: Vec<(String, i32)> =
            relation.memories.iter().map(|m| (m.reason.clone(), m.weight(now, fade))).filter(|(_, w)| *w != 0).collect();
        reasons.sort_by_key(|(reason, w)| (-w.abs(), reason.clone()));
        Some(RelationView { opinion: relation.opinion(now, fade), bonds: relation.bonds.iter().copied().collect(), reasons })
    }

    /// `from`'s opinion of `to` (0 with no history).
    pub fn opinion_of(&self, from: StableId, to: StableId) -> i32 {
        self.relation(from, to).map_or(0, |r| r.opinion)
    }

    /// Record a memory (scenario setup, events, future dialogue).
    pub fn remember(&mut self, from: StableId, to: StableId, reason: &str, opinion: i32, fades: bool) {
        let tick = self.time().ticks;
        self.note_ids(&[from, to]);
        self.world_mut()
            .resource_mut::<SocialGraph>()
            .remember(from, to, Memory { tick, reason: reason.to_string(), opinion, fades });
    }

    fn note_ids(&mut self, ids: &[StableId]) {
        let entities: Vec<Entity> = ids.iter().filter_map(|id| self.entity_by_id(*id)).collect();
        note_names(self.world_mut(), &entities);
    }

    /// Form a bond between two people (both sides).
    pub fn bond(&mut self, a: StableId, b: StableId, bond: Bond) {
        self.note_ids(&[a, b]);
        self.world_mut().resource_mut::<SocialGraph>().bond(a, b, bond);
    }

    /// Best known name for a stable id (live entity first, then the graph's memory).
    pub fn known_name(&self, id: StableId) -> Option<String> {
        self.entity_by_id(id)
            .and_then(|e| self.world().get::<crate::components::DisplayName>(e).map(|n| n.0.clone()))
            .or_else(|| self.social().names.get(&id.0).cloned())
    }

    /// Everyone `who` has history with, strongest feelings first.
    pub fn relations_of(&self, who: StableId) -> Vec<(StableId, RelationView)> {
        let targets: Vec<u64> = self.social().relations.get(&who.0).map(|t| t.keys().copied().collect()).unwrap_or_default();
        let mut out: Vec<(StableId, RelationView)> =
            targets.into_iter().filter_map(|t| Some((StableId(t), self.relation(who, StableId(t))?))).collect();
        out.retain(|(_, v)| v.opinion != 0 || !v.bonds.is_empty());
        out.sort_by_key(|(id, v)| (std::cmp::Reverse(v.bonds.len()), -v.opinion.abs(), *id));
        out
    }
}
