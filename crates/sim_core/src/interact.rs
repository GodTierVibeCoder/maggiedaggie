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
    let personal = world.resource::<crate::social::SocialGraph>().get(*s, *l).map_or(0, |r| r.opinion(now, fade));
    let rep = if world.get::<DirectPlayerControl>(about).is_some() {
        let faction = world.get::<Faction>(holder).map(|f| f.0.as_str()).unwrap_or_default();
        crate::social::reputation_of(world, faction) / 4
    } else {
        0
    };
    (personal + rep).clamp(-crate::social::OPINION_LIMIT, crate::social::OPINION_LIMIT)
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
        Action::Spar(target) => spar(world, actor, target),
        Action::Train(target) => train(world, actor, target),
        Action::Threaten(target) => threaten(world, actor, target),
        Action::Dismiss(target) => dismiss(world, actor, target),
        Action::ProposeBond(target, bond) => propose_bond(world, actor, target, bond),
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
    if world.get::<DirectPlayerControl>(actor).is_some() {
        crate::knowledge::reveal_to_player(world, target, crate::knowledge::KNOW_TRAITS);
        crate::skills::practice(world, actor, crate::skills::SkillId::SilverTongue, 1);
    }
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
        // Injured peaceful people immediately take gifted healing medicine, earning deep gratitude if badly hurt.
        let mut rescued = false;
        if let Some(use_eff) = &def.on_use
            && use_eff.heal > 0
            && world.get::<HostileAi>(target).is_none()
            && let Some(mut hp) = world.get_mut::<Health>(target)
            && hp.current < hp.max
        {
            let badly_wounded = hp.current * 2 <= hp.max;
            hp.current = (hp.current + use_eff.heal).min(hp.max);
            if use_eff.consumed {
                if let Some(mut inv) = world.get_mut::<Inventory>(target) {
                    inv.items.retain(|i| *i != item);
                }
                world.despawn(item);
            }
            if badly_wounded {
                rescued = true;
                crate::social::remember(world, target, actor, "saved my life", 35, false);
                if world.get::<DirectPlayerControl>(actor).is_some()
                    && let Some(fac) = world.get::<Faction>(target).map(|f| f.0.clone())
                {
                    crate::social::add_reputation(world, &fac, 5);
                }
            }
        }
        if world.get::<HostileAi>(target).is_none() {
            text.push_str(if rescued {
                " They swallow it in relief — you saved their life."
            } else {
                match opinion {
                    0 => " They don't seem to want it.",
                    1..=9 => " They nod their thanks.",
                    _ => " They look delighted.",
                }
            });
        }
    }
    push_log_seen(world, &[actor, target], text);
    if world.get::<DirectPlayerControl>(actor).is_some() {
        crate::knowledge::reveal_to_player(world, target, crate::knowledge::KNOW_TRAITS);
        crate::skills::practice(world, actor, crate::skills::SkillId::SilverTongue, 1);
    }
    Ok(())
}

fn realm_order(world: &World, e: Entity) -> u32 {
    let reg = world.resource::<ContentRegistry>();
    world.get::<Cultivation>(e).and_then(|c| reg.realms.get(&c.realm)).map_or(0, |r| r.order)
}

fn combat_power(world: &World, e: Entity) -> i32 {
    let order = realm_order(world, e) as i32;
    let max_hp = world.get::<Health>(e).map_or(10, |h| h.max);
    let weapon_max = items_weapon_max(world, e);
    order * 25 + max_hp + weapon_max * 2
}

fn items_weapon_max(world: &World, e: Entity) -> i32 {
    crate::items::wielded_weapon(world, e)
        .map(|(_, _, dmg)| dmg.max)
        .or_else(|| world.get::<Combat>(e).map(|c| c.damage.max))
        .unwrap_or(2)
}

fn non_hostile_person(world: &World, actor: Entity, target: Entity) -> Result<(), String> {
    person_in_reach(world, actor, target)?;
    if world.get::<HostileAi>(target).is_some() {
        let (name, _) = label(world, target);
        return Err(format!("{} wants blood, not words.", capitalize(&name)));
    }
    Ok(())
}

