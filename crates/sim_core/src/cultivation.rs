//! Cultivation: qi, meditation, realm breakthroughs (and qi deviations), techniques.
//!
//! Derived stats (max HP, speed, accuracy, sight, max qi) are always recomputed from the
//! creature definition + current realm bonuses + mutation modifiers, so breakthroughs and
//! deviations can never drift out of sync.

use crate::components::*;
use crate::content::{ContentRegistry, IntRange, StatModifiers, TechniqueEffect};
use crate::events::{EventQueue, SimEvent};
use crate::grid::{GridPos, TileMap};
use crate::items::total_armor;
use crate::rng::SimRng;
use crate::systems::{CurrentActor, TurnOutcome, capitalize, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;

fn add_mods(a: StatModifiers, b: StatModifiers) -> StatModifiers {
    StatModifiers {
        max_hp: a.max_hp + b.max_hp,
        speed: a.speed + b.speed,
        accuracy: a.accuracy + b.accuracy,
        sight_radius: a.sight_radius + b.sight_radius,
    }
}

/// Recompute derived stats from definition, realm and mutations.
/// Gains in max HP / qi are added to the current values; losses clamp them.
pub fn recompute_stats(world: &mut World, e: Entity) {
    let (max_hp, speed, accuracy, sight, max_qi) = {
        let Some(kind) = world.get::<CreatureKind>(e) else { return };
        let reg = world.resource::<ContentRegistry>();
        let Some(def) = reg.creatures.get(&kind.0) else { return };
        let realm = world.get::<Cultivation>(e).and_then(|c| reg.realms.get(&c.realm));
        let mut mods = realm.map(|r| r.bonuses).unwrap_or_default();
        if let Some(realm) = realm {
            let stage = world.get::<Cultivation>(e).map_or(0, |c| c.stage as i32);
            let b = realm.stage_bonus;
            mods = add_mods(
                mods,
                StatModifiers {
                    max_hp: b.max_hp * stage,
                    speed: b.speed * stage,
                    accuracy: b.accuracy * stage,
                    sight_radius: b.sight_radius * stage,
                },
            );
        }
        if let Some(muts) = world.get::<Mutations>(e) {
            for m in muts.0.iter().filter_map(|id| reg.mutations.get(id)) {
                mods = add_mods(mods, m.modifiers);
            }
        }
        (
            (def.max_hp + mods.max_hp).max(1),
            (def.speed + mods.speed).max(10),
            (def.accuracy as i32 + mods.accuracy).clamp(0, 100) as u32,
            (def.sight_radius + mods.sight_radius).max(0),
            realm.map(|r| (r.max_qi as i64 * crate::meridians::qi_capacity_percent(world, e) as i64 / 100) as i32),
        )
    };
    if let Some(mut h) = world.get_mut::<Health>(e) {
        let gained = (max_hp - h.max).max(0);
        h.max = max_hp;
        h.current = (h.current + gained).min(max_hp);
    }
    if let Some(mut energy) = world.get_mut::<Energy>(e) {
        energy.speed = speed;
    }
    if let Some(mut combat) = world.get_mut::<Combat>(e) {
        combat.accuracy = accuracy;
    }
    if let Some(mut vision) = world.get_mut::<Vision>(e) {
        vision.radius = sight;
    }
    if let (Some(max_qi), Some(mut qi)) = (max_qi, world.get_mut::<Qi>(e)) {
        let gained = (max_qi - qi.max).max(0);
        qi.max = max_qi;
        qi.current = (qi.current + gained).clamp(0, max_qi);
    }
}

/// Percent of normal cultivation speed from the spirit root (100 without one).
pub fn root_percent(world: &World, e: Entity) -> u32 {
    world
        .get::<SpiritRoot>(e)
        .and_then(|r| world.resource::<ContentRegistry>().spirit_roots.get(&r.0))
        .map_or(100, |r| r.progress_percent)
}

/// Name of the nearest visible hostile creature of another faction, if any.
pub fn hostile_in_view(world: &mut World, actor: Entity) -> Option<String> {
    let viewshed = world.get::<Viewshed>(actor)?.visible.clone();
    let faction = world.get::<Faction>(actor)?.0.clone();
    let pos = *world.get::<GridPos>(actor)?;
    let mut q = world.query_filtered::<(&GridPos, &Faction, &DisplayName, &StableId), (With<HostileAi>, Without<Dead>)>();
    q.iter(world)
        .filter(|(p, f, ..)| f.0 != faction && viewshed.contains(**p))
        .min_by_key(|(p, _, _, id)| (pos.chebyshev(**p), **id))
        .map(|(_, _, name, _)| name.0.clone())
}

/// Can meditation (or insight) still raise this creature's progress?
/// Earlier stages always can (with a method); the last stage only if the method can reach the
/// next realm, and only until it is full (the bottleneck).
pub(crate) fn can_progress(world: &World, actor: Entity) -> bool {
    if root_percent(world, actor) == 0 {
        return false;
    }
    let Some(cult) = world.get::<Cultivation>(actor) else { return false };
    let reg = world.resource::<ContentRegistry>();
    let Some(realm) = reg.realms.get(&cult.realm) else { return false };
    let Some(method) = cult.method.as_ref().and_then(|m| reg.methods.get(m)) else { return false };
    if cult.stage < realm.last_stage() {
        return true;
    }
    let Some(next) = reg.next_realm(&cult.realm) else { return false };
    let cap = reg.realms.get(&method.max_realm).map_or(0, |r| r.order);
    next.order <= cap && cult.progress < realm.progress_per_stage
}

/// Add progress, advancing through stages automatically. Logs stage-ups and the bottleneck.
pub(crate) fn add_progress(world: &mut World, actor: Entity, amount: u32) {
    let Some(realm) = world
        .get::<Cultivation>(actor)
        .and_then(|c| world.resource::<ContentRegistry>().realms.get(&c.realm).cloned())
    else {
        return;
    };
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    let mut advanced_to = Vec::new();
    let mut reached_bottleneck = false;
    {
        let Some(mut cult) = world.get_mut::<Cultivation>(actor) else { return };
        let per = realm.progress_per_stage.max(1);
        let was_full = cult.stage == realm.last_stage() && cult.progress >= per;
        cult.progress = cult.progress.saturating_add(amount);
        while cult.progress >= per && cult.stage < realm.last_stage() {
            cult.progress -= per;
            cult.stage += 1;
            advanced_to.push(cult.stage);
        }
        if cult.stage == realm.last_stage() && cult.progress >= per {
            reached_bottleneck = !was_full;
            cult.progress = per;
        }
    }
    if !advanced_to.is_empty() {
        recompute_stats(world, actor);
    }
    if is_player {
        for stage in advanced_to {
            push_log(world, format!("Your cultivation advances: {}.", realm.stage_label(stage)));
        }
        if reached_bottleneck {
            push_log(world, format!("Your qi presses against the bottleneck of {}. You are ready to break through.", realm.name));
        }
    }
}

fn meditation_done(world: &World, actor: Entity) -> bool {
    let qi_full = world.get::<Qi>(actor).is_none_or(|q| q.current >= q.max);
    let hp_full = world.get::<Health>(actor).is_none_or(|h| h.current >= h.max);
    qi_full && hp_full && !can_progress(world, actor) && !has_blocked_meridian(world, actor)
}

fn has_blocked_meridian(world: &World, actor: Entity) -> bool {
    let kind = &world.resource::<ContentRegistry>().rules.meridian_kind;
    world.get::<Body>(actor).is_some_and(|b| b.parts.iter().any(|p| &p.kind == kind && p.condition == PartCondition::Blocked))
}

/// Validate the current actor's cultivation action and turn it into an event.
pub fn resolve_cultivation_intent(world: &mut World) {
    let Some(actor) = world.resource::<CurrentActor>().0 else { return };
    let Some(action) = world.get::<Intent>(actor).and_then(|i| i.0) else { return };
    if !action.is_cultivation_action() {
        return;
    }
    if let Some(mut intent) = world.get_mut::<Intent>(actor) {
        intent.0 = None;
    }
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    let result = match action {
        Action::Meditate => validate_meditate(world, actor).map(|_| SimEvent::Meditated { actor }),
        Action::Breakthrough => validate_breakthrough(world, actor).map(|_| SimEvent::BreakthroughAttempted { actor }),
        Action::UseTechnique(slot, target) => {
            validate_technique(world, actor, slot, target).map(|_| SimEvent::TechniqueUsed { actor, slot, target })
        }
        _ => unreachable!("filtered by is_cultivation_action"),
    };
    match result {
        Ok(event) => {
            world.resource_mut::<EventQueue>().push(event);
            world.resource_mut::<TurnOutcome>().spent = true;
        }
        Err(message) => {
            if matches!(action, Action::Meditate) {
                world.entity_mut(actor).remove::<Meditating>();
            }
            if is_player {
                push_log(world, message);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Meditation
// ---------------------------------------------------------------------------

fn validate_meditate(world: &mut World, actor: Entity) -> Result<(), String> {
    if world.get::<Cultivation>(actor).is_none() {
        return Err("You don't know how to cultivate.".to_string());
    }
    let already = world.get::<Meditating>(actor).is_some();
    if let Some(enemy) = hostile_in_view(world, actor) {
        return Err(if already {
            format!("Your meditation is broken: you sense the {enemy}.")
        } else {
            format!("You can't meditate with the {enemy} nearby.")
        });
    }
    if !already && meditation_done(world, actor) {
        return Err(stop_note(world, actor).unwrap_or_else(|| "Your qi is full and your body is whole.".to_string()));
    }
    Ok(())
}

/// Why meditation can't progress further, if it's for a reason worth telling the player.
fn stop_note(world: &World, actor: Entity) -> Option<String> {
    let cult = world.get::<Cultivation>(actor)?;
    let reg = world.resource::<ContentRegistry>();
    let realm = reg.realms.get(&cult.realm)?;
    let method = cult.method.as_ref().and_then(|m| reg.methods.get(m));
    if method.is_none() {
        return Some("You have no cultivation method; your qi has nowhere to go.".to_string());
    }
    if cult.stage < realm.last_stage() {
        return None;
    }
    let next = reg.next_realm(&cult.realm)?;
    match method {
        Some(m) if reg.realms.get(&m.max_realm).is_some_and(|cap| next.order > cap.order) => {
            Some(format!("Your {} can take you no further than {}. Find a better manual.", m.name, realm.name))
        }
        _ if cult.progress >= realm.progress_per_stage => {
            Some(format!("You stand at the bottleneck of {}. Attempt a breakthrough.", realm.name))
        }
        _ => None,
    }
}

/// Everything a turn of meditation can change, to detect a session that has stalled.
fn meditation_snapshot(world: &World, actor: Entity) -> (Option<Qi>, Option<Health>, Option<(String, u8, u32)>) {
    (
        world.get::<Qi>(actor).copied(),
        world.get::<Health>(actor).copied(),
        world.get::<Cultivation>(actor).map(|c| (c.realm.clone(), c.stage, c.progress)),
    )
}

pub fn handle_meditated(world: &mut World, actor: Entity) {
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    if world.get::<Meditating>(actor).is_none() {
        world.entity_mut(actor).insert(Meditating);
        if is_player {
            push_log(world, "You sit cross-legged and begin to circulate your qi.");
        }
    }
    let (qi_gain, progress_gain, hp_regen) = {
        let Some(cult) = world.get::<Cultivation>(actor) else { return };
        let reg = world.resource::<ContentRegistry>();
        let Some(realm) = reg.realms.get(&cult.realm) else { return };
        let method = cult.method.as_ref().and_then(|m| reg.methods.get(m));
        let qi_gain = realm.qi_per_meditation + method.map_or(0, |m| m.qi_bonus);
        let percent = method.map_or(0, |m| m.progress_percent);
        let base = (realm.progress_per_meditation.saturating_mul(percent).saturating_add(50) / 100).max(1);
        // The spirit root scales everything (a poor root crawls, a heavenly root flies).
        let progress_gain = (base.saturating_mul(root_percent(world, actor)).saturating_add(50) / 100).max(1);
        (qi_gain, progress_gain, realm.meditation_hp_regen)
    };
    let before = meditation_snapshot(world, actor);

    let qi_full = world.get::<Qi>(actor).is_none_or(|q| q.current >= q.max);
    if !qi_full {
        if let Some(mut qi) = world.get_mut::<Qi>(actor) {
            qi.current = (qi.current.saturating_add(qi_gain.max(0))).min(qi.max);
        }
    } else if can_progress(world, actor) {
        let bonus_gain = if crate::family::has_dual_cultivation_partner(world, actor) {
            (progress_gain * 3 / 2).max(progress_gain + 1)
        } else {
            progress_gain
        };
        add_progress(world, actor, bonus_gain);
    }
    if let Some(mut hp) = world.get_mut::<Health>(actor) {
        hp.current = (hp.current.saturating_add(hp_regen)).min(hp.max);
    }
    if let Some(name) = crate::meridians::try_clear_blocked(world, actor)
        && is_player
    {
        push_log(world, format!("Your qi surges and forces open your {name}."));
    }

    // A turn of meditation that changed nothing (and can't) would repeat forever: stop.
    let stalled = meditation_snapshot(world, actor) == before && !has_blocked_meridian(world, actor);
    if stalled || meditation_done(world, actor) {
        world.entity_mut(actor).remove::<Meditating>();
        if is_player {
            let mut text = "You open your eyes, refreshed.".to_string();
            if let Some(note) = stop_note(world, actor) {
                text.push(' ');
                text.push_str(&note);
            }
            push_log(world, text);
        }
    }
}

/// Keeps a meditation session going on the meditator's turns (like auto-travel).
pub fn decide_auto_meditation(
    current: Res<CurrentActor>,
    mut meditators: Query<&mut Intent, (With<Meditating>, Without<Dead>)>,
) {
    let Some(actor) = current.0 else { return };
    if let Ok(mut intent) = meditators.get_mut(actor)
        && intent.0.is_none()
    {
        intent.0 = Some(Action::Meditate);
    }
}

// ---------------------------------------------------------------------------
// Breakthroughs and deviations
// ---------------------------------------------------------------------------

/// Success chance (percent) of a breakthrough attempt right now, if one is possible at all.
pub fn breakthrough_chance(world: &World, actor: Entity) -> Option<u32> {
    let cult = world.get::<Cultivation>(actor)?;
    let reg = world.resource::<ContentRegistry>();
    let realm = reg.realms.get(&cult.realm)?;
    let method = cult.method.as_ref().and_then(|m| reg.methods.get(m))?;
    let chance = realm.breakthrough_chance as i32 + method.breakthrough_bonus + cult.breakthrough_aid;
    Some(chance.clamp(reg.rules.breakthrough_min_chance, reg.rules.breakthrough_max_chance) as u32)
}

fn validate_breakthrough(world: &mut World, actor: Entity) -> Result<(), String> {
    let cult = world.get::<Cultivation>(actor).ok_or("You don't know how to cultivate.")?.clone();
    let realm = {
        let reg = world.resource::<ContentRegistry>();
        let realm = reg.realms.get(&cult.realm).cloned().ok_or("Your realm is unknown.")?;
        let next = reg.next_realm(&cult.realm).ok_or("There is no higher realm known to you.")?;
        let method = cult.method.as_ref().and_then(|m| reg.methods.get(m));
        let cap = method.and_then(|m| reg.realms.get(&m.max_realm)).map_or(0, |r| r.order);
        match method {
            None => return Err("You need a cultivation method to break through.".to_string()),
            Some(m) if next.order > cap => {
                return Err(format!("Your {} cannot take you to {}. Find a better manual.", m.name, next.name));
            }
            _ => {}
        }
        realm
    };
    if cult.stage < realm.last_stage() || cult.progress < realm.progress_per_stage {
        return Err(format!(
            "You are not ready: {} ({}/{}).",
            realm.stage_label(cult.stage),
            cult.progress,
            realm.progress_per_stage
        ));
    }
    if world.get::<Qi>(actor).is_some_and(|q| q.current < q.max) {
        return Err("Your dantian must be full of qi before you break through.".to_string());
    }
    if let Some(enemy) = hostile_in_view(world, actor) {
        return Err(format!("Not with the {enemy} watching!"));
    }
    Ok(())
}

pub fn handle_breakthrough(world: &mut World, actor: Entity) {
    if validate_breakthrough(world, actor).is_err() {
        return;
    }
    let chance = breakthrough_chance(world, actor).unwrap_or(5);
    let (next_id, next_name, deviation_chance, deviation_pool) = {
        let cult = world.get::<Cultivation>(actor).expect("validated");
        let reg = world.resource::<ContentRegistry>();
        let realm = &reg.realms[&cult.realm];
        let next = reg.next_realm(&cult.realm).expect("validated");
        let owned = world.get::<Mutations>(actor).map(|m| m.0.clone()).unwrap_or_default();
        let pool: Vec<String> = realm.deviation_mutations.iter().filter(|m| !owned.contains(m)).cloned().collect();
        (next.id.clone(), next.name.clone(), realm.deviation_chance, pool)
    };
    let (who, is_player) = label(world, actor);
    let success = world.resource_mut::<SimRng>().chance(chance);
    if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
        cult.breakthrough_aid = 0;
    }

    if success {
        if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
            cult.realm = next_id;
            cult.stage = 0;
            cult.progress = 0;
        }
        recompute_stats(world, actor);
        if let Some(mut h) = world.get_mut::<Health>(actor) {
            h.current = h.max;
        }
        if let Some(mut q) = world.get_mut::<Qi>(actor) {
            q.current = q.max;
        }
        let text = if is_player {
            format!("Heaven and earth qi floods your meridians. You have broken through to {next_name}!")
        } else {
            format!("{} breaks through to {next_name}!", capitalize(&who))
        };
        push_log_seen(world, &[actor], text);
        return;
    }

    // Failure: qi deviation.
    if let Some(mut q) = world.get_mut::<Qi>(actor) {
        q.current = 0;
    }
    if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
        cult.progress /= 2;
    }
    // A deviation hurts badly but never kills outright.
    let divisor = world.resource::<ContentRegistry>().rules.deviation_damage_divisor.max(1);
    push_log_seen(
        world,
        &[actor],
        if is_player {
            "Your qi runs wild through your meridians - a qi deviation!".to_string()
        } else {
            format!("{}'s qi runs wild!", capitalize(&who))
        },
    );
    let mut rng = world.resource_mut::<SimRng>();
    let mutate = !deviation_pool.is_empty() && rng.chance(deviation_chance);
    let picked = if mutate { rng.pick_weighted(&deviation_pool, |_| 1).cloned() } else { None };
    if let Some(mutation) = picked {
        apply_mutation(world, actor, &mutation);
    }
    let tear = world.resource::<ContentRegistry>().rules.deviation_meridian_chance;
    if world.resource_mut::<SimRng>().chance(tear)
        && let Some((name, condition)) = crate::meridians::injure_random_meridian(world, actor)
    {
        let whose = if is_player { "your".to_string() } else { format!("{}'s", who) };
        push_log_seen(world, &[actor], format!("The backlash tears through {whose} {name}: it is {}.", condition.label()));
    }
    let damage = world.get::<Health>(actor).map_or(0, |h| (h.max / divisor).max(1).min(h.current - 1));
    if damage > 0 {
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: actor, source: None, amount: damage });
    }
}

