//! Meridians, the dantian, and external limbs modeled as uniform [`BodyPart`] entries.
//!
//! - Meridians & dantian (`internal = true`) govern max qi and technique flow.
//! - External limbs (`hand`, `arm`, `legs`, `feet`) govern equipping and suffer crippling
//!   (`Damaged`) or severing (`Severed`) from heavy hits, repairable by salves or prosthetics.

use crate::components::*;
use crate::content::{ContentRegistry, GameRules};
use crate::grid::GridPos;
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

/// Speed and accuracy deltas caused by damaged or severed external limbs.
pub fn limb_penalties(world: &World, e: Entity) -> (i32, i32) {
    let Some(body) = world.get::<Body>(e) else { return (0, 0) };
    let mut speed_delta = 0;
    let mut acc_delta = 0;
    for part in body.parts.iter().filter(|p| !p.internal) {
        match (part.kind.as_str(), part.condition) {
            ("legs" | "feet", PartCondition::Damaged) => speed_delta -= 15,
            ("legs" | "feet", PartCondition::Severed) => speed_delta -= 35,
            ("arm" | "hand", PartCondition::Damaged) => acc_delta -= 6,
            ("arm" | "hand", PartCondition::Severed) => acc_delta -= 12,
            ("head" | "body", PartCondition::Damaged) => {
                acc_delta -= 4;
                speed_delta -= 5;
            }
            _ => {}
        }
    }
    (speed_delta, acc_delta)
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

fn drop_equipped_from_part(world: &mut World, owner: Entity, part_idx: usize) {
    let item = world
        .get_mut::<Body>(owner)
        .and_then(|mut b| b.parts.get_mut(part_idx).and_then(|p| p.equipped.take()));
    let Some(item) = item else { return };
    let owner_id = world.get::<StableId>(owner).map(|s| s.0);
    let is_bound = world.get::<ItemInstance>(item).is_some_and(|i| i.bound_to == owner_id && owner_id.is_some());
    if is_bound && let Some(mut inv) = world.get_mut::<Inventory>(owner) {
        inv.items.push(item);
        return;
    }
    if let Some(pos) = world.get::<GridPos>(owner).copied()
        && let Ok(mut e) = world.get_entity_mut(item)
    {
        e.insert(pos);
    }
}

/// Heavy combat trauma: 70% cripples/severs an external part (never severing `head`/`body`),
/// 30% tears an internal meridian. Drops gear held by severed limbs.
/// Returns `(part_name, new_condition, is_external)`.
pub fn injure_limb_or_meridian(world: &mut World, e: Entity) -> Option<(String, PartCondition, bool)> {
    let roll_external = world.resource_mut::<SimRng>().chance(70);
    if roll_external {
        let candidates: Vec<usize> = {
            let body = world.get::<Body>(e)?;
            body.parts
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    !p.internal
                        && !matches!(p.kind.as_str(), "waist" | "ring")
                        && match p.kind.as_str() {
                            "head" | "body" => p.condition != PartCondition::Damaged && p.condition != PartCondition::Severed,
                            _ => p.condition != PartCondition::Severed,
                        }
                })
                .map(|(i, _)| i)
                .collect()
        };
        if !candidates.is_empty() {
            let pick = *world.resource_mut::<SimRng>().pick_weighted(&candidates, |_| 1)?;
            let (kind, id, next_cond) = {
                let p = &world.get::<Body>(e)?.parts[pick];
                // External parts go straight from Healthy -> Damaged -> Severed (skipping Blocked).
                let next = match p.condition {
                    PartCondition::Healthy | PartCondition::Blocked => PartCondition::Damaged,
                    PartCondition::Damaged | PartCondition::Severed => {
                        if matches!(p.kind.as_str(), "head" | "body") {
                            PartCondition::Damaged
                        } else {
                            PartCondition::Severed
                        }
                    }
                };
                (p.kind.clone(), p.id.clone(), next)
            };
            let name = set_condition(world, e, pick, next_cond)?;
            if next_cond == PartCondition::Severed {
                drop_equipped_from_part(world, e, pick);
                // Severing left_arm / right_arm also disconnects its corresponding hand.
                if kind == "arm" {
                    let paired_hand = id.replace("_arm", "_hand");
                    let hand_idx = world.get::<Body>(e).and_then(|b| b.parts.iter().position(|p| p.id == paired_hand));
                    if let Some(hi) = hand_idx {
                        drop_equipped_from_part(world, e, hi);
                        set_condition(world, e, hi, PartCondition::Severed);
                    }
                }
                drop_unusable_two_handers(world, e);
            }
            return Some((name, next_cond, true));
        }
    }
    injure_random_meridian(world, e).map(|(n, c)| (n, c, false))
}

/// External limb or meridian injury helpers for aimed combat strikes & high-realm regrowth.
fn drop_unusable_two_handers(world: &mut World, e: Entity) {
    let usable = world.get::<Body>(e).map_or(0, |b| b.usable_hand_count());
    let to_drop: Vec<usize> = {
        let Some(body) = world.get::<Body>(e) else { return };
        body.parts
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let item = p.equipped?;
                let req = crate::items::item_def(world, item).map_or(1, |d| d.hands_required as usize);
                (req >= 2 && usable < req).then_some(i)
            })
            .collect()
    };
    for idx in to_drop {
        drop_equipped_from_part(world, e, idx);
    }
}