fn spar(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    non_hostile_person(world, actor, target)?;
    let (name, _) = label(world, target);
    if opinion(world, target, actor) < -10 {
        return Err(format!("{} refuses to cross blades with you.", capitalize(&name)));
    }
    let a_floor = world.get::<Health>(actor).map_or(1, |h| (h.max / 4).max(1));
    let t_floor = world.get::<Health>(target).map_or(1, |h| (h.max / 4).max(1));
    if world.get::<Health>(actor).is_some_and(|h| h.current <= a_floor) {
        return Err("You are too hurt to spar safely.".to_string());
    }
    if world.get::<Health>(target).is_some_and(|h| h.current <= t_floor) {
        return Err(format!("{} is too winded to spar right now.", capitalize(&name)));
    }

    let a_pow = items_weapon_max(world, actor).max(1);
    let t_pow = items_weapon_max(world, target).max(1);
    let a_hit = world.resource_mut::<SimRng>().range_inclusive(1, a_pow);
    let t_hit = world.resource_mut::<SimRng>().range_inclusive(1, t_pow);
    if let Some(mut h) = world.get_mut::<Health>(target) {
        h.current = (h.current - a_hit).max(t_floor);
    }
    if let Some(mut h) = world.get_mut::<Health>(actor) {
        h.current = (h.current - t_hit).max(a_floor);
    }

    let insight = 6 + realm_order(world, target) * 4;
    if crate::cultivation::can_progress(world, actor) {
        crate::cultivation::add_progress(world, actor, insight);
    }
    if crate::cultivation::can_progress(world, target) {
        crate::cultivation::add_progress(world, target, 4);
    }
    if crate::social::has_memory(world, target) {
        crate::social::remember(world, target, actor, "sparred with me", 6, true);
    }
    push_log_seen(world, &[actor, target], format!("You exchange guarded blows with {name} and pause cleanly (+{insight} insight)."));
    say(world, target, actor, "spar");
    if world.get::<DirectPlayerControl>(actor).is_some() {
        crate::knowledge::reveal_to_player(
            world,
            target,
            crate::knowledge::KNOW_REALM_HP
                | crate::knowledge::KNOW_SKILLS_ARTS
                | crate::knowledge::KNOW_GEAR_WALLET
                | crate::knowledge::KNOW_MERIDIANS_WOUNDS,
        );
    }

    // Proud or ambitious sparring partners may claim a rivalry; warm friends bond closer.
    if let (Some(aid), Some(tid)) = (world.get::<StableId>(actor).copied(), world.get::<StableId>(target).copied()) {
        let traits = traits_of(world, target);
        let proud_or_ambitious = traits.iter().any(|t| matches!(t.id.as_str(), "proud" | "ambitious"));
        let op = opinion(world, target, actor);
        let has_rival = world
            .resource::<crate::social::SocialGraph>()
            .get(tid, aid)
            .is_some_and(|r| r.bonds.contains(&crate::social::Bond::Rival));
        if proud_or_ambitious && !has_rival && op < 30 {
            crate::social::note_names(world, &[actor, target]);
            world.resource_mut::<crate::social::SocialGraph>().bond(tid, aid, crate::social::Bond::Rival);
            push_log_seen(world, &[actor, target], format!("{} eyes your sword work and declares you a rival.", capitalize(&name)));
        }
    }
    Ok(())
}