/// Give a creature a mutation: stat modifiers, extra body parts, and a log line with its badge.
pub fn apply_mutation(world: &mut World, actor: Entity, mutation_id: &str) {
    let Some(def) = world.resource::<ContentRegistry>().mutations.get(mutation_id).cloned() else { return };
    let has = world.get::<Mutations>(actor).map(|m| m.0.iter().any(|x| x == mutation_id));
    match has {
        Some(true) => return,
        Some(false) => {
            if let Some(mut m) = world.get_mut::<Mutations>(actor) {
                m.0.push(mutation_id.to_string());
            }
        }
        None => {
            world.entity_mut(actor).insert(Mutations(vec![mutation_id.to_string()]));
        }
    }
    if let Some(mut body) = world.get_mut::<Body>(actor) {
        for part in &def.adds_parts {
            body.parts.push(BodyPart::from_def(part));
        }
    }
    recompute_stats(world, actor);
    let (who, is_player) = label(world, actor);
    let text = if is_player {
        format!("{} [{}]", def.description, def.badge)
    } else {
        format!("{} is twisted by its qi. [{}]", capitalize(&who), def.badge)
    };
    push_log_seen(world, &[actor], text);
}

/// Kills feed cultivation: the killer gains the victim's `insight` as progress.
pub fn grant_insight(world: &mut World, killer: Entity, victim: Entity) {
    if !can_progress(world, killer) {
        return;
    }
    let insight = {
        let reg = world.resource::<ContentRegistry>();
        world.get::<CreatureKind>(victim).and_then(|k| reg.creatures.get(&k.0)).map_or(0, |d| d.insight)
    };
    add_progress(world, killer, insight);
}

