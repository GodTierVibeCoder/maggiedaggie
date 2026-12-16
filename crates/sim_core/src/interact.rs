//! Social actions: talking, asking, gifts, insults and recruiting companions. Every exchange
//! feeds the social graph, and personality traits change how much each one matters, so what
//! people say and do depends on who they are and what they remember about you.

use crate::components::*;
use crate::content::{ContentRegistry, Mood, TraitDef};
use crate::grid::GridPos;
use crate::items::item_def;
use crate::rng::SimRng;
use crate::systems::{CurrentActor, TurnOutcome, capitalize, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;

/// Opinion at or above which people speak warmly, and at or below which they turn cold.
const WARM: i32 = 20;
const COLD: i32 = -20;
/// Opinion needed before someone will travel with you (traits adjust it).
pub const RECRUIT_OPINION: i32 = 30;
/// Opinion lost to a plain insult (before traits).
const INSULT_OPINION: i32 = 10;

fn adjacent(world: &World, a: Entity, b: Entity) -> bool {
    match (world.get::<GridPos>(a), world.get::<GridPos>(b)) {
        (Some(pa), Some(pb)) => a != b && pa.chebyshev(*pb) <= 1,
        _ => false,
    }
}

fn alive(world: &World, e: Entity) -> bool {
    world.get_entity(e).is_ok() && world.get::<Dead>(e).is_none()
}

/// Personality traits of `e`.
pub fn traits_of(world: &World, e: Entity) -> Vec<TraitDef> {
    let reg = world.resource::<ContentRegistry>();
    world.get::<PersonalityTraits>(e).map(|t| t.0.iter().filter_map(|id| reg.traits.get(id).cloned()).collect()).unwrap_or_default()
}

fn opinion(world: &World, holder: Entity, about: Entity) -> i32 {
    let (Some(s), Some(l)) = (world.get::<StableId>(holder), world.get::<StableId>(about)) else { return 0 };
    let now = world.resource::<crate::systems::GameTime>().ticks;
    let fade = world.resource::<ContentRegistry>().rules.memory_fade_ticks;
    world.resource::<crate::social::SocialGraph>().get(*s, *l).map_or(0, |r| r.opinion(now, fade))
}

/// How `speaker` feels about `listener`, as a mood.
pub fn mood_toward(world: &World, speaker: Entity, listener: Entity) -> Mood {
    let opinion = opinion(world, speaker, listener);
    if world.get::<HostileAi>(speaker).is_some() || opinion <= COLD {
        Mood::Cold
    } else if opinion >= WARM {
        Mood::Warm
    } else {
        Mood::Neutral
    }
}

/// Opinion `person` needs of someone before agreeing to travel together.
pub fn recruit_threshold(world: &World, person: Entity) -> i32 {
    RECRUIT_OPINION - traits_of(world, person).iter().map(|t| t.recruit_bonus).sum::<i32>()
}

/// A line on `topic` for `speaker` to say to `listener`, with placeholders filled in.
fn pick_line(world: &mut World, speaker: Entity, listener: Entity, topic: &str) -> Option<String> {
    let mood = mood_toward(world, speaker, listener);
    let kind = world.get::<CreatureKind>(speaker).map(|k| k.0.clone()).unwrap_or_default();
    let lines: Vec<String> = {
        let reg = world.resource::<ContentRegistry>();
        reg.dialogue
            .values()
            .filter(|d| d.topic == topic && d.mood.is_none_or(|m| m == mood))
            .filter(|d| d.speakers.is_empty() || d.speakers.contains(&kind))
            .flat_map(|d| d.lines.iter().cloned())
            .collect()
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

fn say(world: &mut World, speaker: Entity, listener: Entity, topic: &str) {
    let line = pick_line(world, speaker, listener, topic).unwrap_or_else(|| "...".to_string());
    let (name, _) = label(world, speaker);
    push_log_seen(world, &[speaker, listener], format!("{}: \"{line}\"", capitalize(&name)));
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
        Action::AskAbout(target) => ask_about(world, actor, target),
        Action::Insult(target) => insult(world, actor, target),
        Action::Recruit(target) => recruit(world, actor, target),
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

/// Common checks for talking to someone: close, alive, and a person.
fn person_in_reach(world: &World, actor: Entity, target: Entity) -> Result<(), String> {
    if !alive(world, target) || !adjacent(world, actor, target) {
        return Err("There's no one close enough.".to_string());
    }
    if world.get::<Persona>(target).is_none() {
        let (name, _) = label(world, target);
        return Err(format!("{} has nothing to say to you.", capitalize(&name)));
    }
    Ok(())
}

fn talk(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    person_in_reach(world, actor, target)?;
    let mood = mood_toward(world, target, actor);
    say(world, target, actor, "chat");
    if mood != Mood::Cold && crate::social::has_memory(world, target) {
        let bonus: i32 = traits_of(world, target).iter().map(|t| t.chat_bonus).sum();
        let gain = (3 + bonus).max(0);
        if gain > 0 {
            crate::social::remember(world, target, actor, "passed the time with me", gain, true);
        }
    }
    Ok(())
}

fn ask_about(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    person_in_reach(world, actor, target)?;
    if mood_toward(world, target, actor) == Mood::Cold {
        let (name, _) = label(world, target);
        push_log_seen(world, &[actor, target], format!("{} turns away without a word.", capitalize(&name)));
        return Ok(());
    }
    say(world, target, actor, "realm");
    Ok(())
}

fn insult(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    person_in_reach(world, actor, target)?;
    let traits = traits_of(world, target);
    let mut loss = INSULT_OPINION as i64;
    for t in &traits {
        loss = loss * t.insult_percent as i64 / 100;
    }
    let loss = loss.max(1) as i32;
    if crate::social::has_memory(world, target) {
        crate::social::remember(world, target, actor, "insulted me", -loss, true);
    }
    say(world, target, actor, "insulted");
    // The quick-tempered fight back once they've had enough.
    let threshold = traits.iter().filter(|t| t.anger_threshold != 0).map(|t| t.anger_threshold).max();
    if let Some(threshold) = threshold
        && opinion(world, target, actor) <= threshold
        && world.get::<NeutralAi>(target).is_some()
    {
        world.entity_mut(target).remove::<NeutralAi>().insert(HostileAi);
        let (name, _) = label(world, target);
        push_log_seen(world, &[target], format!("{} flies at you in a rage!", capitalize(&name)));
    }
    Ok(())
}

fn recruit(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    person_in_reach(world, actor, target)?;
    let (name, _) = label(world, target);
    if world.get::<Companion>(target).is_some() {
        return Err(format!("{} already travels with you.", capitalize(&name)));
    }
    if world.get::<NeutralAi>(target).is_none() {
        return Err(format!("{} is in no mood to listen.", capitalize(&name)));
    }
    if opinion(world, target, actor) < recruit_threshold(world, target) {
        say(world, target, actor, "recruit_no");
        return Ok(());
    }
    say(world, target, actor, "recruit_yes");
    let leader = world.get::<StableId>(actor).map_or(0, |id| id.0);
    let faction = world.get::<Faction>(actor).cloned();
    let mut e = world.entity_mut(target);
    e.remove::<(NeutralAi, Home)>().insert(Companion { leader });
    if let Some(faction) = faction {
        e.insert(faction);
    }
    if crate::social::has_memory(world, target) {
        crate::social::remember(world, target, actor, "travels with me", 10, false);
    }
    push_log_seen(world, &[actor, target], format!("{} joins you.", capitalize(&name)));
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
        let mut value = (def.value as i64).max(1);
        let mut disliked = false;
        for t in &traits_of(world, target) {
            value = value * t.gift_percent as i64 / 100;
            if t.likes.contains(&def.category) {
                value *= 2;
            }
            disliked |= t.dislikes.contains(&def.category);
        }
        let opinion = if disliked { 0 } else { (value / 2).clamp(1, 25) as i32 };
        if opinion > 0 {
            crate::social::remember(world, target, actor, &format!("gave me a {}", def.name), opinion, true);
        }
        if world.get::<HostileAi>(target).is_none() {
            text.push_str(match opinion {
                0 => " They don't seem to want it.",
                1..=9 => " They nod their thanks.",
                _ => " They look delighted.",
            });
        }
    }
    push_log_seen(world, &[actor, target], text);
    Ok(())
}
