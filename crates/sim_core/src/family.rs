//! M3 Romance, Marriage, Children, Aging, Lifespan, Clan & Lineage Succession.

use crate::components::*;
use crate::content::{ContentRegistry, PortraitSlot, SexFilter};
use crate::dungeon::Dungeon;
use crate::events::{EventQueue, SimEvent};
use crate::grid::GridPos;
use crate::rng::SimRng;
use crate::social::{Bond, SocialGraph, has_memory, note_names, remember};
use crate::systems::{CurrentActor, GameTime, TICKS_PER_DAY, TurnOutcome, capitalize, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// An entry in the clan's ancestral hall.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AncestorEntry {
    pub id: u64,
    pub name: String,
    pub realm: String,
    pub age: u32,
    pub cause: String,
    #[serde(default)]
    pub epithet: String,
}

/// Family/clan state preserved across generations and succession.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClanState {
    pub name: String,
    pub reputation: i32,
    pub generation: u32,
    pub heirlooms: BTreeSet<u64>,
    pub ancestors: Vec<AncestorEntry>,
}

impl Default for ClanState {
    fn default() -> Self {
        Self {
            name: String::new(),
            reputation: 0,
            generation: 1,
            heirlooms: BTreeSet::new(),
            ancestors: Vec::new(),
        }
    }
}

/// Summary of the family tree, heirlooms, and eligible successors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FamilyMemberView {
    pub id: u64,
    pub name: String,
    pub bond: String,
    pub age: Option<u32>,
    pub stage: String,
    pub alive: bool,
    pub can_succeed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FamilyTreeView {
    pub clan_name: String,
    pub generation: u32,
    pub clan_reputation: i32,
    pub members: Vec<FamilyMemberView>,
    pub heirlooms: Vec<String>,
    pub ancestors: Vec<AncestorEntry>,
}

pub fn lifespan_of(world: &World, e: Entity) -> Option<u32> {
    let cult = world.get::<Cultivation>(e)?;
    let reg = world.resource::<ContentRegistry>();
    let base = reg.realms.get(&cult.realm).map(|r| r.lifespan)?;
    let bonus: u32 = world
        .get::<InnatePhysiques>(e)
        .map(|p| p.0.iter().filter_map(|id| reg.physiques.get(id)).map(|d| d.lifespan_bonus).sum())
        .unwrap_or(0);
    let body_floor = crate::ascension_paths::body_path_lifespan_floor(world, e);
    Some(base.saturating_add(bonus).max(body_floor))
}

fn adjacent(world: &World, a: Entity, b: Entity) -> bool {
    match (world.get::<GridPos>(a), world.get::<GridPos>(b)) {
        (Some(pa), Some(pb)) => a != b && pa.chebyshev(*pb) <= 1,
        _ => false,
    }
}

fn alive(world: &World, e: Entity) -> bool {
    world.get_entity(e).is_ok() && world.get::<Dead>(e).is_none()
}

fn sex_matches(filter: SexFilter, sex: Sex) -> bool {
    match filter {
        SexFilter::Any => true,
        SexFilter::Male => sex == Sex::Male,
        SexFilter::Female => sex == Sex::Female,
    }
}

fn opinion(world: &World, holder: Entity, about: Entity) -> i32 {
    let (Some(s), Some(l)) = (world.get::<StableId>(holder), world.get::<StableId>(about)) else { return 0 };
    let now = world.resource::<GameTime>().ticks;
    let fade = world.resource::<ContentRegistry>().rules.memory_fade_ticks;
    world.resource::<SocialGraph>().get(*s, *l).map_or(0, |r| r.opinion(now, fade))
}

fn bonds_between(world: &World, a: Entity, b: Entity) -> BTreeSet<Bond> {
    let (Some(sa), Some(sb)) = (world.get::<StableId>(a), world.get::<StableId>(b)) else {
        return BTreeSet::new();
    };
    world.resource::<SocialGraph>().get(*sa, *sb).map_or_else(BTreeSet::new, |r| r.bonds.clone())
}

/// Check romance compatibility between `actor` and `target` and return an affinity score.
pub fn compatibility(world: &World, actor: Entity, target: Entity) -> Result<i32, String> {
    let (Some(pa), Some(pt)) = (world.get::<Persona>(actor), world.get::<Persona>(target)) else {
        return Err("Only people can share romance.".to_string());
    };
    let (name, _) = label(world, target);
    if pa.age < 16 || pt.age < 16 {
        return Err(format!("{} is too young for courtship.", capitalize(&name)));
    }
    let ra = world.get::<RomancePref>(actor).copied().unwrap_or_default();
    let rt = world.get::<RomancePref>(target).copied().unwrap_or_default();
    if !ra.enabled {
        return Err("You have turned romance off in your preferences.".to_string());
    }
    if !rt.enabled || !sex_matches(ra.target, pt.sex) || !sex_matches(rt.target, pa.sex) {
        return Err(format!("{} is not interested.", capitalize(&name)));
    }
    let bonds = bonds_between(world, actor, target);
    if bonds.contains(&Bond::Parent) || bonds.contains(&Bond::Child) || bonds.contains(&Bond::Sibling) {
        return Err(format!("{} is close family.", capitalize(&name)));
    }
    if bonds.contains(&Bond::Enemy) || bonds.contains(&Bond::Nemesis) || world.get::<HostileAi>(target).is_some() {
        return Err(format!("{} wants nothing to do with your heart.", capitalize(&name)));
    }

    // Score from shared/conflicting personality traits and age gap.
    let ta: BTreeSet<&str> = world.get::<PersonalityTraits>(actor).map(|t| t.0.iter().map(String::as_str).collect()).unwrap_or_default();
    let tt: BTreeSet<&str> = world.get::<PersonalityTraits>(target).map(|t| t.0.iter().map(String::as_str).collect()).unwrap_or_default();
    let shared = ta.intersection(&tt).count() as i32;
    let reg = world.resource::<ContentRegistry>();
    let conflicts = ta
        .iter()
        .filter(|id| {
            reg.traits
                .get(**id)
                .is_some_and(|d| d.excludes.iter().any(|ex| tt.contains(ex.as_str())))
        })
        .count() as i32;
    let age_diff = pa.age.abs_diff(pt.age) as i32;
    let age_bonus = if age_diff <= 8 { 10 } else if age_diff <= 20 { 0 } else { -10 };
    Ok(15 + shared * 15 - conflicts * 20 + age_bonus)
}