// ---------------------------------------------------------------------------
// Techniques
// ---------------------------------------------------------------------------

fn technique_at(world: &World, actor: Entity, slot: u8) -> Option<crate::content::TechniqueDef> {
    let id = world.get::<Techniques>(actor)?.0.get(slot as usize)?.clone();
    world.resource::<ContentRegistry>().techniques.get(&id).cloned()
}

fn realm_order(world: &World, actor: Entity) -> u32 {
    let reg = world.resource::<ContentRegistry>();
    world.get::<Cultivation>(actor).and_then(|c| reg.realms.get(&c.realm)).map_or(0, |r| r.order)
}

fn living_blocker_at(world: &mut World, pos: GridPos, except: Entity) -> Option<Entity> {
    let mut q = world.query_filtered::<(Entity, &GridPos), (With<BlocksMovement>, Without<Dead>)>();
    q.iter(world).find(|(e, p)| **p == pos && *e != except).map(|(e, _)| e)
}

/// Why `actor` can't use technique `slot` on `target` right now (`Ok` if it can).
pub fn technique_usable(world: &mut World, actor: Entity, slot: u8, target: GridPos) -> Result<(), String> {
    let tech = technique_at(world, actor, slot).ok_or("You don't know that technique.")?;
    if let Some(min) = &tech.min_realm {
        let reg = world.resource::<ContentRegistry>();
        let needed = reg.realms.get(min).map_or(0, |r| r.order);
        if realm_order(world, actor) < needed {
            let name = reg.realms.get(min).map_or(min.as_str(), |r| r.name.as_str()).to_string();
            return Err(format!("{} requires {name}.", tech.name));
        }
    }
    let qi = world.get::<Qi>(actor).map_or(0, |q| q.current);
    let cost = technique_cost(world, actor, &tech);
    if let Some(part) = &tech.meridian
        && let Some((name, condition)) = crate::meridians::part_condition(world, actor, part)
        && matches!(condition, PartCondition::Damaged | PartCondition::Severed)
    {
        return Err(format!("Your {name} is {}; {} cannot flow.", condition.label(), tech.name));
    }
    if qi < cost {
        return Err(format!("Not enough qi for {} ({qi}/{cost}).", tech.name));
    }
    let pos = *world.get::<GridPos>(actor).ok_or("You are nowhere.")?;
    let sees = world.get::<Viewshed>(actor).is_some_and(|v| v.visible.contains(target));
    match tech.effect {
        TechniqueEffect::Heal => {
            if world.get::<Health>(actor).is_some_and(|h| h.current >= h.max) {
                return Err("You are not wounded.".to_string());
            }
        }
        TechniqueEffect::Strike => {
            if pos.chebyshev(target) != 1 || living_blocker_at(world, target, actor).is_none() {
                return Err(format!("{} needs an adjacent target.", tech.name));
            }
        }
        TechniqueEffect::Bolt => {
            if target == pos || pos.chebyshev(target) > tech.range {
                return Err(format!("{} reaches {} cells.", tech.name, tech.range));
            }
            if !sees {
                return Err("You can't see that spot.".to_string());
            }
        }
        TechniqueEffect::Leap => {
            if target == pos || pos.chebyshev(target) > tech.range {
                return Err(format!("{} reaches {} cells.", tech.name, tech.range));
            }
            if !sees || !world.resource::<TileMap>().is_walkable(target) || living_blocker_at(world, target, actor).is_some() {
                return Err("You can't land there.".to_string());
            }
        }
    }
    Ok(())
}

