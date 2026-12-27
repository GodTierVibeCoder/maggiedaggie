//! Auto-explore and auto-collect (anti-grind).
//!
//! `Action::Explore` starts a session; on each of the player's turns the session either picks a
//! step (walk toward the nearest frontier or collectable item, or pick up an item underfoot) or
//! ends with a reason. Every branch either chooses an action or ends the session, so the turn
//! loop can never spin.

use crate::components::*;
use crate::content::{AutoCollectRules, ContentRegistry, ItemCategory};
use crate::cultivation::hostile_in_view;
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::items::{carried_weight, item_def};
use crate::systems::{CurrentActor, PlayerVision, push_log};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Exploration stops when HP falls below this percentage of max (default for `[rules]`).
pub const LOW_HP_PERCENT: i32 = 50;

/// Exploration stops after this many steps in a row that reveal nothing new.
const MAX_IDLE_STEPS: u32 = 200;

/// An active auto-explore session.
#[derive(Component, Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoExplore {
    /// Stairs already reported (new ones pause exploration).
    pub announced_stairs: BTreeSet<GridPos>,
    /// Stable ids of items not to path to or pick up again (too heavy, or already attempted).
    pub ignored: BTreeSet<u64>,
    /// Explored-cell count when the session last made headway.
    pub last_explored: usize,
    /// Consecutive steps that revealed nothing and picked nothing up.
    pub idle_steps: u32,
}

/// Does `item` pass the auto-collect rules?
pub fn passes_rules(world: &World, rules: &AutoCollectRules, item: Entity) -> bool {
    if crate::items::currency_kind_of(world, item).is_some() {
        return true;
    }
    if rules.always_collect_curios
        && world.get::<ItemInstance>(item).is_some_and(|i| i.curio.is_some())
    {
        return true;
    }
    let Some(def) = item_def(world, item) else { return false };
    if !rules.categories.contains(&def.category) {
        return false;
    }
    if def.weight > 0.0 && (def.value as f32 / def.weight) < rules.min_value_per_weight {
        return false;
    }
    let reg = world.resource::<ContentRegistry>();
    // Quality only matters for gear (things with damage, armor or durability).
    let is_gear = def.damage.is_some() || def.armor != 0 || def.durability.is_some();
    if is_gear && let Some(min) = rules.min_quality.as_ref().and_then(|q| reg.qualities.get(q)) {
        let quality = world.get::<ItemInstance>(item).and_then(|i| reg.qualities.get(&i.quality));
        if quality.is_some_and(|q| q.order < min.order) {
            return false;
        }
    }
    if def.category == ItemCategory::LiquidContainer && !rules.liquids.is_empty() {
        let holds_wanted = def.liquid.as_ref().is_some_and(|l| rules.liquids.contains(l));
        if !holds_wanted {
            return false;
        }
    }
    true
}

fn explored_stairs(world: &World) -> BTreeSet<GridPos> {
    let map = world.resource::<TileMap>();
    let explored = &world.resource::<PlayerVision>().explored;
    map.iter()
        .filter(|(p, t)| matches!(t, Tile::StairsDown | Tile::StairsUp) && explored.contains(*p))
        .map(|(p, _)| p)
        .collect()
}

fn hp_too_low(world: &World, actor: Entity) -> bool {
    let percent = world.resource::<ContentRegistry>().rules.explore_low_hp_percent;
    world.get::<Health>(actor).is_some_and(|h| h.current * 100 < h.max * percent)
}

fn is_player(world: &World, actor: Entity) -> bool {
    world.get::<DirectPlayerControl>(actor).is_some()
}

/// Start an exploration session (costs no time; the first step happens immediately).
pub fn resolve_explore_intent(world: &mut World) {
    let Some(actor) = world.resource::<CurrentActor>().0 else { return };
    if world.get::<Intent>(actor).and_then(|i| i.0) != Some(Action::Explore) {
        return;
    }
    if let Some(mut intent) = world.get_mut::<Intent>(actor) {
        intent.0 = None;
    }
    let player = is_player(world, actor);
    if let Some(enemy) = hostile_in_view(world, actor) {
        if player {
            push_log(world, format!("Not with the {enemy} in sight."));
        }
        return;
    }
    if hp_too_low(world, actor) {
        if player {
            push_log(world, "You are too badly hurt to explore. Rest first (m).");
        }
        return;
    }
    let announced_stairs = explored_stairs(world);
    let last_explored = world.resource::<PlayerVision>().explored.len();
    world.entity_mut(actor).insert(AutoExplore { announced_stairs, last_explored, ..Default::default() });
}

fn stop(world: &mut World, actor: Entity, reason: impl Into<String>) {
    world.entity_mut(actor).remove::<AutoExplore>();
    if is_player(world, actor) {
        push_log(world, reason);
    }
}