fn say_topic(world: &mut World, speaker: Entity, listener: Entity, topic: &str) {
    let lines: Vec<String> = {
        let reg = world.resource::<ContentRegistry>();
        let kind = world.get::<CreatureKind>(speaker).map(|k| k.0.clone()).unwrap_or_default();
        reg.dialogue
            .values()
            .filter(|d| d.topic == topic && (d.speakers.is_empty() || d.speakers.contains(&kind)))
            .flat_map(|d| d.lines.iter().cloned())
            .collect()
    };
    let line = world
        .resource_mut::<SimRng>()
        .pick_weighted(&lines, |_| 1)
        .cloned()
        .unwrap_or_else(|| "...".to_string());
    let name = |e: Entity| world.get::<DisplayName>(e).map(|n| n.0.clone()).unwrap_or_default();
    let dungeon = world.resource::<Dungeon>();
    let village = dungeon.zone_names.first().cloned().unwrap_or_else(|| "this place".to_string());
    let realm = dungeon.zone_names.last().cloned().unwrap_or_else(|| "the secret realm".to_string());
    let text = line
        .replace("{player}", &name(listener))
        .replace("{name}", &name(speaker))
        .replace("{village}", &village)
        .replace("{realm}", &realm);
    let (sname, _) = label(world, speaker);
    push_log_seen(world, &[speaker, listener], format!("{}: \"{text}\"", capitalize(&sname)));
}

