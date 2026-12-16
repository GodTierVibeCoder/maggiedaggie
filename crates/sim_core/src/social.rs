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
    world.insert_resource(Reputation::default());
    world.register_component_hooks::<StableId>().on_add(index_on_add).on_remove(index_on_remove);
}

/// Faction "face" / reputation held by the player's side (`-100..=100` per faction id).
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reputation(pub BTreeMap<String, i32>);

impl Reputation {
    pub fn get(&self, faction: &str) -> i32 {
        self.0.get(faction).copied().unwrap_or(0)
    }

    pub fn add(&mut self, faction: &str, delta: i32) {
        if faction.is_empty() || delta == 0 {
            return;
        }
        let next = (self.get(faction) + delta).clamp(-OPINION_LIMIT, OPINION_LIMIT);
        self.0.insert(faction.to_string(), next);
    }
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
    Partner,
    Spouse,
    Parent,
    Child,
    Sibling,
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
            Bond::Partner => "partner",
            Bond::Spouse => "spouse",
            Bond::Parent => "parent",
            Bond::Child => "child",
            Bond::Sibling => "sibling",
            Bond::Enemy => "enemy",
            Bond::Nemesis => "nemesis",
        }
    }

    /// The same bond seen from the other side.
    pub fn reciprocal(self) -> Bond {
        match self {
            Bond::Master => Bond::Disciple,
            Bond::Disciple => Bond::Master,
            Bond::Parent => Bond::Child,
            Bond::Child => Bond::Parent,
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

pub(crate) fn add_reputation(world: &mut World, faction: &str, delta: i32) {
    world.resource_mut::<Reputation>().add(faction, delta);
}

pub(crate) fn reputation_of(world: &World, faction: &str) -> i32 {
    world.resource::<Reputation>().get(faction)
}

/// Propagate assault or lethal feuds to anyone bonded with `victim` (family, sworn siblings,
/// master/disciple, friends), and tarnish the offender's standing with `victim`'s faction.
pub(crate) fn propagate_harm(world: &mut World, attacker: Entity, victim: Entity, fatal: bool) {
    let (Some(att_id), Some(vic_id)) = (
        world.get::<StableId>(attacker).copied(),
        world.get::<StableId>(victim).copied(),
    ) else {
        return;
    };
    let attacker_is_player = world.get::<DirectPlayerControl>(attacker).is_some();
    let victim_name = world.get::<crate::components::DisplayName>(victim).map_or_else(|| "someone".to_string(), |n| n.0.clone());
    let victim_faction = world.get::<crate::components::Faction>(victim).map(|f| f.0.clone()).unwrap_or_default();
    let victim_peaceful = world.get::<crate::components::NeutralAi>(victim).is_some()
        || world.get::<crate::components::Companion>(victim).is_some();
    let tick = world.resource::<GameTime>().ticks;

    note_names(world, &[attacker, victim]);
    if attacker_is_player && !victim_faction.is_empty() && (victim_peaceful || has_memory(world, victim)) {
        add_reputation(world, &victim_faction, if fatal { -40 } else { -15 });
    }

    // Collect every bonded observer who cares about `victim`.
    let observers: Vec<(StableId, Bond)> = {
        let graph = world.resource::<SocialGraph>();
        let mut out = Vec::new();
        for (&obs_id, targets) in &graph.relations {
            if obs_id == att_id.0 || obs_id == vic_id.0 {
                continue;
            }
            if let Some(rel) = targets.get(&vic_id.0)
                && let Some(bond) = rel.bonds.iter().copied().find(|b| !matches!(b, Bond::Enemy | Bond::Nemesis | Bond::Rival))
            {
                out.push((StableId(obs_id), bond));
            }
        }
        out
    };

    let reason = if fatal {
        format!("slew my {victim_name}")
    } else {
        format!("attacked my {victim_name}")
    };
    let weight = if fatal { -70 } else { -30 };
    let mut angered = Vec::new();
    {
        let mut graph = world.resource_mut::<SocialGraph>();
        for (obs_id, bond) in observers {
            let text = if fatal {
                format!("slew my {} {victim_name}", bond.label())
            } else {
                format!("harmed my {} {victim_name}", bond.label())
            };
            let _ = &reason;
            graph.remember(obs_id, att_id, Memory { tick, reason: text, opinion: weight, fades: !fatal });
            graph.break_bond(obs_id, att_id, Bond::Friend);
            graph.break_bond(obs_id, att_id, Bond::SwornSibling);
            graph.bond(obs_id, att_id, if fatal { Bond::Nemesis } else { Bond::Enemy });
            angered.push(obs_id);
        }
    }

    // Any live neutral relative/friend near the attacker immediately turns hostile on witness.
    let index_entities: Vec<Entity> = {
        let idx = world.resource::<StableIndex>();
        angered.into_iter().filter_map(|id| idx.get(id)).collect()
    };
    for obs in index_entities {
        if world.get::<crate::components::NeutralAi>(obs).is_some()
            && let (Some(op), Some(ap)) = (
                world.get::<crate::grid::GridPos>(obs),
                world.get::<crate::grid::GridPos>(attacker),
            )
            && op.chebyshev(*ap) <= 10
        {
            world.entity_mut(obs).remove::<crate::components::NeutralAi>().insert(crate::components::HostileAi);
        }
    }
}

/// Share strong opinions about `subject` between two peaceful villagers standing nearby (gossip).
pub(crate) fn gossip_between(world: &mut World, speaker: Entity, listener: Entity, subject: Entity) {
    let (Some(sp_id), Some(li_id), Some(sub_id)) = (
        world.get::<StableId>(speaker).copied(),
        world.get::<StableId>(listener).copied(),
        world.get::<StableId>(subject).copied(),
    ) else {
        return;
    };
    if sp_id == li_id || li_id == sub_id || sp_id == sub_id {
        return;
    }
    let tick = world.resource::<GameTime>().ticks;
    let fade = world.resource::<ContentRegistry>().rules.memory_fade_ticks;
    let sub_name = world
        .get::<crate::components::DisplayName>(subject)
        .map_or_else(|| "that cultivator".to_string(), |n| n.0.clone());
    let strongest = {
        let graph = world.resource::<SocialGraph>();
        let already = graph
            .get(li_id, sub_id)
            .is_some_and(|r| r.memories.iter().any(|m| m.reason.starts_with("heard tales of ")));
        if already {
            return;
        }
        graph
            .get(sp_id, sub_id)
            .and_then(|r| {
                r.memories
                    .iter()
                    .map(|m| m.weight(tick, fade))
                    .filter(|w| w.abs() >= 15)
                    .max_by_key(|w| w.abs())
            })
    };
    if let Some(w) = strongest {
        let share = (w / 2).clamp(-20, 20);
        if share != 0 {
            note_names(world, &[speaker, listener, subject]);
            world.resource_mut::<SocialGraph>().remember(
                li_id,
                sub_id,
                Memory { tick, reason: format!("heard tales of {sub_name}"), opinion: share, fades: true },
            );
        }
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

    pub fn reputation(&self) -> &Reputation {
        self.world().resource::<Reputation>()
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