/// Aimed strike trauma against an external limb matching `kinds` (`arm`/`hand`, `legs`/`feet`, or `head`).
pub fn injure_specific_part_kind(world: &mut World, e: Entity, kinds: &[&str]) -> Option<(String, PartCondition)> {
    let candidates: Vec<usize> = {
        let body = world.get::<Body>(e)?;
        body.parts
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                !p.internal
                    && kinds.contains(&p.kind.as_str())
                    && match p.kind.as_str() {
                        "head" | "body" => p.condition != PartCondition::Damaged && p.condition != PartCondition::Severed,
                        _ => p.condition != PartCondition::Severed,
                    }
            })
            .map(|(i, _)| i)
            .collect()
    };
    if candidates.is_empty() {
        return None;
    }
    let pick = *world.resource_mut::<SimRng>().pick_weighted(&candidates, |_| 1)?;
    let (kind, id, next_cond) = {
        let p = &world.get::<Body>(e)?.parts[pick];
        let next = match p.condition {
            PartCondition::Healthy | PartCondition::Blocked => PartCondition::Damaged,
            PartCondition::Damaged | PartCondition::Severed => {
                if matches!(p.kind.as_str(), "head" | "body") {
                    PartCondition::Damaged
                } else {
                    PartCondition::Severed
                }
            }
        };
        (p.kind.clone(), p.id.clone(), next)
    };
    let name = set_condition(world, e, pick, next_cond)?;
    if next_cond == PartCondition::Severed {
        drop_equipped_from_part(world, e, pick);
        if kind == "arm" {
            let paired_hand = id.replace("_arm", "_hand");
            let hand_idx = world.get::<Body>(e).and_then(|b| b.parts.iter().position(|p| p.id == paired_hand));
            if let Some(hi) = hand_idx {
                drop_equipped_from_part(world, e, hi);
                set_condition(world, e, hi, PartCondition::Severed);
            }
        }
        drop_unusable_two_handers(world, e);
    }
    Some((name, next_cond))
}

/// Aimed strike trauma against the lower dantian (`Healthy -> Blocked -> Damaged -> Severed`).
pub fn injure_dantian(world: &mut World, e: Entity) -> Option<PartCondition> {
    let idx = {
        let dantian_kind = &world.resource::<ContentRegistry>().rules.dantian_kind;
        let body = world.get::<Body>(e)?;
        body.parts.iter().position(|p| &p.kind == dantian_kind && p.condition != PartCondition::Severed)?
    };
    let next = world.get::<Body>(e)?.parts[idx].condition.worse();
    set_condition(world, e, idx, next)?;
    if next == PartCondition::Severed && let Some(mut qi) = world.get_mut::<Qi>(e) {
        qi.current = 0;
    }
    Some(next)
}

/// Regrow 1 severed external limb, prosthetic replacement, or severed internal meridian/dantian (Core Formation+ only).
pub fn regrow_severed_limb(world: &mut World, e: Entity) -> Result<String, String> {
    let order = {
        let reg = world.resource::<ContentRegistry>();
        world
            .get::<Cultivation>(e)
            .and_then(|c| reg.realms.get(&c.realm))
            .map_or(0, |r| r.order)
    };
    if order < 3 {
        return Err("Regrowing severed flesh requires Core Formation or higher cultivation.".to_string());
    }
    let orig_names: std::collections::BTreeMap<String, String> = {
        let reg = world.resource::<ContentRegistry>();
        world
            .get::<CreatureKind>(e)
            .and_then(|k| reg.creatures.get(&k.0))
            .and_then(|c| c.body.as_ref())
            .and_then(|bp| reg.body_plans.get(bp))
            .map(|plan| plan.parts.iter().map(|p| (p.id.clone(), p.name.clone())).collect())
            .unwrap_or_default()
    };

    let target_idx = {
        let body = world.get::<Body>(e).ok_or("You have no body to regenerate.")?;
        body.parts
            .iter()
            .position(|p| !p.internal && p.kind != "hand" && (p.condition == PartCondition::Severed || p.name.starts_with("prosthetic ")))
            .or_else(|| body.parts.iter().position(|p| !p.internal && (p.condition == PartCondition::Severed || p.name.starts_with("prosthetic "))))
            .or_else(|| body.parts.iter().position(|p| p.condition == PartCondition::Severed))
            .ok_or("You have no severed limbs or ruined meridians in need of rebirth.")?
    };

    let restored_label = {
        let mut body = world.get_mut::<Body>(e).expect("checked");
        let (part_id, kind, orig_name) = {
            let p = &body.parts[target_idx];
            (p.id.clone(), p.kind.clone(), orig_names.get(&p.id).cloned().unwrap_or_else(|| p.name.clone()))
        };
        let mut primary = orig_name;
        let part = &mut body.parts[target_idx];
        part.condition = PartCondition::Healthy;
        if part.name.starts_with("prosthetic ") {
            part.name = primary.clone();
        } else {
            primary = part.name.clone();
        }
        if kind == "arm" {
            let paired_hand = part_id.replace("_arm", "_hand");
            if let Some(h) = body.parts.iter_mut().find(|p| p.id == paired_hand) {
                h.condition = PartCondition::Healthy;
                if let Some(orig_h) = orig_names.get(&paired_hand) {
                    h.name = orig_h.clone();
                }
            }
        }
        primary
    };
    crate::cultivation::recompute_stats(world, e);
    Ok(restored_label)
}