/// System: resolve family, romance, seclusion & heirloom intents.
pub fn resolve_family_intent(world: &mut World) {
    let Some(actor) = world.resource::<CurrentActor>().0 else { return };
    let Some(action) = world.get::<Intent>(actor).and_then(|i| i.0) else { return };
    if !action.is_family_action() {
        return;
    }
    if let Some(mut intent) = world.get_mut::<Intent>(actor) {
        intent.0 = None;
    }
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    let result = match action {
        Action::Court(target) => court(world, actor, target),
        Action::Confess(target) => confess(world, actor, target),
        Action::Marry(target) => marry(world, actor, target),
        Action::HaveChild(target) => have_child(world, actor, target),
        Action::Seclude(years) => seclude(world, actor, years),
        Action::ToggleHeirloom(item) => toggle_heirloom(world, actor, item),
        Action::SucceedAs(heir_id) => {
            if is_player {
                push_log(world, format!("Succession requested for heir #{heir_id}."));
            }
            Ok(())
        }
        _ => unreachable!("filtered by is_family_action"),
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

fn validate_romance_pair(world: &World, actor: Entity, target: Entity) -> Result<i32, String> {
    if !alive(world, target) || !adjacent(world, actor, target) {
        return Err("There's no one close enough.".to_string());
    }
    compatibility(world, actor, target)
}

fn court(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    let score = validate_romance_pair(world, actor, target)?;
    crate::oaths::check_romance_oath_violation(world, actor, target);
    let (name, _) = label(world, target);
    let gain = if score >= 25 { 18 } else { 12 };
    if has_memory(world, target) {
        remember(world, target, actor, "courted me gently", gain, true);
    }
    crate::oaths::nudge_obsession(world, target, actor, 15, false);
    let topic = crate::oaths::dialogue_bleed_topic(world, target, actor).unwrap_or("court");
    say_topic(world, target, actor, topic);
    push_log_seen(world, &[actor, target], format!("You share quiet poetry and warm words with {name}."));

    // Jealousy: any nearby partner or spouse of either party resents the flirtation.
    trigger_jealousy(world, actor, target);
    Ok(())
}

fn trigger_jealousy(world: &mut World, actor: Entity, target: Entity) {
    let (Some(aid), Some(tid), Some(apos)) = (
        world.get::<StableId>(actor).copied(),
        world.get::<StableId>(target).copied(),
        world.get::<GridPos>(actor).copied(),
    ) else {
        return;
    };
    let candidates: Vec<(Entity, StableId, GridPos)> = {
        let mut q = world.query_filtered::<(Entity, &StableId, &GridPos), Without<Dead>>();
        q.iter(world).map(|(e, sid, pos)| (e, *sid, *pos)).collect()
    };
    let jealous: Vec<(Entity, Entity)> = {
        let graph = world.resource::<SocialGraph>();
        let mut out = Vec::new();
        for (e, sid, pos) in candidates {
            if e == actor || e == target || pos.chebyshev(apos) > 8 {
                continue;
            }
            let of_actor = graph
                .get(sid, aid)
                .is_some_and(|r| r.bonds.contains(&Bond::Partner) || r.bonds.contains(&Bond::Spouse));
            let of_target = graph
                .get(sid, tid)
                .is_some_and(|r| r.bonds.contains(&Bond::Partner) || r.bonds.contains(&Bond::Spouse));
            if of_actor {
                out.push((e, target));
            } else if of_target {
                out.push((e, actor));
            }
        }
        out
    };
    for (watcher, rival) in jealous {
        remember(world, watcher, actor, "courted another before me", -25, false);
        let (w_id, r_id) = (world.get::<StableId>(watcher).copied(), world.get::<StableId>(rival).copied());
        if let (Some(wid), Some(rid)) = (w_id, r_id) {
            note_names(world, &[watcher, rival]);
            world.resource_mut::<SocialGraph>().bond(wid, rid, Bond::Rival);
        }
        let (wname, _) = label(world, watcher);
        push_log_seen(world, &[watcher], format!("{} watches with bitter jealousy!", capitalize(&wname)));
    }
    crate::oaths::handle_jealousy_obsession(world, actor, target);
}

fn confess(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    validate_romance_pair(world, actor, target)?;
    crate::oaths::check_romance_oath_violation(world, actor, target);
    let (name, _) = label(world, target);
    let op = opinion(world, target, actor);
    let bonds = bonds_between(world, actor, target);
    if bonds.contains(&Bond::Spouse) || bonds.contains(&Bond::Partner) {
        return Err(format!("You and {name} have already pledged your hearts."));
    }
    if op < 45 {
        say_topic(world, target, actor, "confess_no");
        push_log_seen(world, &[actor, target], format!("{} isn't ready for such a vow yet (needs +45 opinion).", capitalize(&name)));
        return Ok(());
    }
    let (Some(aid), Some(tid)) = (world.get::<StableId>(actor).copied(), world.get::<StableId>(target).copied()) else {
        return Err("Cannot bind hearts without identities.".to_string());
    };
    note_names(world, &[actor, target]);
    world.resource_mut::<SocialGraph>().bond(aid, tid, Bond::Partner);
    remember(world, target, actor, "pledged affection", 15, false);
    crate::oaths::nudge_obsession(world, target, actor, 15, false);
    say_topic(world, target, actor, "confess_yes");
    push_log_seen(world, &[actor, target], format!("{} accepts your heart. You are now partners.", capitalize(&name)));
    Ok(())
}

fn marry(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    validate_romance_pair(world, actor, target)?;
    crate::oaths::check_romance_oath_violation(world, actor, target);
    if world.get::<DirectPlayerControl>(actor).is_some() {
        crate::sect_politics::record_monastic_precept_breach(world, actor, "taking a spouse");
    }
    let (name, _) = label(world, target);
    let bonds = bonds_between(world, actor, target);
    if bonds.contains(&Bond::Spouse) {
        return Err(format!("You and {name} are already married."));
    }
    let op = opinion(world, target, actor);
    if !bonds.contains(&Bond::Partner) && op < 70 {
        return Err(format!("{} needs to be your partner (or +70 opinion) to marry.", capitalize(&name)));
    }
    let (Some(aid), Some(tid)) = (world.get::<StableId>(actor).copied(), world.get::<StableId>(target).copied()) else {
        return Err("Cannot register marriage.".to_string());
    };
    note_names(world, &[actor, target]);
    {
        let mut graph = world.resource_mut::<SocialGraph>();
        graph.break_bond(aid, tid, Bond::Partner);
        graph.bond(aid, tid, Bond::Spouse);
    }
    remember(world, target, actor, "wed for life", 25, false);
    crate::oaths::nudge_obsession(world, target, actor, 20, false);

    // Establish clan name from protagonist surname if unnamed.
    {
        let actor_name = world.get::<DisplayName>(actor).map(|n| n.0.clone()).unwrap_or_default();
        let mut clan = world.resource_mut::<ClanState>();
        if clan.name.is_empty() {
            let surname = actor_name.split_whitespace().next().unwrap_or("Wandering");
            clan.name = format!("{surname} Clan");
        }
        clan.reputation += 10;
    }

    // Unlock Twin Lotus Harmony dual-cultivation technique if defined in content.
    if world.resource::<ContentRegistry>().techniques.contains_key("dual_harmony") {
        for who in [actor, target] {
            if let Some(mut tech) = world.get_mut::<Techniques>(who)
                && !tech.0.iter().any(|t| t == "dual_harmony")
            {
                tech.0.push("dual_harmony".to_string());
            }
        }
    }

    say_topic(world, target, actor, "marry");
    push_log_seen(
        world,
        &[actor, target],
        format!("You and {name} bow to heaven and earth as spouses! (Dual cultivation & Twin Lotus Harmony unlocked.)"),
    );
    Ok(())
}

/// True if an adjacent living spouse or partner stands nearby during meditation.
pub(crate) fn has_dual_cultivation_partner(world: &mut World, actor: Entity) -> bool {
    let (Some(pos), Some(aid)) = (world.get::<GridPos>(actor).copied(), world.get::<StableId>(actor).copied()) else {
        return false;
    };
    let neighbors: Vec<StableId> = world
        .query_filtered::<(Entity, &StableId, &GridPos), Without<Dead>>()
        .iter(world)
        .filter(|(e, _, p)| *e != actor && pos.chebyshev(**p) <= 1)
        .map(|(_, sid, _)| *sid)
        .collect();
    let graph = world.resource::<SocialGraph>();
    neighbors.into_iter().any(|sid| {
        graph
            .get(aid, sid)
            .is_some_and(|r| r.bonds.contains(&Bond::Spouse) || r.bonds.contains(&Bond::Partner))
    })
}

fn have_child(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    if !alive(world, target) || !adjacent(world, actor, target) {
        return Err("Your spouse must be beside you.".to_string());
    }
    let bonds = bonds_between(world, actor, target);
    if !bonds.contains(&Bond::Spouse) {
        let (name, _) = label(world, target);
        return Err(format!("You and {name} are not wed."));
    }
    let apos = *world.get::<GridPos>(actor).expect("adjacent");
    let map = world.resource::<crate::grid::TileMap>().clone();
    let occupied: BTreeSet<GridPos> = world
        .query_filtered::<&GridPos, (With<BlocksMovement>, Without<Dead>)>()
        .iter(world)
        .copied()
        .collect();
    let spawn_pos = crate::grid::Direction::ALL
        .into_iter()
        .map(|d| apos.step(d))
        .find(|p| map.is_walkable(*p) && !occupied.contains(p))
        .unwrap_or(apos);

    let child = spawn_child(world, actor, target, spawn_pos)?;
    let child_name = world.get::<DisplayName>(child).map(|n| n.0.clone()).unwrap_or_default();
    push_log_seen(
        world,
        &[actor, target, child],
        format!("{child_name} is born to your clan!"),
    );
    Ok(())
}

/// Spawn a child inheriting portrait parts/colors, spirit root, traits, family bonds, and clan feuds.
pub fn spawn_child(world: &mut World, parent_a: Entity, parent_b: Entity, pos: GridPos) -> Result<Entity, String> {
    let reg = world.resource::<ContentRegistry>().clone();
    let def = reg
        .creatures
        .get("villager")
        .or_else(|| reg.creatures.get("wanderer"))
        .ok_or("missing villager definition")?
        .clone();

    let id = {
        let mut next = world.resource_mut::<crate::sim::NextStableId>();
        next.0 += 1;
        StableId(next.0)
    };

    let sex = if world.resource_mut::<SimRng>().chance(50) { Sex::Male } else { Sex::Female };
    let persona = Persona { sex, age: 1 };

    let surname = world
        .get::<DisplayName>(parent_a)
        .and_then(|n| n.0.split_whitespace().next())
        .unwrap_or("Lin")
        .to_string();
    let given = {
        let pool = reg.name_pools.get("jianghu_person");
        let full = pool.map_or_else(|| "Junior".to_string(), |p| crate::names::generate(p, &mut world.resource_mut::<crate::names::NameRng>().0));
        full.split_whitespace().last().unwrap_or("Yu").to_string()
    };
    let full_name = format!("{surname} {given}");

    // Inherit portrait layers & skin/hair/eye colors from parents (keeping clothing fresh).
    let pa = world.get::<Portrait>(parent_a).cloned();
    let pb = world.get::<Portrait>(parent_b).cloned();
    let portrait = {
        let mut parts = Vec::new();
        for slot in PortraitSlot::GENERATED {
            let candidate_a = pa.as_ref().and_then(|p| p.parts.iter().find(|pid| reg.portrait_parts.get(*pid).is_some_and(|d| d.slot == slot)));
            let candidate_b = pb.as_ref().and_then(|p| p.parts.iter().find(|pid| reg.portrait_parts.get(*pid).is_some_and(|d| d.slot == slot)));
            let pick_a = world.resource_mut::<SimRng>().chance(50);
            let chosen = if pick_a { candidate_a.or(candidate_b) } else { candidate_b.or(candidate_a) };
            let suits_sex = chosen.and_then(|pid| reg.portrait_parts.get(pid)).is_some_and(|d| sex_matches(d.sex, sex));
            if suits_sex {
                parts.push(chosen.expect("checked").clone());
            } else {
                let options: Vec<_> = reg
                    .portrait_parts
                    .values()
                    .filter(|p| p.slot == slot && sex_matches(p.sex, sex) && persona.age >= p.min_age && p.weight > 0)
                    .collect();
                if let Some(p) = world.resource_mut::<SimRng>().pick_weighted(&options, |p| p.weight) {
                    parts.push(p.id.clone());
                }
            }
        }
        let mut rng = world.resource_mut::<SimRng>();
        let style = reg.portrait_style.as_ref();
        let cloth_n = style.map_or(1, |s| s.cloth_colors.len().max(1)) as u32;
        let mut pick_parent = |a_val: Option<u8>, b_val: Option<u8>| -> u8 {
            match (a_val, b_val) {
                (Some(x), Some(y)) => if rng.chance(50) { x } else { y },
                (Some(x), None) | (None, Some(x)) => x,
                (None, None) => 0,
            }
        };
        let skin = pick_parent(pa.as_ref().map(|p| p.skin), pb.as_ref().map(|p| p.skin));
        let hair = pick_parent(pa.as_ref().map(|p| p.hair), pb.as_ref().map(|p| p.hair));
        let eyes = pick_parent(pa.as_ref().map(|p| p.eyes), pb.as_ref().map(|p| p.eyes));
        drop(pick_parent);
        let eyes_right = match (pa.as_ref().and_then(|p| p.eyes_right), pb.as_ref().and_then(|p| p.eyes_right)) {
            (Some(x), Some(y)) => Some(if rng.chance(50) { x } else { y }),
            (Some(x), None) | (None, Some(x)) => if rng.chance(50) { Some(x) } else { None },
            (None, None) => None,
        };
        Portrait {
            parts,
            skin,
            hair,
            hair_sub: Some(hair),
            eyes,
            eyes_right,
            cloth: rng.below(cloth_n) as u8,
            ..Default::default()
        }
    };

    // Inherit traits from parents (without creating conflicting traits).
    let mut chosen_traits: Vec<String> = Vec::new();
    let pool_traits: Vec<String> = world
        .get::<PersonalityTraits>(parent_a)
        .map(|t| t.0.clone())
        .into_iter()
        .chain(world.get::<PersonalityTraits>(parent_b).map(|t| t.0.clone()))
        .flatten()
        .collect();
    if let Some(t) = pool_traits.first() {
        chosen_traits.push(t.clone());
    }
    if chosen_traits.len() < 2 {
        let rolled = crate::portrait::roll_traits(&reg, &mut world.resource_mut::<SimRng>(), 2);
        for t in rolled {
            if chosen_traits.len() >= 2 {
                break;
            }
            let conflicts = chosen_traits.iter().any(|c| {
                reg.traits.get(c).is_some_and(|d| d.excludes.contains(&t))
                    || reg.traits.get(&t).is_some_and(|d| d.excludes.contains(c))
            });
            if !chosen_traits.contains(&t) && !conflicts {
                chosen_traits.push(t);
            }
        }
    }

    // Inherit SpiritRoot from parents (10% chance of auspicious mutation).
    let ra = world.get::<SpiritRoot>(parent_a).map(|r| r.0.clone());
    let rb = world.get::<SpiritRoot>(parent_b).map(|r| r.0.clone());
    let root = {
        let mut rng = world.resource_mut::<SimRng>();
        if rng.chance(10) {
            crate::portrait::roll_spirit_root(&reg, &mut rng, true)
        } else if rng.chance(50) {
            ra.or(rb)
        } else {
            rb.or(ra)
        }
    };

    // Inherit heritable physiques and bloodlines from parents (50% chance each, up to 2).
    let mut inherited_physiques: Vec<String> = Vec::new();
    {
        let cand: Vec<String> = world
            .get::<InnatePhysiques>(parent_a)
            .map(|p| p.0.clone())
            .into_iter()
            .chain(world.get::<InnatePhysiques>(parent_b).map(|p| p.0.clone()))
            .flatten()
            .filter(|id| reg.physiques.get(id).is_some_and(|d| d.heritable))
            .collect();
        let mut rng = world.resource_mut::<SimRng>();
        for id in cand {
            if inherited_physiques.len() >= 2 {
                break;
            }
            if !inherited_physiques.contains(&id) && rng.chance(50) {
                inherited_physiques.push(id);
            }
        }
    }

    let body = Body {
        parts: def
            .body
            .as_ref()
            .and_then(|k| reg.body_plans.get(k))
            .map(|b| b.parts.iter().map(BodyPart::from_def).collect())
            .unwrap_or_default(),
    };
    let faction = world
        .get::<Faction>(parent_a)
        .map_or_else(|| def.faction.clone(), |f| f.0.clone());
    let leader_id = world.get::<StableId>(parent_a).map_or(0, |s| s.0);
    let world_seed = world.resource::<crate::rng::WorldSeed>().0;
    let pstats = crate::persona_stats::generate_persona_stats(
        world_seed,
        id,
        &chosen_traits,
        inherited_physiques.first().map(|s| s.as_str()),
        crate::species::PlayableSpecies::Human,
    );
    let mut e = world.spawn((
        (
            id,
            CreatureKind(def.id.clone()),
            DisplayName(full_name),
            Appearance { glyph: def.glyph, palette_index: def.palette_index.0, sprite: def.sprite.clone() },
            pos,
        ),
        (
            Energy { current: 0, speed: def.speed },
            Health { current: def.max_hp, max: def.max_hp },
            Combat { damage: def.damage, accuracy: def.accuracy, armor: def.armor },
            Faction(faction),
            Vision { radius: def.sight_radius },
        ),
        (BlocksMovement, Intent::default(), AutoTravel::default(), Viewshed::default(), ProperName),
        (body, Inventory { items: Vec::new(), capacity: def.carry_capacity }, Wallet::default(), persona, portrait),
        (PersonalityTraits(chosen_traits), RomancePref::default(), Companion { leader: leader_id }, crate::skills::LearnedSkills::default()),
    ));
    e.insert(pstats);
    if let Some(root) = root {
        e.insert(SpiritRoot(root));
    }
    e.insert(InnatePhysiques(inherited_physiques));
    if let Some(realm) = reg.lowest_realm() {
        e.insert((
            Cultivation {
                realm: realm.id.clone(),
                stage: 0,
                progress: 0,
                method: Some("rustic_breathing".to_string()).filter(|m| reg.methods.contains_key(m)),
                breakthrough_aid: 0,
                heart_demon: 0,
                karma: 0,
                golden_core_grade: None,
                pill_repeats: Default::default(),
                last_spar_day: 0,
                last_train_day: 0,
            },
            Qi { current: realm.max_qi, max: realm.max_qi },
            Techniques::default(),
            Mutations::default(),
            ThreePaths::default(),
            DaoMastery::default(),
        ));
    }
    let child = e.id();
    crate::cultivation::recompute_stats(world, child);

    // Wire family bonds (Parent/Child, Sibling) & inherit blood-feud memories.
    let pid_a = world.get::<StableId>(parent_a).copied();
    let pid_b = world.get::<StableId>(parent_b).copied();
    let tick = world.resource::<GameTime>().ticks;
    note_names(world, &[parent_a, parent_b, child]);
    {
        let mut siblings = BTreeSet::new();
        let mut grudges = Vec::new();
        {
            let graph = world.resource::<SocialGraph>();
            for pid in [pid_a, pid_b].into_iter().flatten() {
                if let Some(rels) = graph.relations.get(&pid.0) {
                    for (&other_id, r) in rels {
                        if r.bonds.contains(&Bond::Child) {
                            siblings.insert(StableId(other_id));
                        }
                        if r.bonds.contains(&Bond::Nemesis) {
                            grudges.push(StableId(other_id));
                        }
                    }
                }
            }
        }
        let mut graph = world.resource_mut::<SocialGraph>();
        for pid in [pid_a, pid_b].into_iter().flatten() {
            graph.bond(id, pid, Bond::Parent);
            graph.remember(id, pid, crate::social::Memory { tick, reason: "my parent".to_string(), opinion: 45, fades: false });
            graph.remember(pid, id, crate::social::Memory { tick, reason: "my child".to_string(), opinion: 50, fades: false });
        }
        for sib in siblings {
            if sib != id {
                graph.bond(id, sib, Bond::Sibling);
            }
        }
        for nemesis in grudges {
            graph.bond(id, nemesis, Bond::Nemesis);
            graph.remember(
                id,
                nemesis,
                crate::social::Memory { tick, reason: "blood feud of my clan".to_string(), opinion: -50, fades: false },
            );
        }
    }

    Ok(child)
}

/// Secluded cultivation / time-skip: ages people across floors, grants progress, enforces lifespan.
fn seclude(world: &mut World, actor: Entity, years: u8) -> Result<(), String> {
    let years = years.max(1) as u32;
    if let Some(hostile) = crate::cultivation::hostile_in_view(world, actor) {
        return Err(format!("You can't enter seclusion with {hostile} nearby."));
    }
    world.resource_mut::<GameTime>().ticks += years as u64 * TICKS_PER_DAY * 30;
    crate::crafts::mature_crops_on_floor(world);
    crate::world_sim::tick_world_sim(world);
    crate::immortal::tick_immortal(world);

    // Age everyone in stored dungeon floors too.
    {
        let mut d = world.resource_mut::<Dungeon>();
        for snap in &mut d.stored {
            for ent in &mut snap.entities {
                if let Some(p) = &mut ent.persona {
                    p.age = p.age.saturating_add(years);
                }
            }
        }
    }

    // Age everyone live and record anyone whose natural lifespan has run out.
    let mut expired = Vec::new();
    {
        let reg = world.resource::<ContentRegistry>().clone();
        let mut q = world.query_filtered::<(Entity, &mut Persona, Option<&Cultivation>, Option<&DisplayName>), Without<Dead>>();
        for (e, mut persona, cult, name) in q.iter_mut(world) {
            persona.age = persona.age.saturating_add(years);
            let max_age = cult.and_then(|c| reg.realms.get(&c.realm)).map_or(75, |r| r.lifespan);
            if persona.age >= max_age {
                expired.push((e, name.map_or_else(|| "someone".to_string(), |n| n.0.clone())));
            }
        }
    }

    // Grant secluded meditation progress, Dao insight, and cleanse pill toxicity.
    let per_turn = crate::cultivation::meditation_progress_rate(world, actor);
    if crate::cultivation::can_progress(world, actor) {
        let stage_req = world
            .get::<Cultivation>(actor)
            .and_then(|c| world.resource::<ContentRegistry>().realms.get(&c.realm))
            .map_or(80, |r| r.progress_per_stage);
        let gain = (per_turn.max(4) * years * 450).max(stage_req * years / 2);
        crate::cultivation::add_progress(world, actor, gain);
    }
    if let Some(mut tox) = world.get_mut::<PillToxicity>(actor) {
        tox.0 = 0;
    }
    let dao_id = {
        let reg = world.resource::<ContentRegistry>();
        world
            .get::<Cultivation>(actor)
            .and_then(|c| c.method.as_ref())
            .and_then(|m| reg.methods.get(m))
            .and_then(|m| reg.daos.values().find(|d| d.element == Some(m.element)).map(|d| d.id.clone()))
            .or_else(|| reg.daos.keys().next().cloned())
    };
    if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
        cult.heart_demon = cult.heart_demon.saturating_sub(years * 4);
    }
    let dream_lv = crate::skills::skill_level(world, actor, crate::skills::SkillId::DreamCultivation);
    let dream_pwr = crate::skills::effective_skill_power(dream_lv);
    crate::skills::practice(world, actor, crate::skills::SkillId::DreamCultivation, years * 6);
    crate::skills::grant_inspiration(world, actor, 120 + (dream_pwr as u32) * 15);
    if dream_lv >= 25 {
        let _ = crate::skills::trigger_fortuitous_encounter(
            world,
            actor,
            crate::skills::FortuitousTrigger::TabletDream,
        );
    }
    if let Some(dao) = dao_id {
        if world.get::<DaoMastery>(actor).is_none() {
            world.entity_mut(actor).insert(DaoMastery::default());
        }
        if let Some(mut dm) = world.get_mut::<DaoMastery>(actor) {
            let e = dm.daos.entry(dao).or_insert(0);
            *e = e.saturating_add(years * 6);
        }
    }
    push_log_seen(world, &[actor], format!("{years} year(s) pass in quiet seclusion."));

    for (who, name) in expired {
        if world.get::<DirectPlayerControl>(who).is_some() {
            push_log(world, "Your natural lifespan has run dry...");
        } else {
            push_log_seen(world, &[who], format!("{name} passes away peacefully of old age."));
        }
        world.resource_mut::<EventQueue>().push(SimEvent::Died { entity: who, killer: None });
    }
    Ok(())
}

fn toggle_heirloom(world: &mut World, actor: Entity, item: Entity) -> Result<(), String> {
    let carried = world.get::<Inventory>(actor).is_some_and(|i| i.items.contains(&item));
    let equipped = world.get::<Body>(actor).is_some_and(|b| b.equipped().any(|e| e == item));
    if !carried && !equipped {
        return Err("You must hold or wear an item to consecrate it as a clan heirloom.".to_string());
    }
    let Some(id) = world.get::<StableId>(item).map(|s| s.0) else {
        return Err("That cannot be an heirloom.".to_string());
    };
    let item_name = crate::items::display_name(world, item);
    let added = {
        let mut clan = world.resource_mut::<ClanState>();
        if clan.heirlooms.remove(&id) {
            false
        } else {
            clan.heirlooms.insert(id);
            true
        }
    };
    let msg = if added {
        let actor_name = crate::systems::label(world, actor).0;
        let yr = world
            .get_resource::<crate::world_sim::WorldState>()
            .map_or(1, |ws| ws.history.current_year)
            + (world.resource::<GameTime>().ticks / crate::systems::TICKS_PER_DAY / 365) as u32;
        let era = world
            .get_resource::<crate::world_sim::WorldState>()
            .map_or_else(|| "Age of Dawning Meridians".to_string(), |ws| ws.history.active_era_name().to_string());
        if let Some(mut inst) = world.get_mut::<ItemInstance>(item) {
            let h = inst.history.get_or_insert_with(|| crate::world_history::ItemHistory {
                artifact_title: Some(item_name.clone()),
                creator: actor_name.clone(),
                forged_year: yr,
                era_name: era,
                past_owners: vec![actor_name.clone()],
                notable_kills: Vec::new(),
                provenance_events: Vec::new(),
            });
            h.provenance_events.push(format!("Yr {yr}: Consecrated as a Clan Heirloom by {actor_name}."));
        }
        format!("Consecrated the {item_name} as a clan heirloom.")
    } else {
        format!("Removed heirloom mark from the {item_name}.")
    };
    push_log_seen(world, &[actor], msg);
    Ok(())
}

impl crate::sim::Simulation {
    pub fn clan(&self) -> &ClanState {
        self.world().resource::<ClanState>()
    }

    /// Cycle romance preference for the protagonist (`Any` -> `Female` -> `Male` -> `Disabled`).
    pub fn cycle_romance_pref(&mut self) -> Option<String> {
        let p = self.player()?;
        let mut pref = self.world_mut().get_mut::<RomancePref>(p)?;
        let (enabled, target, label) = match (pref.enabled, pref.target) {
            (true, SexFilter::Any) => (true, SexFilter::Female, "women"),
            (true, SexFilter::Female) => (true, SexFilter::Male, "men"),
            (true, SexFilter::Male) => (false, SexFilter::Any, "off"),
            (false, _) => (true, SexFilter::Any, "all"),
        };
        pref.enabled = enabled;
        pref.target = target;
        if let Some(log) = &mut self.replay {
            log.commands.push(crate::save::ReplayCommand::CycleRomancePref);
        }
        Some(format!("Romance preference: {label}"))
    }

    pub fn romance_pref_label(&mut self) -> &'static str {
        let Some(p) = self.player() else { return "all" };
        let Some(pref) = self.world().get::<RomancePref>(p) else { return "all" };
        match (pref.enabled, pref.target) {
            (false, _) => "off",
            (true, SexFilter::Any) => "all",
            (true, SexFilter::Female) => "women",
            (true, SexFilter::Male) => "men",
        }
    }

    /// Build the family tree & ancestral hall snapshot around the protagonist.
    pub fn family_tree_view(&mut self) -> FamilyTreeView {
        let player = self.player();
        let pid = player.and_then(|p| self.world().get::<StableId>(p).copied());
        let reg = self.content().clone();
        let clan = self.world().resource::<ClanState>().clone();
        let graph = self.world().resource::<SocialGraph>().clone();

        let mut members = Vec::new();
        if let Some(pid) = pid
            && let Some(rels) = graph.relations.get(&pid.0)
        {
            for (&other_id, r) in rels {
                let family_bond = r.bonds.iter().copied().find(|b| {
                    matches!(b, Bond::Spouse | Bond::Partner | Bond::Child | Bond::Parent | Bond::Sibling | Bond::Disciple | Bond::SwornSibling)
                });
                let Some(bond) = family_bond else { continue };
                let live = self.entity_by_id(StableId(other_id));
                let stored = if live.is_none() {
                    self.world()
                        .resource::<Dungeon>()
                        .stored
                        .iter()
                        .flat_map(|s| s.entities.iter())
                        .find(|e| e.id == other_id)
                        .cloned()
                } else {
                    None
                };
                let name = self.known_name(StableId(other_id)).unwrap_or_else(|| "someone".to_string());
                let (age, stage, alive) = if let Some(e) = live {
                    let age = self.world().get::<Persona>(e).map(|p| p.age);
                    let dead = self.world().get::<Dead>(e).is_some();
                    let stage = self
                        .world()
                        .get::<Cultivation>(e)
                        .and_then(|c| reg.realms.get(&c.realm).map(|d| d.stage_label(c.stage)))
                        .unwrap_or_else(|| "Mortal".to_string());
                    (age, stage, !dead)
                } else if let Some(ent) = stored {
                    let stage = ent
                        .cultivation
                        .as_ref()
                        .and_then(|c| reg.realms.get(&c.realm).map(|d| d.stage_label(c.stage)))
                        .unwrap_or_else(|| "Mortal".to_string());
                    (ent.persona.map(|p| p.age), stage, !ent.dead)
                } else {
                    (None, "Unknown".to_string(), false)
                };
                let can_succeed = alive && matches!(bond, Bond::Child | Bond::Spouse | Bond::Disciple | Bond::SwornSibling);
                members.push(FamilyMemberView {
                    id: other_id,
                    name,
                    bond: bond.label().to_string(),
                    age,
                    stage,
                    alive,
                    can_succeed,
                });
            }
        }
        members.sort_by_key(|m| (!m.alive, m.id));
        let heirlooms = clan
            .heirlooms
            .iter()
            .map(|id| {
                self.entity_by_id(StableId(*id))
                    .map(|e| crate::items::display_name(self.world(), e))
                    .unwrap_or_else(|| format!("Heirloom #{id}"))
            })
            .collect();
        FamilyTreeView {
            clan_name: if clan.name.is_empty() { "Unnamed Lineage".to_string() } else { clan.name },
            generation: clan.generation,
            clan_reputation: clan.reputation,
            members,
            heirlooms,
            ancestors: clan.ancestors,
        }
    }

    /// Continue the save/world as a living heir (`heir_id`). Records the old protagonist in the
    /// ancestral hall, transfers heirlooms, moves player control onto the heir, and resumes play.
    pub fn succeed_as(&mut self, heir_id: u64) -> Result<String, String> {
        // Locate heir on current floor or stored floors.
        let target_floor = if self.entity_by_id(StableId(heir_id)).is_some() {
            None
        } else {
            self.world()
                .resource::<Dungeon>()
                .stored
                .iter()
                .find(|s| s.entities.iter().any(|e| e.id == heir_id && !e.dead))
                .map(|s| s.floor)
        };

        let old_player = self.player().ok_or("No current protagonist.")?;
        let old_id = self.world().get::<StableId>(old_player).map_or(0, |s| s.0);
        let old_name = self.world().get::<DisplayName>(old_player).map_or_else(|| "Ancestor".to_string(), |n| n.0.clone());
        let old_age = self.world().get::<Persona>(old_player).map_or(0, |p| p.age);
        let old_realm = self
            .world()
            .get::<Cultivation>(old_player)
            .and_then(|c| self.content().realms.get(&c.realm))
            .map_or_else(|| "Mortal".to_string(), |r| r.name.clone());
        let old_dead = self.world().get::<Dead>(old_player).is_some();

        // Collect all heirloom items carried/equipped by old_player or on the floor.
        let heirloom_ids: Vec<u64> = self.world().resource::<ClanState>().heirlooms.iter().copied().collect();
        let mut transferred_items = Vec::new();
        for hid in heirloom_ids {
            if let Some(item_e) = self.entity_by_id(StableId(hid)) {
                let mut e = self.world_mut().entity_mut(item_e);
                e.remove::<GridPos>();
                transferred_items.push(item_e);
            }
        }
        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(old_player) {
            inv.items.retain(|x| !transferred_items.contains(x));
        }
        if let Some(mut body) = self.world_mut().get_mut::<Body>(old_player) {
            for part in &mut body.parts {
                if part.equipped.is_some_and(|x| transferred_items.contains(&x)) {
                    part.equipped = None;
                }
            }
        }

        // Remove control from old player cleanly (they pass away/retire into history).
        self.world_mut().entity_mut(old_player).remove::<DirectPlayerControl>();
        if !old_dead {
            self.world_mut().entity_mut(old_player).insert(Dead).remove::<BlocksMovement>();
        }

        // If heir is on a different stored floor, switch floors cleanly while carrying heirlooms.
        if let Some(floor) = target_floor {
            self.switch_floor_preserving(floor, &transferred_items);
        }

        let heir = self.entity_by_id(StableId(heir_id)).ok_or("Heir could not be located.")?;
        if self.world().get::<Dead>(heir).is_some() {
            return Err("That heir has already passed on.".to_string());
        }

        // Give heirlooms & DirectPlayerControl to the heir.
        {
            let world = self.world_mut();
            if let Some(mut inv) = world.get_mut::<Inventory>(heir) {
                for item in transferred_items {
                    if !inv.items.contains(&item) {
                        inv.items.push(item);
                    }
                }
            }
            if let Some(faction) = world.get::<Faction>(old_player).cloned() {
                world.entity_mut(heir).insert(faction);
            }
            world
                .entity_mut(heir)
                .remove::<(NeutralAi, Companion, Home, HostileAi)>()
                .insert(DirectPlayerControl);
            let old_epithet = crate::titles_epithets::format_title_epithet_badge(world, old_player);
            let mut clan = world.resource_mut::<ClanState>();
            clan.generation += 1;
            clan.ancestors.push(AncestorEntry {
                id: old_id,
                name: old_name.clone(),
                realm: old_realm,
                age: old_age,
                cause: if old_dead { "fallen".to_string() } else { "retired".to_string() },
                epithet: old_epithet,
            });
        }
        let h_name = self.world().get::<DisplayName>(heir).map_or_else(|| "the heir".to_string(), |n| n.0.clone());
        let gen_num = self.world().resource::<ClanState>().generation;
        self.refresh_vision();
        if let Some(log) = &mut self.replay {
            log.commands.push(crate::save::ReplayCommand::SucceedAs(heir_id));
        }
        if !self.world_state().dongfu_parcels.is_empty() {
            let note = format!("{old_name}'s Dongfu Estate(s) passed to heir {h_name} (Gen {gen_num})");
            self.world_mut()
                .resource_mut::<crate::world_sim::WorldState>()
                .ancestral_dongfu_notes
                .push(note);
        }
        // Carry over active Blood Feuds, unpaid Life Debts, and half Renown/Secret Karma to the Heir.
        let tag = format!(" (Inherited from {old_name})");
        let (feud_cnt, debt_cnt) = {
            let mut jc = self.world_mut().resource_mut::<crate::jianghu_code::JianghuCodeState>();
            jc.public_renown /= 2;
            jc.secret_karma /= 2;
            jc.unmasked_hypocrite = false;
            let mut fc = 0usize;
            for feud in &mut jc.blood_feuds {
                if !feud.resolved {
                    fc += 1;
                    if !feud.slain_kin.contains("Inherited from") {
                        feud.slain_kin.push_str(&tag);
                    }
                }
            }
            let mut dc = 0usize;
            for debt in &mut jc.life_debts {
                if !debt.repaid {
                    dc += 1;
                    if !debt.reason.contains("Inherited from") {
                        debt.reason.push_str(&tag);
                    }
                }
            }
            (fc, dc)
        };
        if feud_cnt > 0 || debt_cnt > 0 {
            push_log(
                self.world_mut(),
                format!("Heir inherits {feud_cnt} Blood Feud(s) and {debt_cnt} Life Debt(s) from {old_name}."),
            );
        }
        let cave_clue = self
            .world()
            .get_resource::<crate::legacy_arts::LegacyArtsState>()
            .and_then(|la| {
                la.inheritance_caves
                    .iter()
                    .find(|c| c.claimed_by.is_none())
                    .map(|c| format!("Ancestral Inheritance Cave awaits at {} [{},{}].", c.site_name, c.overworld_xy.0, c.overworld_xy.1))
            });
        if let Some(clue) = cave_clue {
            push_log(self.world_mut(), clue);
        }
        push_log(self.world_mut(), format!("Generation {gen_num}: you continue as {h_name}, carrying {old_name}'s legacy."));
        Ok(format!("You now walk the road as {h_name} (Generation {gen_num})."))
    }

    /// Render a `96×96` RGBA portrait for a clan member or memorial sepia-tinted ancestor tablet.
    pub fn clan_member_portrait_rgba(&self, member_id: u64, is_ancestor: bool) -> Vec<u8> {
        let Some(style) = self.content().portrait_style.as_ref() else {
            return Vec::new();
        };
        let (portrait_opt, persona_opt, mutations) = if let Some(e) = self.entity_by_id(StableId(member_id)) {
            (
                self.world().get::<Portrait>(e).cloned(),
                self.world().get::<Persona>(e).copied(),
                self.world().get::<Mutations>(e).map(|m| m.0.clone()).unwrap_or_default(),
            )
        } else if let Some(saved) = self
            .world()
            .resource::<Dungeon>()
            .stored
            .iter()
            .flat_map(|s| s.entities.iter())
            .find(|s| s.id == member_id)
        {
            (
                saved.portrait.clone(),
                saved.persona,
                saved.mutations.as_ref().map(|m| m.0.clone()).unwrap_or_default(),
            )
        } else {
            (None, None, Vec::new())
        };
        let portrait = match portrait_opt {
            Some(p) => p,
            None => {
                let mut rng = crate::rng::SimRng::derive(
                    self.seed() ^ member_id.wrapping_mul(0x517C_C1B7_2722_0A95),
                    crate::rng::streams::PERSONA,
                );
                let sex = if rng.chance(50) { Sex::Male } else { Sex::Female };
                let age = if is_ancestor { 58 } else { 22 };
                let Some(p) = crate::portrait::generate(self.content(), Persona { sex, age }, &mut rng) else {
                    return Vec::new();
                };
                p
            }
        };
        let Some(img) = crate::portrait::compose(self.content(), &portrait, persona_opt, &mutations) else {
            return Vec::new();
        };
        let mut rgba = img.to_rgba(&style.palette);
        if is_ancestor {
            // Subtle warm sepia memorial wash for ancestral spirit tablets.
            for px in rgba.as_chunks_mut::<4>().0 {
                if px[3] == 0 {
                    continue;
                }
                let r = px[0] as f32;
                let g = px[1] as f32;
                let b = px[2] as f32;
                let lum = r * 0.299 + g * 0.587 + b * 0.114;
                px[0] = (lum * 1.12 + 18.0).clamp(0.0, 255.0) as u8;
                px[1] = (lum * 0.94 + 10.0).clamp(0.0, 255.0) as u8;
                px[2] = (lum * 0.72).clamp(0.0, 255.0) as u8;
            }
        }
        rgba
    }
}
