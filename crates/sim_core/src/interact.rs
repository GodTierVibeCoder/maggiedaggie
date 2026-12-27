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

pub fn opinion(world: &World, holder: Entity, about: Entity) -> i32 {
    let (Some(s), Some(l)) = (world.get::<StableId>(holder), world.get::<StableId>(about)) else { return 0 };
    let now = world.resource::<crate::systems::GameTime>().ticks;
    let fade = world.resource::<ContentRegistry>().rules.memory_fade_ticks;
    let personal = world.resource::<crate::social::SocialGraph>().get(*s, *l).map_or(0, |r| r.opinion(now, fade));
    let rep = if world.get::<DirectPlayerControl>(about).is_some() {
        let faction = world.get::<Faction>(holder).map(|f| f.0.as_str()).unwrap_or_default();
        let karmic_favor = if !matches!(faction, "bandits" | "blood_saber_cult") {
            let k = world.get::<Cultivation>(about).map_or(0, |c| c.karma);
            if k >= 20 { (k / 10).clamp(0, 10) } else { 0 }
        } else {
            0
        };
        let epi_op = crate::titles_epithets::active_epithet_modifiers(world, about).opinion_delta;
        crate::social::reputation_of(world, faction) / 4 + karmic_favor + epi_op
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
        Action::BuyItem(merchant, item) => buy_item(world, actor, merchant, item),
        Action::SellItem(merchant, item) => sell_item(world, actor, merchant, item),
        Action::SwearOath(target, kind) => crate::oaths::swear_oath(world, actor, target, kind),
        Action::ImpartDao(target) => crate::oaths::impart_dao(world, actor, target),
        Action::EmbraceDevotion(target) => crate::oaths::embrace_devotion(world, actor, target),
        Action::RebukeObsession(target) => crate::oaths::rebuke_obsession(world, actor, target),
        Action::OfferIncense(tablet) => crate::oaths::offer_incense(world, actor, tablet),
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
    if world.get::<DirectPlayerControl>(actor).is_some() {
        crate::persona_stats::react_social_visage(world, actor, target);
    }
    let topic = if mood != Mood::Cold {
        crate::oaths::dialogue_bleed_topic(world, target, actor).unwrap_or("chat")
    } else {
        "chat"
    };
    say(world, target, actor, topic);
    crate::mishaps::trigger_leaky_sword_qi(world, actor, Some(target));
    if world.get::<DirectPlayerControl>(actor).is_some() {
        crate::knowledge::reveal_to_player(world, target, crate::knowledge::KNOW_TRAITS);
        crate::skills::practice(world, actor, crate::skills::SkillId::SilverTongue, 1);
        crate::tutorial::mark_talked_npc(world);
        if world.get::<CreatureKind>(target).is_some_and(|k| k.0 == "village_elder")
            && let Some(hint) = world.resource::<crate::tutorial::TutorialState>().next_hint()
        {
            let tname = capitalize(&label(world, target).0);
            let example_tip = if world.resource::<crate::tutorial::TutorialState>().academy_mode {
                format!(" ({})", world.resource::<crate::tutorial::TutorialState>().current_example_tip())
            } else {
                String::new()
            };
            push_log(world, format!("{tname} strokes their beard: \"Next on your path: {hint}.{example_tip}\""));
        }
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
    crate::nemesis::record_mistreatment(world, actor, target);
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
    let bonded_recruit = if let (Some(aid), Some(tid)) = (world.get::<StableId>(actor).copied(), world.get::<StableId>(target).copied()) {
        world.resource::<crate::social::SocialGraph>().get(tid, aid).is_some_and(|r| {
            r.bonds.iter().any(|b| matches!(b, crate::social::Bond::Master | crate::social::Bond::Disciple | crate::social::Bond::Spouse | crate::social::Bond::Partner | crate::social::Bond::SwornSibling))
        })
    } else {
        false
    };
    if !bonded_recruit && opinion(world, target, actor) < recruit_threshold(world, target) {
        say(world, target, actor, "recruit_no");
        return Ok(());
    }
    say(world, target, actor, "recruit_yes");
    let leader = world.get::<StableId>(actor).map_or(0, |id| id.0);
    let (cap, breakdown) = crate::companions::max_companion_party_cap(world, actor);
    let cur = crate::companions::active_companion_count(world, leader);
    if cur >= cap {
        return Err(format!("Party full ({cur}/{cap}: {breakdown}). Raise Presence, Sect Rank, or Realm to lead more companions."));
    }
    let faction = world.get::<Faction>(actor).cloned();
    let mut e = world.entity_mut(target);
    e.remove::<(NeutralAi, Home)>()
        .insert((Companion { leader }, crate::companions::CompanionOrder::default()));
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
    let _ = crate::dao_creation::handle_inscribed_slip_used(world, target, item);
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
                crate::cultivation::add_heart_demon(world, actor, 0, 10);
                if world.get::<DirectPlayerControl>(actor).is_some()
                    && let Some(fac) = world.get::<Faction>(target).map(|f| f.0.clone())
                {
                    crate::social::add_reputation(world, &fac, 5);
                }
            }
        }
        if opinion > 0 || rescued {
            crate::oaths::nudge_obsession(world, target, actor, if rescued { 25 } else { 12 }, false);
        }
        if world.get::<HostileAi>(target).is_none() {
            text.push_str(if rescued {
                " They swallow it in relief, you saved their life."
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
        crate::tutorial::mark_talked_npc(world);
        if world.get::<CreatureKind>(target).is_some_and(|k| k.0 == "village_elder")
            && let Some(hint) = world.resource::<crate::tutorial::TutorialState>().next_hint()
        {
            let tname = capitalize(&label(world, target).0);
            let example_tip = if world.resource::<crate::tutorial::TutorialState>().academy_mode {
                format!(" ({})", world.resource::<crate::tutorial::TutorialState>().current_example_tip())
            } else {
                String::new()
            };
            push_log(world, format!("{tname} strokes their beard: \"Next on your path: {hint}.{example_tip}\""));
        }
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

    let cur_day = world.resource::<crate::systems::GameTime>().day() as u32;
    let already_sparred = world.get::<Cultivation>(actor).is_some_and(|c| c.last_spar_day == cur_day);
    let insight = if already_sparred { 0 } else { 6 + realm_order(world, target) * 4 };
    if insight > 0 {
        if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
            cult.last_spar_day = cur_day;
        }
        if crate::cultivation::can_progress(world, actor) {
            crate::cultivation::add_progress(world, actor, insight);
        }
    }
    if crate::cultivation::can_progress(world, target) {
        crate::cultivation::add_progress(world, target, 4);
    }
    if crate::social::has_memory(world, target) {
        crate::social::remember(world, target, actor, "sparred with me", 6, true);
    }
    let note = if already_sparred {
        " (0 insight, spar again tomorrow)".to_string()
    } else {
        format!(" (+{insight} insight)")
    };
    push_log_seen(world, &[actor, target], format!("You exchange guarded blows with {name} and pause cleanly{note}."));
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
    let cur_day = world.resource::<crate::systems::GameTime>().day() as u32;
    if world.get::<Cultivation>(actor).is_some_and(|c| c.last_train_day == cur_day) {
        return Err("You must let today's teachings settle until tomorrow before training again.".to_string());
    }
    if !bonded && !companion && opinion(world, target, actor) < 25 {
        return Err(format!("{} won't train closely with a stranger (needs +25 opinion or a bond).", capitalize(&name)));
    }
    if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
        cult.last_train_day = cur_day;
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
    crate::oaths::check_threaten_oath_violation(world, actor, target);
    crate::nemesis::record_mistreatment(world, actor, target);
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

    if bond == Bond::Disciple && crate::oaths::count_personal_disciples(world, actor) >= crate::oaths::MAX_PERSONAL_DISCIPLES {
        return Err(format!("You can personally mentor at most {} inner disciples at once.", crate::oaths::MAX_PERSONAL_DISCIPLES));
    }

    let ok = match bond {
        Bond::Friend => op >= 25,
        Bond::SwornSibling => op >= 55,
        // `actor` asks `target` to be actor's Master (`target` has higher/equal realm).
        Bond::Master => op >= 40 && t_order >= a_order,
        // `actor` asks `target` to become actor's Disciple (`actor` has higher/equal realm; lower op threshold if senior).
        Bond::Disciple => (op >= 30 && a_order > t_order) || (op >= 40 && a_order >= t_order),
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

/// One buyable or sellable offer shown in a village/sect trade menu.
#[derive(Debug, Clone, PartialEq)]
pub struct TradeOfferEntry {
    pub item: Entity,
    pub name: String,
    pub price_copper: u64,
    pub weight: f32,
}

/// Complete buy/sell trade snapshot between buyer and merchant.
#[derive(Debug, Clone, PartialEq)]
pub struct TradeView {
    pub merchant_name: String,
    pub buyer_pouch: String,
    pub buyer_total_copper: u64,
    pub merchant_pouch: String,
    pub merchant_total_copper: u64,
    pub for_sale: Vec<TradeOfferEntry>,
    pub can_sell: Vec<TradeOfferEntry>,
}

/// Whether `merchant` is a peaceful resident willing to buy and sell wares.
pub fn can_trade_entities(world: &World, actor: Entity, merchant: Entity) -> bool {
    merchant != actor
        && alive(world, merchant)
        && world.get::<Persona>(merchant).is_some()
        && world.get::<NeutralAi>(merchant).is_some()
        && world.get::<HostileAi>(merchant).is_none()
        && world.get::<Companion>(merchant).is_none()
        && world.get::<crate::sect::ColonistAi>(merchant).is_none()
}

fn trade_item_base_value(world: &World, item: Entity) -> Option<u64> {
    if crate::items::currency_kind_of(world, item).is_some() {
        return None;
    }
    if let Some(sid) = world.get::<StableId>(item).map(|s| s.0)
        && world.resource::<crate::family::ClanState>().heirlooms.contains(&sid)
    {
        return None;
    }
    if let Some(inst) = world.get::<ItemInstance>(item)
        && inst.bound_to.is_some()
    {
        return None;
    }
    let def = item_def(world, item)?;
    if def.value == 0 {
        return None;
    }
    let pct = crate::items::stat_percent(world, item, None).max(25) as u64;
    let mut val = (def.value as u64 * pct + 50) / 100;
    if world.get::<ItemInstance>(item).is_some_and(|i| i.is_broken()) {
        val = (val / 2).max(1);
    }
    Some(val.max(2))
}

/// Whether `actor` can trade with `merchant`, either standing directly adjacent (`<= 1`)
/// or standing beside a `market_stall_counter` / `shop_signboard` serving that vendor (`<= 7`).
pub fn in_trade_reach(world: &World, actor: Entity, merchant: Entity) -> bool {
    if adjacent(world, actor, merchant) {
        return true;
    }
    let (Some(pa), Some(pm)) = (world.get::<GridPos>(actor).copied(), world.get::<GridPos>(merchant).copied()) else {
        return false;
    };
    if actor == merchant || pa.chebyshev(pm) > 8 {
        return false;
    }
    world.iter_entities().any(|er| {
        if let (Some(fp), Some(pf)) = (er.get::<GridPos>(), er.get::<PlacedFurniture>()) {
            !pf.concealed
                && matches!(pf.def_id.as_str(), "market_stall_counter" | "shop_signboard")
                && pa.chebyshev(*fp) <= 1
                && pm.chebyshev(*fp) <= 7
        } else {
            false
        }
    })
}

pub fn buy_price_copper(world: &World, buyer: Entity, merchant: Entity, item: Entity) -> Option<u64> {
    let base = trade_item_base_value(world, item)?;
    if let (Some(bid), Some(mid)) = (world.get::<StableId>(buyer).map(|s| s.0), world.get::<StableId>(merchant).map(|s| s.0))
        && world
            .resource::<crate::oaths::OathLedger>()
            .has_trade_pact(bid, mid, world.resource::<crate::systems::GameTime>().day() as u32)
    {
        return Some(base.max(2));
    }
    let silver = world
        .get::<crate::skills::LearnedSkills>(buyer)
        .map_or(0, |s| s.level(crate::skills::SkillId::SilverTongue)) as i64;
    let op = opinion(world, merchant, buyer).clamp(-30, 40) as i64;
    let visage_adj = crate::persona_stats::price_markup_delta(world, buyer, merchant);
    let markup = (130 - silver * 3 - op / 2 + visage_adj).clamp(88, 220) as u64;
    let mut price = (base * markup).div_ceil(100).max(2);
    let h = crate::commerce::active_haggle_discount(world, merchant);
    if h != 0 {
        price = ((price as i64 * (100 - h as i64) + 99) / 100).max(2) as u64;
    }
    if crate::ecology_phenomena::active_hexagram(world) == Some(6) {
        price = ((price * 88) / 100).max(2);
    }
    if crate::continuity::is_yin_chilled(world, buyer)
        && world
            .get::<Faction>(merchant)
            .is_some_and(|f| f.0 == "enclave_ghost_town")
    {
        price = ((price * 75) / 100).max(2);
    }
    Some(price)
}

pub fn sell_price_copper(world: &World, seller: Entity, merchant: Entity, item: Entity) -> Option<u64> {
    let base = trade_item_base_value(world, item)?;
    let inst = world.get::<ItemInstance>(item);
    let is_fence = crate::crime_justice::is_underworld_fence(world, merchant);
    if inst.is_some_and(|i| i.is_stolen()) && !is_fence {
        return None;
    }
    let mut adjusted_base = base;
    if inst.is_some_and(|i| i.is_unexposed_counterfeit()) {
        adjusted_base = (adjusted_base.saturating_mul(240)) / 100;
    } else if inst.is_some_and(|i| i.counterfeit && i.counterfeit_exposed) {
        adjusted_base = (adjusted_base / 5).max(1);
    }
    if world
        .get::<ItemKind>(item)
        .is_some_and(|k| matches!(k.0.as_str(), "bamboo_hat" | "spirit_umbrella"))
        && crate::wacky_mini::is_rain_cartel_active(world)
    {
        adjusted_base = adjusted_base.saturating_mul(3);
    }
    if let (Some(sid), Some(mid)) = (world.get::<StableId>(seller).map(|s| s.0), world.get::<StableId>(merchant).map(|s| s.0))
        && world
            .resource::<crate::oaths::OathLedger>()
            .has_trade_pact(sid, mid, world.resource::<crate::systems::GameTime>().day() as u32)
    {
        return Some(adjusted_base.max(1));
    }
    let silver = world
        .get::<crate::skills::LearnedSkills>(seller)
        .map_or(0, |s| s.level(crate::skills::SkillId::SilverTongue)) as i64;
    let op = opinion(world, merchant, seller).clamp(-30, 40) as i64;
    let offer = if inst.is_some_and(|i| i.is_stolen()) && is_fence {
        (65 + silver / 2 + op / 6).clamp(55, 82) as u64
    } else {
        (55 + silver * 3 + op / 3).clamp(35, 90) as u64
    };
    let mut offer_price = ((adjusted_base * offer) / 100).max(1).min(adjusted_base);
    let h = crate::commerce::active_haggle_discount(world, merchant);
    if h > 0 {
        offer_price = ((offer_price * (100 + (h as u64) / 2)) / 100).max(1).min(adjusted_base);
    } else if h < 0 {
        offer_price = ((offer_price * 90) / 100).max(1);
    }
    Some(offer_price)
}

pub fn trade_view_for(world: &World, buyer: Entity, merchant: Entity) -> Option<TradeView> {
    if !can_trade_entities(world, buyer, merchant) {
        return None;
    }
    let (mname, _) = label(world, merchant);
    let bw = world.get::<Wallet>(buyer).copied().unwrap_or_default();
    let mw = world.get::<Wallet>(merchant).copied().unwrap_or_default();

    let mut for_sale = Vec::new();
    if let Some(inv) = world.get::<Inventory>(merchant) {
        for &item in &inv.items {
            if let (Some(price), Some(def)) = (buy_price_copper(world, buyer, merchant, item), item_def(world, item)) {
                for_sale.push(TradeOfferEntry {
                    item,
                    name: crate::items::display_name(world, item),
                    price_copper: price,
                    weight: def.weight,
                });
            }
        }
    }

    let mut can_sell = Vec::new();
    if let Some(inv) = world.get::<Inventory>(buyer) {
        for &item in &inv.items {
            if let (Some(price), Some(def)) = (sell_price_copper(world, buyer, merchant, item), item_def(world, item)) {
                can_sell.push(TradeOfferEntry {
                    item,
                    name: crate::items::display_name(world, item),
                    price_copper: price,
                    weight: def.weight,
                });
            }
        }
    }

    Some(TradeView {
        merchant_name: mname,
        buyer_pouch: bw.short_label(),
        buyer_total_copper: bw.total_copper_value(),
        merchant_pouch: mw.short_label(),
        merchant_total_copper: mw.total_copper_value(),
        for_sale,
        can_sell,
    })
}

fn trade_person_in_reach(world: &World, actor: Entity, merchant: Entity) -> Result<(), String> {
    if !alive(world, merchant) || !in_trade_reach(world, actor, merchant) {
        return Err("Step closer to the merchant or their market stall counter.".to_string());
    }
    if world.get::<HostileAi>(merchant).is_some() {
        let (name, _) = label(world, merchant);
        return Err(format!("{} is hostile and refuses to trade.", capitalize(&name)));
    }
    if world.get::<Persona>(merchant).is_none() {
        let (name, _) = label(world, merchant);
        return Err(format!("{} cannot trade.", capitalize(&name)));
    }
    Ok(())
}

fn buy_item(world: &mut World, actor: Entity, merchant: Entity, item: Entity) -> Result<(), String> {
    trade_person_in_reach(world, actor, merchant)?;
    let (mname, _) = label(world, merchant);
    if !can_trade_entities(world, actor, merchant) {
        return Err(format!("{} only trades with unaffiliated visitors.", capitalize(&mname)));
    }
    if !world.get::<Inventory>(merchant).is_some_and(|inv| inv.items.contains(&item)) {
        return Err(format!("{} no longer holds that item.", capitalize(&mname)));
    }
    let def = item_def(world, item).cloned().ok_or("That cannot be bought.")?;
    let price = buy_price_copper(world, actor, merchant, item).ok_or("That item is not for sale.")?;
    let room = crate::items::effective_capacity(world, actor) - crate::items::carried_weight(world, actor);
    if room + 1e-4 < def.weight {
        return Err(format!("Your pack is too heavy for the {}.", def.name));
    }
    let have = world.get::<Wallet>(actor).map_or(0, |w| w.total_copper_value());
    let paid = world.get_mut::<Wallet>(actor).is_some_and(|mut w| w.pay_copper_value(price));
    if !paid {
        return Err(format!("Need {price}c worth of coin or spirit stones (you carry {have}c)."));
    }
    if let Some(mut mw) = world.get_mut::<Wallet>(merchant) {
        mw.receive_copper_value(price);
    }
    if let Some(mut minv) = world.get_mut::<Inventory>(merchant) {
        minv.items.retain(|&e| e != item);
    }
    if let Some(mut ainv) = world.get_mut::<Inventory>(actor) {
        ainv.items.push(item);
    }
    crate::skills::practice(world, actor, crate::skills::SkillId::SilverTongue, 1);
    if crate::social::has_memory(world, merchant) {
        crate::social::remember(world, merchant, actor, "traded fairly with me", 2, false);
    }
    let item_name = crate::items::display_name(world, item);
    push_log_seen(world, &[actor, merchant], format!("You buy the {item_name} from {mname} for {price}c."));
    Ok(())
}

fn sell_item(world: &mut World, actor: Entity, merchant: Entity, item: Entity) -> Result<(), String> {
    trade_person_in_reach(world, actor, merchant)?;
    let (mname, _) = label(world, merchant);
    if !can_trade_entities(world, actor, merchant) {
        return Err(format!("{} only trades with unaffiliated visitors.", capitalize(&mname)));
    }
    if !world.get::<Inventory>(actor).is_some_and(|inv| inv.items.contains(&item)) {
        return Err("You can only sell unequipped carried items.".to_string());
    }
    if crate::storage_stacking::item_locked(world, item) {
        return Err("That item is [LOCKED]. Unlock it before selling.".to_string());
    }
    if world.get::<ItemInstance>(item).is_some_and(|i| i.is_stolen())
        && !crate::crime_justice::is_underworld_fence(world, merchant)
    {
        return Err(format!(
            "{} refuses hot [STOLEN] goods! Find a Shadow Broker or Beggars' Sect fence, or reforge it at an anvil.",
            capitalize(&mname)
        ));
    }
    if world.get::<ItemInstance>(item).is_some_and(|i| i.is_unexposed_counterfeit()) {
        let dc = crate::crime_justice::scholar_appraisal_dc(world, merchant);
        let ins = crate::skills::effective_skill_power(crate::skills::skill_level(world, actor, crate::skills::SkillId::TalismanInscription));
        let slv = crate::skills::effective_skill_power(crate::skills::skill_level(world, actor, crate::skills::SkillId::SilverTongue));
        let app = crate::skills::effective_skill_power(crate::skills::skill_level(world, actor, crate::skills::SkillId::Appraisal)) / 2;
        let roll = world.resource_mut::<SimRng>().range_inclusive(1, 20);
        let score = ins + slv + app + roll;
        if score < dc {
            if let Some(mut inst) = world.get_mut::<ItemInstance>(item) {
                inst.counterfeit_exposed = true;
            }
            if crate::social::has_memory(world, merchant) {
                crate::social::remember(world, merchant, actor, "tried to pawn a counterfeit antique", -15, true);
            }
            return Err(format!(
                "FAKE! {} spots fresh lampblack on the forged seal ({score} vs DC {dc}), item exposed as counterfeit!",
                capitalize(&mname)
            ));
        }
        crate::cultivation::add_heart_demon(world, actor, 2, -3);
    }
    let def = item_def(world, item).cloned().ok_or("That cannot be sold.")?;
    let price = sell_price_copper(world, actor, merchant, item).ok_or("They have no interest in buying that.")?;
    let m_have = world.get::<Wallet>(merchant).map_or(0, |w| w.total_copper_value());
    if !world.get_mut::<Wallet>(merchant).is_some_and(|mut w| w.pay_copper_value(price)) {
        return Err(format!("{} only has {m_have}c left in their purse.", capitalize(&mname)));
    }
    if let Some(mut aw) = world.get_mut::<Wallet>(actor) {
        aw.receive_copper_value(price);
    }
    if let Some(exp) = world.get::<ItemInstance>(item).and_then(|i| i.mirage_expires_day) {
        let mfac = world.get::<Faction>(merchant).map_or_else(|| "emerald_market".to_string(), |f| f.0.clone());
        let iname = crate::items::display_name(world, item);
        if let Some(mut eco) = world.get_resource_mut::<crate::ecology_phenomena::EcologyPhenomenaState>() {
            eco.mirage_sand_victims.push((mfac, iname, exp));
        }
    }
    if let Some(mut ainv) = world.get_mut::<Inventory>(actor) {
        ainv.items.retain(|&e| e != item);
    }
    let room = crate::items::effective_capacity(world, merchant) - crate::items::carried_weight(world, merchant);
    if room + 1e-4 >= def.weight {
        if let Some(mut minv) = world.get_mut::<Inventory>(merchant) {
            minv.items.push(item);
        }
    } else if let Ok(ent) = world.get_entity_mut(item) {
        ent.despawn();
    }
    crate::skills::practice(world, actor, crate::skills::SkillId::SilverTongue, 1);
    if crate::social::has_memory(world, merchant) {
        crate::social::remember(world, merchant, actor, "traded fairly with me", 2, false);
    }
    let item_name = crate::items::display_name(world, item);
    push_log_seen(world, &[actor, merchant], format!("You sell the {item_name} to {mname} for {price}c."));
    Ok(())
}

/// One mood-reactive conversation topic presented inside the Dialogue Studio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogueTopicEntry {
    pub id: String,
    pub label: String,
    pub tag: String,
}

impl crate::sim::Simulation {
    /// Context- and role-aware conversation topics available with `npc`.
    pub fn dialogue_topics_for(&mut self, npc: Entity) -> Vec<DialogueTopicEntry> {
        let Some(player) = self.controlled_creature() else {
            return Vec::new();
        };
        let world = self.world();
        let kind = world.get::<CreatureKind>(npc).map(|k| k.0.as_str()).unwrap_or("");
        let dname = world.get::<DisplayName>(npc).map(|d| d.0.as_str()).unwrap_or("");
        let op = opinion(world, npc, player);
        let is_warden = dname == "Vermilion Gate Warden" || dname == "Forbidden Palace Warden";
        let is_vendor = matches!(kind, "merchant" | "herbalist" | "blacksmith" | "shadow_broker");
        let is_broker = kind == "shadow_broker";
        let npc_sid = world.get::<StableId>(npc).map_or(0, |s| s.0);
        let is_elder = matches!(kind, "sect_elder" | "village_elder" | "sect_disciple")
            || dname.contains("Monk")
            || dname.contains("Elder");
        let is_beggar = kind.contains("beggar") || dname.contains("Beggar") || dname.contains("Nine-Knots");

        let mut out = vec![
            DialogueTopicEntry { id: "greet".into(), label: "Polite Greeting & Exchange".into(), tag: "Social".into() },
            DialogueTopicEntry { id: "rumors".into(), label: "Ask about Local Rumors & Sites".into(), tag: "Lore".into() },
            DialogueTopicEntry { id: "dao_insight".into(), label: "Discuss Cultivation & the Dao".into(), tag: "Dao".into() },
            DialogueTopicEntry { id: "flatter".into(), label: "Compliment Bearing & Craft".into(), tag: "Mood".into() },
            DialogueTopicEntry { id: "local_troubles".into(), label: "Ask about Local Troubles & Work".into(), tag: "Quest".into() },
        ];
        if is_warden {
            out.push(DialogueTopicEntry {
                id: "ask_palace".into(),
                label: "Ask about the Forbidden Palace & Bridges".into(),
                tag: "Gate".into(),
            });
        }
        if is_vendor {
            out.push(DialogueTopicEntry {
                id: "stall_wares".into(),
                label: "Ask about Specialty Stock & Restock".into(),
                tag: "Trade".into(),
            });
        }
        if is_broker {
            out.push(DialogueTopicEntry {
                id: "auction_whisper".into(),
                label: "Whisper about Today's Black-Market Lots".into(),
                tag: "Auction".into(),
            });
            if crate::ecology_phenomena::is_ghost_market_open_now(world) {
                out.push(DialogueTopicEntry {
                    id: "ghost_ware_fox_mask".into(),
                    label: "Ghost Market: Buy Porcelain Fox Mask (45c)".into(),
                    tag: "Ghost".into(),
                });
                out.push(DialogueTopicEntry {
                    id: "ghost_ware_gu_jar".into(),
                    label: "Ghost Market: Buy Hundred-Venom Gu Jar (50c)".into(),
                    tag: "Ghost".into(),
                });
                out.push(DialogueTopicEntry {
                    id: "ghost_ware_venom_larva".into(),
                    label: "Ghost Market: Buy Venom Insect Larva (16c)".into(),
                    tag: "Ghost".into(),
                });
                out.push(DialogueTopicEntry {
                    id: "ghost_ware_mirage_silk".into(),
                    label: "Ghost Market: Buy Face-Changing Mirage Silk (95c)".into(),
                    tag: "Ghost".into(),
                });
                out.push(DialogueTopicEntry {
                    id: "ghost_barter_lifespan".into(),
                    label: "Weird Barter: Trade 3yr Lifespan for Ward Relic".into(),
                    tag: "Barter".into(),
                });
                out.push(DialogueTopicEntry {
                    id: "ghost_barter_merit".into(),
                    label: "Weird Barter: Trade 15 Biaoju Merit for Mirage Silk".into(),
                    tag: "Barter".into(),
                });
                out.push(DialogueTopicEntry {
                    id: "ghost_barter_shadow".into(),
                    label: "Weird Barter: Mortgage Your Shadow (+180c, 7d)".into(),
                    tag: "Barter".into(),
                });
                out.push(DialogueTopicEntry {
                    id: "ghost_barter_chalice".into(),
                    label: "Weird Barter: Buy Mirage Jade Chalice (25c)".into(),
                    tag: "Barter".into(),
                });
            }
        }
        if is_elder
            || world
                .resource::<crate::sect_politics::SectPoliticsState>()
                .examiner_factions
                .contains_key(&npc_sid)
        {
            out.push(DialogueTopicEntry {
                id: "sect_ethos".into(),
                label: "Ask about Sect Trials & Doctrine".into(),
                tag: "Sect".into(),
            });
            out.push(DialogueTopicEntry {
                id: "trial_rules".into(),
                label: "Ask about Entrance Trial Stages & Rules".into(),
                tag: "Trial".into(),
            });
        }
        if is_beggar {
            out.push(DialogueTopicEntry {
                id: "buy_gossip".into(),
                label: "Buy Underground Province Secret (10c)".into(),
                tag: "Secret".into(),
            });
        }
        if op >= 10 && world.get::<NeutralAi>(npc).is_some() {
            out.push(DialogueTopicEntry {
                id: "court_warmly".into(),
                label: "Offer Warm Courtship Remark".into(),
                tag: "Romance".into(),
            });
        }
        out
    }

    /// Execute one conversational topic with `npc_sid`, returning `(player_line, npc_reply)`.
    pub fn converse_npc_topic(&mut self, npc_sid: u64, topic_id: &str) -> Result<(String, String), String> {
        let player = self.controlled_creature().ok_or("No active protagonist.")?;
        let npc = self
            .world()
            .iter_entities()
            .find_map(|er| er.get::<StableId>().is_some_and(|s| s.0 == npc_sid).then_some(er.id()))
            .ok_or("That person is no longer here.")?;
        if !alive(self.world(), npc) {
            return Err("They can no longer answer you.".to_string());
        }
        let kind = self.world().get::<CreatureKind>(npc).map(|k| k.0.clone()).unwrap_or_default();
        let dname = self
            .world()
            .get::<DisplayName>(npc)
            .map_or_else(|| "Traveler".to_string(), |d| d.0.clone());
        let mood = mood_toward(self.world(), npc, player);
        let silver = self
            .world()
            .get::<crate::skills::LearnedSkills>(player)
            .map_or(0, |s| s.level(crate::skills::SkillId::SilverTongue));
        let cur_day = self.world().resource::<crate::systems::GameTime>().day() as u32;

        let (player_line, reply) = match topic_id {
            "greet" => {
                if adjacent(self.world(), player, npc) {
                    let _ = talk(self.world_mut(), player, npc);
                }
                let line = pick_line(self.world_mut(), npc, player, "chat").unwrap_or_else(|| match mood {
                    Mood::Warm => "Ah, welcome friend! The road treats you well today?".to_string(),
                    Mood::Cold => "Speak quickly and move along.".to_string(),
                    Mood::Neutral => "Greetings, fellow wayfarer.".to_string(),
                });
                ("I greet you politely with cupped hands.".to_string(), line)
            }
            "rumors" => {
                if mood == Mood::Cold && silver < 10 {
                    (
                        "Heard any strange rumors around the province lately?".to_string(),
                        format!("{dname} scoffs coldly: \"Why would I share news with the likes of you?\""),
                    )
                } else {
                    let rumor = self
                        .world()
                        .resource::<crate::world_sim::WorldState>()
                        .rumors
                        .last()
                        .map(|r| r.rendered.clone())
                        .or_else(|| {
                            self.world()
                                .resource::<crate::world_sim::WorldState>()
                                .sites
                                .iter()
                                .find(|s| s.discovered && matches!(s.kind, crate::world_sim::SiteKind::SecretRealm | crate::world_sim::SiteKind::BanditFortress))
                                .map(|s| format!("Travelers speak of {} [{},{}], danger and relics wait inside.", s.name, s.x, s.y))
                        })
                        .unwrap_or_else(|| "Old lanterns whisper of beast tides gathering near the Salt Desert.".to_string());
                    if crate::social::has_memory(self.world(), npc) {
                        crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::SilverTongue, 1);
                    }
                    ("Have any rumors reached your ears of late?".to_string(), rumor)
                }
            }
            "dao_insight" => {
                let realm_id = self
                    .world()
                    .get::<Cultivation>(npc)
                    .map(|c| c.realm.clone())
                    .unwrap_or_else(|| "mortal".to_string());
                let realm_name = self
                    .content()
                    .realms
                    .get(&realm_id)
                    .map_or_else(|| realm_id.clone(), |r| r.name.clone());
                let root_name = self
                    .world()
                    .get::<SpiritRoot>(npc)
                    .and_then(|r| self.content().spirit_roots.get(&r.0).map(|d| d.name.clone()))
                    .unwrap_or_else(|| "quiet mortal vessel".to_string());
                let line = match mood {
                    Mood::Warm => {
                        crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::SilverTongue, 2);
                        format!(
                            "\"My path rests at {realm_name}, attuned to {root_name}. Temper patience before rushing a bottleneck, and remember: Feng Shui and quiet breath double every turn of cultivation.\""
                        )
                    }
                    Mood::Cold => {
                        "\"The Dao is not lectured to strangers who wear cold intent.\"".to_string()
                    }
                    Mood::Neutral => {
                        format!("\"I walk {realm_name} with a {root_name}. Even three breaths of steady Qi outweigh reckless force.\"")
                    }
                };
                ("Care to exchange insights on cultivation and the Dao?".to_string(), line)
            }
            "flatter" => {
                let presence = self
                    .world()
                    .get::<crate::persona_stats::PersonaStats>(player)
                    .map_or(50, |ps| ps.presence);
                let ok = silver >= 5 || presence >= 50 || mood != Mood::Cold;
                let line = if ok {
                    if crate::social::has_memory(self.world(), npc) {
                        crate::social::remember(self.world_mut(), npc, player, "paid me a gracious compliment", 4, true);
                    }
                    crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::SilverTongue, 1);
                    if let Some(mut cs) = self.world_mut().get_resource_mut::<crate::commerce::CommerceState>()
                        && let Some(h) = cs.haggles.get_mut(&npc_sid)
                        && h.day == cur_day
                    {
                        h.patience = (h.patience + 10).min(100);
                    }
                    format!("{dname}'s expression softens noticeably (+4 opinion): \"Sharp eyes and courteous words, you speak well!\"")
                } else {
                    format!("{dname} arches a brow: \"Honeyed words won't buy favor here.\"")
                };
                ("Your craft and bearing command respect across the prefecture.".to_string(), line)
            }
            "ask_palace" => (
                "What lies past the inner moat toward the Forbidden Palace?".to_string(),
                "\"Beyond the Vermilion avenue wait the Golden Moat and three White-Jade Bridges. Inner Palace admission demands +35 Imperial Court Rep, +60 Fame, Court Rank, or a 60c audience tribute, and beware the Dragon Mirror if your karma runs dark.\"".to_string(),
            ),
            "stall_wares" => {
                let days = self.restock_days_remaining(npc_sid);
                let count = self.world().get::<Inventory>(npc).map_or(0, |iv| iv.items.len());
                let role_note = match kind.as_str() {
                    "herbalist" => "healing salves, blood ginseng, spirit seeds, and meridian pills",
                    "blacksmith" => "spirit-iron blades, whetstones, prosthetics, and sealing chains",
                    "shadow_broker" => "contraband talismans, sealing flags, and evening auction lots",
                    _ => "rations, spirit stones, pouches, and rustic breathing manuals",
                };
                (
                    "What wares do you keep stocked, and when do fresh shipments arrive?".to_string(),
                    format!("\"Today I carry {count} stocked lot(s), mostly {role_note}. Next caravan restock arrives in {days} day(s).\""),
                )
            }
            "auction_whisper" => {
                let active_lots = self
                    .world()
                    .get_resource::<crate::commerce::CommerceState>()
                    .and_then(|cs| cs.auction.as_ref())
                    .map_or(0, |a| a.lots.len());
                (
                    "Any prized lots slipping behind the velvet curtain today?".to_string(),
                    if active_lots > 0 {
                        format!("\"Today's slate holds {active_lots} rare lot(s). Bring deep coin or terrifying Weiya if you want rivals to fold.\"")
                    } else {
                        "\"Tap the Auction chip to pull back the curtain, fresh sealed lots await!\"".to_string()
                    },
                )
            }
            "ghost_ware_fox_mask" => (
                "Slide me a porcelain fox mask under the ghost lanterns.".to_string(),
                self.studio_buy_ghost_market_ware("fox_mask")?,
            ),
            "ghost_ware_gu_jar" => (
                "I want one of your hundred-venom Gu jars.".to_string(),
                self.studio_buy_ghost_market_ware("gu_jar")?,
            ),
            "ghost_ware_venom_larva" => (
                "Toss over a live venom insect larva.".to_string(),
                self.studio_buy_ghost_market_ware("venom_larva")?,
            ),
            "ghost_ware_mirage_silk" => (
                "Show me the face-changing mirage silk.".to_string(),
                self.studio_buy_ghost_market_ware("mirage_silk")?,
            ),
            "ghost_barter_lifespan" => (
                "Take three winters of my lifespan for a ward relic.".to_string(),
                self.ghost_market_weird_barter("lifespan_relic")?,
            ),
            "ghost_barter_merit" => (
                "I will sign over fifteen Biaoju tally merits for mirage silk.".to_string(),
                self.ghost_market_weird_barter("biaoju_merit_mask")?,
            ),
            "ghost_barter_shadow" => (
                "Hold my shadow in escrow for seven nights.".to_string(),
                self.ghost_market_weird_barter("mortgage_shadow")?,
            ),
            "ghost_barter_chalice" => (
                "Sell me a mirage-forged jade chalice before sunrise.".to_string(),
                self.ghost_market_weird_barter("mirage_chalice")?,
            ),
            "sect_ethos" => (
                "How do the sects test outsiders seeking initiation?".to_string(),
                "\"Orthodox Azure Cloud tests the Dao-Heart before the Jasper Mirror across 3 Gates. Black Wind throws applicants into a blood-pit. Golden Bell Monastery binds Ring-Scar Precepts, while Beggars' Sect tries your humor with a Broken Bowl.\"".to_string(),
            ),
            "trial_rules" => {
                let fac = self
                    .world()
                    .resource::<crate::sect_politics::SectPoliticsState>()
                    .examiner_factions
                    .get(&npc_sid)
                    .cloned()
                    .unwrap_or_else(|| "azure_cloud_sect".to_string());
                let trad = crate::sect_trials::tradition_for_faction(self.world(), &fac);
                let (karma, demon) = self
                    .world()
                    .get::<Cultivation>(player)
                    .map_or((0, 0), |c| (c.karma, c.heart_demon));
                let warn = if trad == crate::sect_trials::SectTrialTradition::Orthodox && (karma < -15 || demon >= 45) {
                    format!(" WARNING: Your dark Dao-heart (Karma {karma}, Heart Demon {demon}) will trip the Mirror, choose 'Begin (Conceal Evil Heart)'!")
                } else {
                    String::new()
                };
                let body = match trad {
                    crate::sect_trials::SectTrialTradition::Orthodox => {
                        "\"Stage 1: Jasper Heart-Mirror. Stage 2: Five-Phase Resonance Pillar (Qi or Ti Xiu force!). Stage 3: Non-lethal 1v1 spar against a Senior Disciple. Excel at both Pillar & Spar for direct Inner Disciple rank!\""
                    }
                    crate::sect_trials::SectTrialTradition::Demonic => {
                        "\"Enter the sunken Blood-Pit and down both Initiates, decide the rival's fate, and bring me the Blood-Pit Iron Tally. Knockdowns haul you out at 1 HP, heal and re-enter!\""
                    }
                    crate::sect_trials::SectTrialTradition::Monastic => {
                        "\"Cleanse at the Lotus Basin & strike the Bronze Bell, clear the wooden-staff Arhat spar, then kneel through 3 unbroken Nine-Incense vows beside the brazier.\""
                    }
                    crate::sect_trials::SectTrialTradition::Beggars => {
                        "\"Carry the Cracked Bowl and beg from 2 passersby, eavesdrop on one crowd secret, then trade blows in a 1v1 Three-Stick street bout!\""
                    }
                    crate::sect_trials::SectTrialTradition::SweeperChores => {
                        "\"Pay 35c tribute and sweep 3 courtyard step debris piles spotless.\""
                    }
                };
                (
                    "What exactly are the stages of your Entrance Trial?".to_string(),
                    format!("{body}{warn}"),
                )
            }
            "buy_gossip" => {
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(10));
                if !paid {
                    (
                        "Here's ten copper, spill a real secret.".to_string(),
                        "\"Ten copper first, friend! Even a ragged bowl doesn't ring on air.\"".to_string(),
                    )
                } else {
                    if let Some(mut nw) = self.world_mut().get_mut::<Wallet>(npc) {
                        nw.receive_copper_value(10);
                    }
                    let secret = self
                        .world()
                        .resource::<crate::world_sim::WorldState>()
                        .npcs
                        .iter()
                        .find(|n| n.alive)
                        .map(|n| format!("\"{} of {} quietly travels near site #{}, watch their moods carefully.\"", n.name, n.faction, n.site_id))
                        .unwrap_or_else(|| "\"A hidden cellar trapdoor sits beneath the wealthiest manor in this town!\"".to_string());
                    ("Here's ten copper, spill a real secret.".to_string(), secret)
                }
            }
            "court_warmly" => {
                if adjacent(self.world(), player, npc) {
                    self.submit(Action::Court(npc));
                    let _ = self.advance_until_input();
                }
                let latest = self
                    .log()
                    .entries()
                    .last()
                    .map_or_else(|| "They flush slightly and look away.".to_string(), |e| e.text.clone());
                ("Perhaps we might walk beneath the lanterns once duties quiet.".to_string(), latest)
            }
            "local_troubles" => {
                let fac = self
                    .world()
                    .get::<Faction>(npc)
                    .map_or_else(|| "willow_ford".to_string(), |f| f.0.clone());
                let reply = self.post_npc_trouble_commission(npc_sid, &dname, &fac)?;
                ("Any local troubles or errands a capable cultivator could handle?".to_string(), reply)
            }
            _ => return Err(format!("Unknown dialogue topic '{topic_id}'.")),
        };

        if matches!(topic_id, "rumors" | "buy_gossip") {
            crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_TIANJI_MASK_OR_RUMOR);
            let _ = self.seed_local_atlas_rumors(&format!("{dname} (Gossip)"));
        }
        push_log(self.world_mut(), format!("{dname}: {reply}"));
        Ok((player_line, reply))
    }
}
