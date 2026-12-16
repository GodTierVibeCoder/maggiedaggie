//! Social actions: talking and giving gifts. Every exchange feeds the social graph, so what
//! people say to you depends on what they remember about you.

use crate::components::*;
use crate::content::{ContentRegistry, Mood};
use crate::grid::GridPos;
use crate::items::item_def;
use crate::rng::SimRng;
use crate::systems::{CurrentActor, TurnOutcome, capitalize, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;

/// Opinion at or above which people speak warmly, and at or below which they turn cold.
const WARM: i32 = 20;
const COLD: i32 = -20;

fn adjacent(world: &World, a: Entity, b: Entity) -> bool {
    match (world.get::<GridPos>(a), world.get::<GridPos>(b)) {
        (Some(pa), Some(pb)) => a != b && pa.chebyshev(*pb) <= 1,
        _ => false,
    }
}

fn alive(world: &World, e: Entity) -> bool {
    world.get_entity(e).is_ok() && world.get::<Dead>(e).is_none()
}

/// How `speaker` feels about `listener`, as a mood.
pub fn mood_toward(world: &World, speaker: Entity, listener: Entity) -> Mood {
    let (Some(s), Some(l)) = (world.get::<StableId>(speaker), world.get::<StableId>(listener)) else { return Mood::Neutral };
    let now = world.resource::<crate::systems::GameTime>().ticks;
    let fade = world.resource::<ContentRegistry>().rules.memory_fade_ticks;
    let opinion = world.resource::<crate::social::SocialGraph>().get(*s, *l).map_or(0, |r| r.opinion(now, fade));
    if world.get::<HostileAi>(speaker).is_some() || opinion <= COLD {
        Mood::Cold
    } else if opinion >= WARM {
        Mood::Warm
    } else {
        Mood::Neutral
    }
}

/// A line for `speaker` to say to `listener`, with placeholders filled in.
fn pick_line(world: &mut World, speaker: Entity, listener: Entity) -> Option<String> {
    let mood = mood_toward(world, speaker, listener);
    let kind = world.get::<CreatureKind>(speaker).map(|k| k.0.clone()).unwrap_or_default();
    let lines: Vec<String> = {
        let reg = world.resource::<ContentRegistry>();
        let specific: Vec<String> = reg
            .dialogue
            .values()
            .filter(|d| d.mood == mood && d.speakers.contains(&kind))
            .flat_map(|d| d.lines.iter().cloned())
            .collect();
        if specific.is_empty() {
            reg.dialogue.values().filter(|d| d.mood == mood && d.speakers.is_empty()).flat_map(|d| d.lines.iter().cloned()).collect()
        } else {
            // Speaker-specific lines mixed with the generic ones.
            let mut all = specific;
            all.extend(reg.dialogue.values().filter(|d| d.mood == mood && d.speakers.is_empty()).flat_map(|d| d.lines.iter().cloned()));
            all
        }
    };
    let line = world.resource_mut::<SimRng>().pick_weighted(&lines, |_| 1)?.clone();
    let name = |e: Entity| world.get::<DisplayName>(e).map(|n| n.0.clone()).unwrap_or_default();
    let dungeon = world.resource::<crate::dungeon::Dungeon>();
    let village = dungeon.zone_names.first().cloned().unwrap_or_else(|| "this place".to_string());
    let realm = dungeon.zone_names.last().cloned().unwrap_or_else(|| "the secret realm".to_string());
    Some(
        line.replace("{player}", &name(listener))
            .replace("{name}", &name(speaker))
            .replace("{village}", &village)
            .replace("{realm}", &realm),
    )
}

/// Validate the current actor's social action and carry it out.
pub fn resolve_social_intent(world: &mut World) {
    let Some(actor) = world.resource::<CurrentActor>().0 else { return };
    let Some(action) = world.get::<Intent>(actor).and_then(|i| i.0) else { return };
    if !action.is_social_action() {
        return;
    }
    if let Some(mut intent) = world.get_mut::<Intent>(actor) {
        intent.0 = None;
    }
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    let result = match action {
        Action::Talk(target) => talk(world, actor, target),
        Action::Give(item, target) => give(world, actor, item, target),
        _ => unreachable!("filtered by is_social_action"),
    };
    match result {
        Ok(()) => world.resource_mut::<TurnOutcome>().spent = true,
        Err(message) => {
            if is_player {
                push_log(world, message);
            }
        }
    }
}

fn talk(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    if !alive(world, target) || !adjacent(world, actor, target) {
        return Err("There's no one close enough to talk to.".to_string());
    }
    let (target_name, _) = label(world, target);
    if world.get::<Persona>(target).is_none() {
        return Err(format!("{} has nothing to say to you.", capitalize(&target_name)));
    }
    let mood = mood_toward(world, target, actor);
    let line = pick_line(world, target, actor).unwrap_or_else(|| "...".to_string());
    push_log_seen(world, &[actor, target], format!("{}: \"{line}\"", capitalize(&target_name)));
    if mood != Mood::Cold && crate::social::has_memory(world, target) {
        crate::social::remember(world, target, actor, "passed the time with me", 3, true);
    }
    Ok(())
}

fn give(world: &mut World, actor: Entity, item: Entity, target: Entity) -> Result<(), String> {
    let carried = world.get::<Inventory>(actor).is_some_and(|inv| inv.items.contains(&item));
    if !carried {
        return Err("You can only give things you are carrying (unequip it first).".to_string());
    }
    if !alive(world, target) || !adjacent(world, actor, target) {
        return Err("There's no one close enough to take it.".to_string());
    }
    let (target_name, _) = label(world, target);
    let Some(def) = item_def(world, item).cloned() else { return Err("That isn't something you can give.".to_string()) };
    let room = world.get::<Inventory>(target).map(|inv| inv.capacity - crate::items::carried_weight(world, target));
    match room {
        None => return Err(format!("{} can't hold anything.", capitalize(&target_name))),
        Some(space) if space < def.weight => return Err(format!("{} can't carry the {}.", capitalize(&target_name), def.name)),
        _ => {}
    }
    if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
        inv.items.retain(|i| *i != item);
    }
    if let Some(mut inv) = world.get_mut::<Inventory>(target) {
        inv.items.push(item);
    }
    let (who, is_player) = label(world, actor);
    let verb = if is_player { "give" } else { "gives" };
    let mut text = format!("{} {verb} the {} to {target_name}.", capitalize(&who), def.name);
    if crate::social::has_memory(world, target) {
        let opinion = (def.value as i32 / 2).clamp(1, 20);
        crate::social::remember(world, target, actor, &format!("gave me a {}", def.name), opinion, true);
        if world.get::<HostileAi>(target).is_none() {
            text.push_str(if opinion >= 10 { " They look delighted." } else { " They nod their thanks." });
        }
    }
    push_log_seen(world, &[actor, target], text);
    Ok(())
}