fn train(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    non_hostile_person(world, actor, target)?;
    let (name, _) = label(world, target);
    let bonded = if let (Some(aid), Some(tid)) = (world.get::<StableId>(actor).copied(), world.get::<StableId>(target).copied()) {
        world
            .resource::<crate::social::SocialGraph>()
            .get(tid, aid)
            .is_some_and(|r| !r.bonds.is_empty())
    } else {
        false
    };
    let companion = world.get::<Companion>(target).is_some();
    if !bonded && !companion && opinion(world, target, actor) < 25 {
        return Err(format!("{} won't train closely with a stranger (needs +25 opinion or a bond).", capitalize(&name)));
    }

    let actor_order = realm_order(world, actor);
    let target_order = realm_order(world, target);
    let gain = if target_order >= actor_order {
        10 + (target_order + 1) * 5
    } else {
        8
    };
    if crate::cultivation::can_progress(world, actor) {
        crate::cultivation::add_progress(world, actor, gain);
    }
    if crate::cultivation::can_progress(world, target) {
        crate::cultivation::add_progress(world, target, 8 + actor_order * 2);
    }

    // Attempt to pass along an unknown technique the partner knows and actor qualifies for.
    let mut learned: Option<String> = None;
    let candidates: Vec<(String, String)> = {
        let reg = world.resource::<ContentRegistry>();
        let know_a = world.get::<Techniques>(actor).map(|t| t.0.clone()).unwrap_or_default();
        let know_t = world.get::<Techniques>(target).map(|t| t.0.clone()).unwrap_or_default();
        know_t
            .into_iter()
            .filter(|id| !know_a.contains(id))
            .filter(|id| {
                reg.techniques
                    .get(id)
                    .and_then(|d| d.min_realm.as_ref())
                    .and_then(|r| reg.realms.get(r))
                    .is_none_or(|r| r.order <= actor_order)
            })
            .filter_map(|id| reg.techniques.get(&id).map(|d| (id, d.name.clone())))
            .collect()
    };
    if !candidates.is_empty() && world.resource_mut::<SimRng>().chance(35) {
        let picked = world.resource_mut::<SimRng>().pick_weighted(&candidates, |_| 1).cloned();
        if let Some((tid, tname)) = picked
            && let Some(mut tech) = world.get_mut::<Techniques>(actor)
        {
            tech.0.push(tid);
            learned = Some(tname);
        }
    }

    if crate::social::has_memory(world, target) {
        crate::social::remember(world, target, actor, "trained together", 5, true);
    }
    if world.get::<DirectPlayerControl>(actor).is_some() {
        crate::knowledge::reveal_to_player(
            world,
            target,
            crate::knowledge::KNOW_REALM_HP
                | crate::knowledge::KNOW_SKILLS_ARTS
                | crate::knowledge::KNOW_ROOT_PHYSIQUE
                | crate::knowledge::KNOW_MERIDIANS_WOUNDS,
        );
    }
    say(world, target, actor, "train");
    if let Some(tname) = learned {
        push_log_seen(world, &[actor, target], format!("Training with {name} reveals the {tname} technique!"));
    } else {
        push_log_seen(world, &[actor, target], format!("You trade cultivation insights with {name} (+{gain} progress)."));
    }
    Ok(())
}

fn threaten(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    non_hostile_person(world, actor, target)?;
    crate::cultivation::add_heart_demon(world, actor, 8, -8);
    let (name, _) = label(world, target);
    let actor_power = combat_power(world, actor);
    let target_power = combat_power(world, target);
    let traits = traits_of(world, target);
    let faction = world.get::<Faction>(target).map(|f| f.0.clone()).unwrap_or_default();

    if actor_power >= target_power + 5 {
        // Surrenders a carried item if they have one.
        let taken = world.get_mut::<Inventory>(target).and_then(|mut inv| (!inv.items.is_empty()).then(|| inv.items.remove(0)));
        if let Some(item) = taken {
            if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
                inv.items.push(item);
            }
            let item_name = crate::items::display_name(world, item);
            push_log_seen(world, &[actor, target], format!("{} flinches and hands over the {item_name}.", capitalize(&name)));
        } else {
            push_log_seen(world, &[actor, target], format!("{} backs down quietly with empty pockets.", capitalize(&name)));
        }
        say(world, target, actor, "threaten_yield");
        if crate::social::has_memory(world, target) {
            crate::social::remember(world, target, actor, "extorted me", -25, true);
        }
        if world.get::<DirectPlayerControl>(actor).is_some() {
            crate::social::add_reputation(world, &faction, -8);
        }
    } else {
        say(world, target, actor, "threaten_defy");
        if crate::social::has_memory(world, target) {
            crate::social::remember(world, target, actor, "tried to intimidate me", -15, true);
        }
        if world.get::<DirectPlayerControl>(actor).is_some() {
            crate::social::add_reputation(world, &faction, -5);
        }
        let threshold = traits.iter().filter(|t| t.anger_threshold != 0).map(|t| t.anger_threshold).max().unwrap_or(-20);
        if opinion(world, target, actor) <= threshold && world.get::<NeutralAi>(target).is_some() {
            world.entity_mut(target).remove::<NeutralAi>().insert(HostileAi);
            push_log_seen(world, &[target], format!("{} refuses to be bullied and draws on you!", capitalize(&name)));
        }
    }
    Ok(())
}