fn validate_technique(world: &mut World, actor: Entity, slot: u8, target: GridPos) -> Result<(), String> {
    technique_usable(world, actor, slot, target)
}

/// Qi cost of a technique for this actor: more when its meridian is blocked.
pub fn technique_cost(world: &World, actor: Entity, tech: &crate::content::TechniqueDef) -> i32 {
    let blocked = tech
        .meridian
        .as_ref()
        .and_then(|part| crate::meridians::part_condition(world, actor, part))
        .is_some_and(|(_, c)| c == PartCondition::Blocked);
    if blocked {
        let percent = world.resource::<ContentRegistry>().rules.blocked_technique_cost_percent as i32;
        (tech.qi_cost * percent + 99) / 100
    } else {
        tech.qi_cost
    }
}

fn technique_hit(world: &mut World, actor: Entity, victim: Entity, tech_name: &str, damage: IntRange, bonus: i32) {
    let accuracy = (world.get::<Combat>(actor).map_or(50, |c| c.accuracy) as i32 + bonus).clamp(5, 100) as u32;
    let armor = total_armor(world, victim);
    let mut rng = world.resource_mut::<SimRng>();
    let hit = rng.chance(accuracy);
    let amount = (rng.range_inclusive(damage.min, damage.max) - armor).max(0);
    let (victim_name, _) = label(world, victim);
    if !hit {
        push_log_seen(world, &[actor, victim], format!("{tech_name} misses {victim_name}."));
    } else if amount == 0 {
        push_log_seen(world, &[actor, victim], format!("{tech_name} glances off {victim_name}."));
    } else {
        push_log_seen(world, &[actor, victim], format!("{tech_name} hits {victim_name} for {amount} damage!"));
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: victim, source: Some(actor), amount });
    }
}