/// Choose this turn's exploration step for the current actor, or end the session.
pub fn decide_auto_explore(world: &mut World) {
    let Some(actor) = world.resource::<CurrentActor>().0 else { return };
    let Some(mut session) = world.get::<AutoExplore>(actor).cloned() else { return };
    if world.get::<Intent>(actor).is_some_and(|i| i.0.is_some()) {
        return;
    }
    if let Some(enemy) = hostile_in_view(world, actor) {
        return stop(world, actor, format!("You stop exploring: you spot the {enemy}."));
    }
    if hp_too_low(world, actor) {
        return stop(world, actor, "You stop exploring: you are badly hurt.");
    }
    let stairs_now = explored_stairs(world);
    if let Some(found) = stairs_now.difference(&session.announced_stairs).next().copied() {
        let what = if world.resource::<TileMap>().get(found) == Tile::StairsDown { "down" } else { "up" };
        if let Some(mut s) = world.get_mut::<AutoExplore>(actor) {
            s.announced_stairs = stairs_now;
        }
        return stop(world, actor, format!("You stop exploring: you found stairs leading {what}."));
    }

    // Give up if many steps in a row have revealed nothing (e.g. an unreachable item).
    let explored_now = world.resource::<PlayerVision>().explored.len();
    if explored_now > session.last_explored {
        session.last_explored = explored_now;
        session.idle_steps = 0;
    } else {
        session.idle_steps += 1;
        if session.idle_steps > MAX_IDLE_STEPS {
            return stop(world, actor, "You stop exploring: you are going in circles.");
        }
    }

    let Some(pos) = world.get::<GridPos>(actor).copied() else { return stop(world, actor, "You can't explore from here.") };
    let rules = world.resource::<AutoCollectRules>().clone();
    let capacity = world.get::<Inventory>(actor).map_or(0.0, |i| i.capacity);
    let load = carried_weight(world, actor);
    let explored = world.resource::<PlayerVision>().explored.clone();

    // Collectable items on explored ground, by cell. Items too heavy to carry are ignored.
    let mut too_heavy = Vec::new();
    let mut collectable: BTreeMap<GridPos, Vec<(u64, Entity)>> = BTreeMap::new();
    {
        let mut q = world.query::<(Entity, &GridPos, &StableId, &ItemKind)>();
        let candidates: Vec<(Entity, GridPos, u64)> = q.iter(world).map(|(e, p, id, _)| (e, *p, id.0)).collect();
        for (e, p, id) in candidates {
            if session.ignored.contains(&id) || !explored.contains(p) || !passes_rules(world, &rules, e) {
                continue;
            }
            let is_currency = crate::items::currency_kind_of(world, e).is_some() && world.get::<Wallet>(actor).is_some();
            let weight = if is_currency { 0.0 } else { item_def(world, e).map_or(0.0, |d| d.weight) };
            if !is_currency && load + weight > capacity {
                too_heavy.push(id);
                continue;
            }
            collectable.entry(p).or_default().push((id, e));
        }
    }
    for cell in collectable.values_mut() {
        cell.sort();
    }
    session.ignored.extend(too_heavy);

    // Pick up something underfoot first.
    if let Some(&(id, item)) = collectable.get(&pos).and_then(|v| v.first()) {
        session.ignored.insert(id); // never retry the same item, even if the pickup fails
        session.idle_steps = 0;
        world.entity_mut(actor).insert(session);
        world.get_mut::<Intent>(actor).expect("actors have intents").0 = Some(Action::PickUp(item));
        return;
    }

    // Breadth-first search to the nearest frontier or collectable item (zero TileMap/ContentRegistry clones).
    let (target, came_from, stairs_known) = {
        let map = world.resource::<TileMap>();
        let reg = world.resource::<ContentRegistry>();
        let occupied: BTreeSet<GridPos> = world
            .iter_entities()
            .filter(|er| {
                er.id() != actor
                    && er.get::<Dead>().is_none()
                    && er.get::<BlocksMovement>().is_some()
                    && !er
                        .get::<PlacedFurniture>()
                        .is_some_and(|f| crate::furniture::is_unlocked_closed_door(reg, f))
            })
            .filter_map(|er| er.get::<GridPos>().copied())
            .collect();
        let is_frontier = |p: GridPos| {
            Direction::ALL.iter().any(|d| {
                let n = p.step(*d);
                map.in_bounds(n) && !explored.contains(n)
            })
        };
        let mut came_from: BTreeMap<GridPos, GridPos> = BTreeMap::new();
        let mut seen = BTreeSet::from([pos]);
        let mut queue = VecDeque::from([pos]);
        let mut target = None;
        let avoid_water = !map.get(pos).is_water();
        while let Some(cur) = queue.pop_front() {
            if cur != pos && (collectable.contains_key(&cur) || is_frontier(cur)) {
                target = Some(cur);
                break;
            }
            for dir in Direction::ALL {
                let next = cur.step(dir);
                if !map.is_walkable(next)
                    || (avoid_water && map.get(next).is_water() && !is_frontier(next))
                    || !explored.contains(next)
                    || occupied.contains(&next)
                    || !seen.insert(next)
                {
                    continue;
                }
                came_from.insert(next, cur);
                queue.push_back(next);
            }
        }
        let stairs_known = map.find(Tile::StairsDown).is_some_and(|s| explored.contains(s));
        (target, came_from, stairs_known)
    };

    world.entity_mut(actor).insert(session);
    let Some(target) = target else {
        let stairs = if stairs_known { " The stairs down are known (>)." } else { "" };
        return stop(world, actor, format!("You have explored everything you can reach.{stairs}"));
    };
    let mut step = target;
    while let Some(prev) = came_from.get(&step) {
        if *prev == pos {
            break;
        }
        step = *prev;
    }
    match Direction::toward(pos, step) {
        Some(dir) => world.get_mut::<Intent>(actor).expect("actors have intents").0 = Some(Action::Move(dir)),
        None => stop(world, actor, "You stop exploring."),
    }
}

impl crate::sim::Simulation {
    pub fn auto_collect_rules(&self) -> &AutoCollectRules {
        self.world().resource::<AutoCollectRules>()
    }

    pub fn set_auto_collect_rules(&mut self, rules: AutoCollectRules) {
        if let Some(log) = self.replay.as_mut() {
            log.commands.push(crate::save::ReplayCommand::SetAutoCollect(rules.clone()));
        }
        self.world_mut().insert_resource(rules);
    }

    /// Whether the player is currently auto-exploring.
    pub fn is_exploring(&mut self) -> bool {
        self.player().is_some_and(|p| self.world().get::<AutoExplore>(p).is_some())
    }
}