fn dismiss(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    if !alive(world, target) || !adjacent(world, actor, target) {
        return Err("There's no one close enough.".to_string());
    }
    let actor_id = world.get::<StableId>(actor).map_or(0, |id| id.0);
    let is_mine = world.get::<Companion>(target).is_some_and(|c| c.leader == actor_id);
    if !is_mine {
        let (name, _) = label(world, target);
        return Err(format!("{} isn't travelling under your banner.", capitalize(&name)));
    }
    let home = *world.get::<GridPos>(target).expect("adjacent entity has pos");
    let orig_faction = world
        .get::<CreatureKind>(target)
        .and_then(|k| world.resource::<ContentRegistry>().creatures.get(&k.0))
        .map(|d| d.faction.clone());
    let mut e = world.entity_mut(target);
    e.remove::<Companion>().insert((NeutralAi, Home(home)));
    if let Some(f) = orig_faction {
        e.insert(Faction(f));
    }
    say(world, target, actor, "dismiss");
    let (name, _) = label(world, target);
    push_log_seen(world, &[actor, target], format!("{} parts ways with you.", capitalize(&name)));
    Ok(())
}

fn propose_bond(world: &mut World, actor: Entity, target: Entity, bond: crate::social::Bond) -> Result<(), String> {
    use crate::social::Bond;
    non_hostile_person(world, actor, target)?;
    let (name, _) = label(world, target);
    let (Some(aid), Some(tid)) = (world.get::<StableId>(actor).copied(), world.get::<StableId>(target).copied()) else {
        return Err("That bond cannot be sworn.".to_string());
    };
    let op = opinion(world, target, actor);
    let a_order = realm_order(world, actor);
    let t_order = realm_order(world, target);
    let hostile_bond = world
        .resource::<crate::social::SocialGraph>()
        .get(tid, aid)
        .is_some_and(|r| r.bonds.contains(&Bond::Enemy) || r.bonds.contains(&Bond::Nemesis));
    if hostile_bond {
        return Err(format!("Bad blood stands between you and {name}."));
    }

    let ok = match bond {
        Bond::Friend => op >= 25,
        Bond::SwornSibling => op >= 55,
        // `actor` asks `target` to be actor's Master (`target` has higher/equal realm).
        Bond::Master => op >= 40 && t_order >= a_order,
        // `actor` asks `target` to become actor's Disciple (`actor` has higher/equal realm).
        Bond::Disciple => op >= 40 && a_order >= t_order,
        _ => false,
    };
    if !ok {
        say(world, target, actor, "oath_no");
        let hint = match bond {
            Bond::Friend => "needs +25 opinion".to_string(),
            Bond::SwornSibling => "needs +55 opinion".to_string(),
            Bond::Master => format!("needs +40 opinion and {} at least your realm", name),
            Bond::Disciple => "needs +40 opinion and your realm at least theirs".to_string(),
            _ => "not ready".to_string(),
        };
        push_log_seen(world, &[actor, target], format!("{} declines for now ({hint}).", capitalize(&name)));
        return Ok(());
    }

    crate::social::note_names(world, &[actor, target]);
    // From actor's view: `bond` (so `a -> b` gets `bond`, `b -> a` gets reciprocal).
    world.resource_mut::<crate::social::SocialGraph>().bond(aid, tid, bond);
    let (reason, bonus) = match bond {
        Bond::SwornSibling => ("swore an oath of kinship", 15),
        Bond::Master => ("accepted me as their master", 12),
        Bond::Disciple => ("took me as disciple", 12),
        _ => ("acknowledged our friendship", 8),
    };
    crate::social::remember(world, target, actor, reason, bonus, false);
    say(world, target, actor, "oath_yes");
    push_log_seen(world, &[actor, target], format!("{} and you are now bound ({}).", capitalize(&name), bond.label()));
    Ok(())
}
