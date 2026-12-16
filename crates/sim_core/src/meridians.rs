//! Meridians and the dantian, modelled as internal body parts.
//!
//! Qi is stored in the dantian and flows through the meridians. Each is a [`BodyPart`] with a
//! [`PartCondition`], so qi deviations, wounds and medicine all act on the same anatomy:
//! - max qi scales with how many meridians are open (blocked and damaged ones carry less),
//!   multiplied by the dantian's own condition;
//! - a technique can name the meridian it flows through: blocked makes it costlier, damaged or
//!   severed makes it unusable;
//! - meditation can force open blocked meridians; damaged ones need medicine first.

use crate::components::*;
use crate::content::{ContentRegistry, GameRules};
use crate::rng::SimRng;
use bevy_ecs::prelude::*;

fn capacity(rules: &GameRules, condition: PartCondition) -> u32 {
    match condition {
        PartCondition::Healthy => 100,
        PartCondition::Blocked => rules.blocked_qi_percent,
        PartCondition::Damaged => rules.damaged_qi_percent,
        PartCondition::Severed => 0,
    }
}

/// Percent of the realm's max qi this body can hold (100 with no meridians modelled).
pub fn qi_capacity_percent(world: &World, e: Entity) -> u32 {
    let Some(body) = world.get::<Body>(e) else { return 100 };
    let rules = &world.resource::<ContentRegistry>().rules;
    let meridians: Vec<u32> =
        body.parts.iter().filter(|p| p.kind == rules.meridian_kind).map(|p| capacity(rules, p.condition)).collect();
    let flow = if meridians.is_empty() { 100 } else { meridians.iter().sum::<u32>() / meridians.len() as u32 };
    let dantian = body.parts.iter().find(|p| p.kind == rules.dantian_kind).map_or(100, |p| capacity(rules, p.condition));
    flow * dantian / 100
}

fn meridian_indices(world: &World, e: Entity, filter: impl Fn(PartCondition) -> bool) -> Vec<usize> {
    let Some(body) = world.get::<Body>(e) else { return Vec::new() };
    let kind = &world.resource::<ContentRegistry>().rules.meridian_kind;
    body.parts.iter().enumerate().filter(|(_, p)| &p.kind == kind && filter(p.condition)).map(|(i, _)| i).collect()
}

fn set_condition(world: &mut World, e: Entity, index: usize, condition: PartCondition) -> Option<String> {
    let name = {
        let mut body = world.get_mut::<Body>(e)?;
        let part = body.parts.get_mut(index)?;
        part.condition = condition;
        part.name.clone()
    };
    crate::cultivation::recompute_stats(world, e);
    Some(name)
}

/// A qi deviation tears through a random meridian (one step worse). Returns its name and new state.
pub fn injure_random_meridian(world: &mut World, e: Entity) -> Option<(String, PartCondition)> {
    let candidates = meridian_indices(world, e, |c| c != PartCondition::Severed);
    let pick = *world.resource_mut::<SimRng>().pick_weighted(&candidates, |_| 1)?;
    let worse = world.get::<Body>(e)?.parts[pick].condition.worse();
    set_condition(world, e, pick, worse).map(|name| (name, worse))
}

/// Meditation: maybe force open one blocked meridian. Returns its name if one cleared.
pub fn try_clear_blocked(world: &mut World, e: Entity) -> Option<String> {
    let blocked = meridian_indices(world, e, |c| c == PartCondition::Blocked);
    if blocked.is_empty() {
        return None;
    }
    let chance = world.resource::<ContentRegistry>().rules.meridian_clear_chance;
    let mut rng = world.resource_mut::<SimRng>();
    if !rng.chance(chance) {
        return None;
    }
    let pick = *rng.pick_weighted(&blocked, |_| 1)?;
    set_condition(world, e, pick, PartCondition::Healthy)
}

/// Medicine: heal the worst mendable meridian by `steps`, finishing one before starting the
/// next. Returns (name, new state) per step.
pub fn mend(world: &mut World, e: Entity, steps: u32) -> Vec<(String, PartCondition)> {
    let mut healed = Vec::new();
    let mut focus: Option<usize> = None;
    for _ in 0..steps {
        let target = {
            let Some(body) = world.get::<Body>(e) else { break };
            let kind = &world.resource::<ContentRegistry>().rules.meridian_kind;
            let mendable = |p: &BodyPart| &p.kind == kind && matches!(p.condition, PartCondition::Blocked | PartCondition::Damaged);
            focus.filter(|i| body.parts.get(*i).is_some_and(mendable)).or_else(|| {
                body.parts
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| mendable(p))
                    .max_by_key(|(i, p)| (p.condition, std::cmp::Reverse(*i)))
                    .map(|(i, _)| i)
            })
        };
        let Some(index) = target else { break };
        focus = Some(index);
        let better = world.get::<Body>(e).map(|b| b.parts[index].condition.better()).unwrap_or_default();
        if let Some(name) = set_condition(world, e, index, better) {
            healed.push((name, better));
        }
    }
    healed
}

/// Condition of the part with this id (e.g. a technique's meridian), if the body has it.
pub fn part_condition(world: &World, e: Entity, part_id: &str) -> Option<(String, PartCondition)> {
    world.get::<Body>(e)?.parts.iter().find(|p| p.id == part_id).map(|p| (p.name.clone(), p.condition))
}

/// Internal parts (meridians, dantian) and their condition, for UIs.
pub fn internal_parts(world: &World, e: Entity) -> Vec<(String, PartCondition)> {
    world
        .get::<Body>(e)
        .map(|b| b.parts.iter().filter(|p| p.internal).map(|p| (p.name.clone(), p.condition)).collect())
        .unwrap_or_default()
}