pub fn handle_technique(world: &mut World, actor: Entity, slot: u8, target: GridPos) {
    if technique_usable(world, actor, slot, target).is_err() {
        return;
    }
    let tech = technique_at(world, actor, slot).expect("validated");
    let cost = technique_cost(world, actor, &tech);
    if let Some(mut qi) = world.get_mut::<Qi>(actor) {
        qi.current -= cost;
    }
    let (who, is_player) = label(world, actor);
    let verb = if is_player { "use" } else { "uses" };
    push_log_seen(world, &[actor], format!("{} {verb} {}.", capitalize(&who), tech.name));
    let from = *world.get::<GridPos>(actor).expect("validated");

    match tech.effect {
        TechniqueEffect::Strike => {
            if let Some(victim) = living_blocker_at(world, target, actor) {
                technique_hit(world, actor, victim, &tech.name, tech.damage.expect("validated content"), tech.accuracy_bonus);
            }
        }
        TechniqueEffect::Bolt => {
            let mut struck = None;
            for cell in TileMap::line(from, target) {
                if !world.resource::<TileMap>().is_walkable(cell) {
                    break;
                }
                if let Some(victim) = living_blocker_at(world, cell, actor) {
                    struck = Some(victim);
                    break;
                }
            }
            match struck {
                Some(victim) => {
                    technique_hit(world, actor, victim, &tech.name, tech.damage.expect("validated content"), tech.accuracy_bonus)
                }
                None => push_log_seen(world, &[actor], format!("{} dissipates into the air.", tech.name)),
            }
        }
        TechniqueEffect::Heal => {
            let healed = if let Some(mut h) = world.get_mut::<Health>(actor) {
                let before = h.current;
                h.current = (h.current + tech.heal).min(h.max);
                h.current - before
            } else {
                0
            };
            push_log_seen(world, &[actor], format!("Wounds close (+{healed} HP)."));
        }
        TechniqueEffect::Leap => {
            if let Some(mut pos) = world.get_mut::<GridPos>(actor) {
                *pos = target;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Views
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TechniqueView {
    pub slot: u8,
    pub id: String,
    pub name: String,
    pub description: String,
    pub effect: TechniqueEffect,
    pub qi_cost: i32,
    pub range: i32,
    /// Why it can't be used at all right now (realm too low, not enough qi), if so.
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MutationView {
    pub name: String,
    pub badge: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CultivationView {
    pub realm: String,
    /// Realm and stage, e.g. "Qi Condensation (3rd Layer)".
    pub stage_label: String,
    pub stage: u8,
    pub stage_count: u8,
    /// "mortal" or "immortal".
    pub tier: String,
    pub next_realm: Option<String>,
    pub qi: i32,
    pub max_qi: i32,
    /// Progress within the current stage.
    pub progress: u32,
    pub progress_required: u32,
    pub method: Option<String>,
    pub element: Option<String>,
    /// Breakthrough success chance if an attempt is possible right now.
    pub breakthrough_chance: Option<u32>,
    /// Reason a breakthrough isn't possible right now.
    pub breakthrough_blocked: Option<String>,
    pub techniques: Vec<TechniqueView>,
    pub mutations: Vec<MutationView>,
    pub meditating: bool,
}

impl crate::sim::Simulation {
    /// Cultivation state of a creature, for UIs.
    pub fn cultivation(&mut self, creature: Entity) -> Option<CultivationView> {
        let world = self.world_mut();
        let breakthrough_blocked = validate_breakthrough(world, creature).err();
        let world: &World = world;
        let cult = world.get::<Cultivation>(creature)?.clone();
        let qi = world.get::<Qi>(creature).copied().unwrap_or(Qi { current: 0, max: 0 });
        let reg = world.resource::<ContentRegistry>();
        let realm = reg.realms.get(&cult.realm)?;
        let method = cult.method.as_ref().and_then(|m| reg.methods.get(m));
        let breakthrough_chance =
            if breakthrough_blocked.is_none() { breakthrough_chance(world, creature) } else { None };
        let known = world.get::<Techniques>(creature).map(|t| t.0.clone()).unwrap_or_default();
        let order = realm.order;
        let techniques = known
            .iter()
            .enumerate()
            .filter_map(|(i, id)| {
                let t = reg.techniques.get(id)?;
                let needed = t.min_realm.as_ref().and_then(|r| reg.realms.get(r));
                let cost = technique_cost(world, creature, t);
                let meridian = t.meridian.as_ref().and_then(|p| crate::meridians::part_condition(world, creature, p));
                let blocked = match (needed, meridian) {
                    (Some(r), _) if r.order > order => Some(format!("requires {}", r.name)),
                    (_, Some((name, c))) if matches!(c, PartCondition::Damaged | PartCondition::Severed) => {
                        Some(format!("{name} {}", c.label()))
                    }
                    _ if qi.current < cost => Some(format!("needs {cost} qi")),
                    _ => None,
                };
                Some(TechniqueView {
                    slot: i as u8,
                    id: id.clone(),
                    name: t.name.clone(),
                    description: t.description.clone(),
                    effect: t.effect,
                    qi_cost: cost,
                    range: t.range,
                    blocked,
                })
            })
            .collect();
        let mutations = world
            .get::<Mutations>(creature)
            .map(|m| {
                m.0.iter()
                    .filter_map(|id| reg.mutations.get(id))
                    .map(|d| MutationView { name: d.name.clone(), badge: d.badge.clone(), description: d.description.clone() })
                    .collect()
            })
            .unwrap_or_default();
        Some(CultivationView {
            realm: realm.name.clone(),
            stage_label: realm.stage_label(cult.stage),
            stage: cult.stage,
            stage_count: realm.stages.len() as u8,
            tier: match realm.tier {
                crate::content::Tier::Mortal => "mortal".to_string(),
                crate::content::Tier::Immortal => "immortal".to_string(),
            },
            next_realm: reg.next_realm(&cult.realm).map(|r| r.name.clone()),
            qi: qi.current,
            max_qi: qi.max,
            progress: cult.progress,
            progress_required: realm.progress_per_stage,
            method: method.map(|m| m.name.clone()),
            element: method.map(|m| m.element.label().to_string()),
            breakthrough_chance,
            breakthrough_blocked,
            techniques,
            mutations,
            meditating: world.get::<Meditating>(creature).is_some(),
        })
    }

    /// Whether `creature` could use technique `slot` on `target` right now.
    pub fn technique_usable(&mut self, creature: Entity, slot: u8, target: GridPos) -> Result<(), String> {
        technique_usable(self.world_mut(), creature, slot, target)
    }
}