/// Heal damaged external limbs (`Damaged` -> `Healthy`), worst first.
pub fn mend_limbs(world: &mut World, e: Entity, steps: u32) -> Vec<(String, PartCondition)> {
    let mut healed = Vec::new();
    for _ in 0..steps {
        let idx = world
            .get::<Body>(e)
            .and_then(|b| b.parts.iter().position(|p| !p.internal && p.condition == PartCondition::Damaged));
        let Some(i) = idx else { break };
        if let Some(name) = set_condition(world, e, i, PartCondition::Healthy) {
            healed.push((name, PartCondition::Healthy));
        }
    }
    healed
}

/// Graft a prosthetic onto a severed external limb of `kind` (`"arm"` or `"legs"`).
pub fn fit_prosthetic(world: &mut World, e: Entity, kind: &str) -> Result<String, String> {
    let match_kind = |p_kind: &str| p_kind == kind || (kind == "leg" && p_kind == "legs");
    let (arm_idx, paired_hand_id) = {
        let Some(body) = world.get::<Body>(e) else {
            return Err("You have no body to attach a prosthetic to.".to_string());
        };
        let Some((idx, part)) = body
            .parts
            .iter()
            .enumerate()
            .find(|(_, p)| !p.internal && p.condition == PartCondition::Severed && match_kind(&p.kind))
        else {
            return Err(format!("You do not have a severed {kind} in need of a prosthetic."));
        };
        let paired = if part.kind == "arm" { Some(part.id.replace("_arm", "_hand")) } else { None };
        (idx, paired)
    };
    let part_label = {
        let mut body = world.get_mut::<Body>(e).expect("checked");
        let p = &mut body.parts[arm_idx];
        p.condition = PartCondition::Healthy;
        if !p.name.starts_with("prosthetic ") {
            p.name = format!("prosthetic {}", p.kind);
        }
        let name = p.name.clone();
        if let Some(hand_id) = paired_hand_id
            && let Some(h) = body.parts.iter_mut().find(|p| p.id == hand_id && p.condition == PartCondition::Severed)
        {
            h.condition = PartCondition::Healthy;
            if !h.name.starts_with("prosthetic ") {
                h.name = "prosthetic hand".to_string();
            }
        }
        name
    };
    crate::cultivation::recompute_stats(world, e);
    Ok(part_label)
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

/// True when the actor's lower dantian is completely shattered (`PartCondition::Severed`).
pub fn is_dantian_shattered(world: &World, e: Entity) -> bool {
    let Some(body) = world.get::<Body>(e) else { return false };
    let dantian_kind = &world.resource::<ContentRegistry>().rules.dantian_kind;
    body.parts.iter().any(|p| {
        (&p.kind == dantian_kind || p.id.contains("dantian")) && p.condition == PartCondition::Severed
    })
}

/// Restore any shattered or damaged lower dantian back to `Healthy`, mend up to 2 damaged meridians,
/// clear the shattered-dantian *Ti Xiu* vow on the player, recompute stats, and refill partial Qi.
pub fn restore_shattered_dantian(world: &mut World, e: Entity) -> bool {
    let dantian_kind = world.resource::<ContentRegistry>().rules.dantian_kind.clone();
    let mut restored = false;
    if let Some(mut body) = world.get_mut::<Body>(e) {
        for p in &mut body.parts {
            if (p.kind == dantian_kind || p.id.contains("dantian"))
                && p.condition != PartCondition::Healthy
            {
                p.condition = PartCondition::Healthy;
                restored = true;
            }
        }
    }
    if restored {
        let _ = mend(world, e, 2);
        if world.get::<DirectPlayerControl>(e).is_some()
            && let Some(mut ap) = world.get_resource_mut::<crate::ascension_paths::AscensionPathsState>()
        {
            ap.tixiu.shattered_dantian_vow = false;
        }
        crate::cultivation::recompute_stats(world, e);
        if let Some(mut q) = world.get_mut::<Qi>(e) {
            q.current = (q.max / 2).max(q.current).min(q.max);
        }
    }
    restored
}

/// Injured or severed external limbs, for HUD/Profile badge fallbacks.
pub fn external_wounds(world: &World, e: Entity) -> Vec<(String, PartCondition)> {
    world
        .get::<Body>(e)
        .map(|b| {
            b.parts
                .iter()
                .filter(|p| !p.internal && matches!(p.condition, PartCondition::Damaged | PartCondition::Severed))
                .map(|p| (p.name.clone(), p.condition))
                .collect()
        })
        .unwrap_or_default()
}
