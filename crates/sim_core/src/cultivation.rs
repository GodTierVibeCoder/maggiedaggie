//! Cultivation: qi, meditation, realm breakthroughs (and qi deviations), techniques.
//!
//! Derived stats (max HP, speed, accuracy, sight, max qi) are always recomputed from the
//! creature definition + current realm bonuses + mutation modifiers, so breakthroughs and
//! deviations can never drift out of sync.

use crate::components::*;
use crate::content::{ContentRegistry, Element, PhysiqueKind, StatModifiers, TechniqueEffect};
use crate::events::{EventQueue, SimEvent};
use crate::grid::{Direction, GridPos, TileMap};
use crate::items::total_armor;
use crate::rng::SimRng;
use crate::surfaces::{SurfaceKind, SurfaceMap};
use crate::systems::{CurrentActor, TurnOutcome, capitalize, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const BODY_STAGE_NAMES: [&str; 6] = [
    "Mortal Flesh",
    "Iron Skin",
    "Bronze Bones",
    "Jade Marrow",
    "Diamond Vajra",
    "Undying Body",
];

pub const SOUL_STAGE_NAMES: [&str; 5] = [
    "Dim Spark",
    "Clear Sea",
    "Radiant Thought",
    "Crystal Palace",
    "Divine Sense",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveTribulation {
    pub target_id: u64,
    pub waves_left: u8,
    pub waves_done: u8,
    pub strikes: Vec<GridPos>,
    pub spawn_avatar: bool,
    /// Counts down on `tick_schedule` so a newly telegraphed Wave 1 sits on screen for 1 full
    /// player action before detonating.
    #[serde(default)]
    pub delay_ticks: u8,
}

/// Ongoing Heavenly Tribulation storm across turns.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TribulationState {
    pub active: Option<ActiveTribulation>,
}

/// Coordinates queued for spawning a Heavenly Tribulation Avatar after tick settlement.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct PendingTribulationSpawn(pub Option<GridPos>);

pub fn mastery_tier(exp: u32) -> (u8, &'static str) {
    match exp {
        0..=14 => (0, "Initial"),
        15..=34 => (1, "Minor"),
        35..=64 => (2, "Major"),
        65..=99 => (3, "Perfect"),
        _ => (4, "Dao"),
    }
}

pub fn body_stage_name(stage: u8) -> &'static str {
    BODY_STAGE_NAMES[(stage as usize).min(BODY_STAGE_NAMES.len() - 1)]
}

pub fn soul_stage_name(stage: u8) -> &'static str {
    SOUL_STAGE_NAMES[(stage as usize).min(SOUL_STAGE_NAMES.len() - 1)]
}

/// Grant Body path experience (from tempering combat or pills).
pub fn gain_body_exp(world: &mut World, actor: Entity, amount: u32) {
    if amount == 0 || world.get::<Cultivation>(actor).is_none() {
        return;
    }
    if world.get::<ThreePaths>(actor).is_none() {
        world.entity_mut(actor).insert(ThreePaths::default());
    }
    let leveled = {
        let Some(mut paths) = world.get_mut::<ThreePaths>(actor) else { return };
        if paths.body_stage >= 5 {
            return;
        }
        paths.body_exp += amount;
        let mut ups = Vec::new();
        while paths.body_stage < 5 {
            let need = (paths.body_stage as u32 + 1) * 30;
            if paths.body_exp < need {
                break;
            }
            paths.body_exp -= need;
            paths.body_stage += 1;
            ups.push(paths.body_stage);
        }
        ups
    };
    if !leveled.is_empty() {
        recompute_stats(world, actor);
        for st in leveled {
            let (who, is_player) = label(world, actor);
            let msg = if is_player {
                format!("Your Body path tempers to {} (+5 HP, +1 armor, +1 strike)!", body_stage_name(st))
            } else {
                format!("{}'s body tempers to {}.", capitalize(&who), body_stage_name(st))
            };
            push_log_seen(world, &[actor], msg);
        }
    }
}

/// Grant Soul path experience (from meditation, reading manuals/scrolls, or incense).
pub fn gain_soul_exp(world: &mut World, actor: Entity, amount: u32) {
    if amount == 0 || world.get::<Cultivation>(actor).is_none() {
        return;
    }
    if world.get::<ThreePaths>(actor).is_none() {
        world.entity_mut(actor).insert(ThreePaths::default());
    }
    let leveled = {
        let Some(mut paths) = world.get_mut::<ThreePaths>(actor) else { return };
        if paths.soul_stage >= 4 {
            return;
        }
        paths.soul_exp += amount;
        let mut ups = Vec::new();
        while paths.soul_stage < 4 {
            let need = (paths.soul_stage as u32 + 1) * 30;
            if paths.soul_exp < need {
                break;
            }
            paths.soul_exp -= need;
            paths.soul_stage += 1;
            ups.push(paths.soul_stage);
        }
        ups
    };
    if !leveled.is_empty() {
        recompute_stats(world, actor);
        for st in leveled {
            let (who, is_player) = label(world, actor);
            let msg = if is_player {
                format!("Your Soul deepens to {} (+2 divine sense, +3 accuracy)!", soul_stage_name(st))
            } else {
                format!("{}'s soul deepens to {}.", capitalize(&who), soul_stage_name(st))
            };
            push_log_seen(world, &[actor], msg);
        }
    }
}

/// Accumulate or clear heart demons and adjust spiritual karma.
pub fn add_heart_demon(world: &mut World, actor: Entity, raw_demon: u32, karma_delta: i32) {
    if world.get::<Cultivation>(actor).is_none() {
        return;
    }
    let demon_pct = {
        let reg = world.resource::<ContentRegistry>();
        world
            .get::<InnatePhysiques>(actor)
            .map(|p| {
                p.0.iter()
                    .filter_map(|id| reg.physiques.get(id))
                    .map(|d| d.heart_demon_percent)
                    .min()
                    .unwrap_or(100)
            })
            .unwrap_or(100)
    };
    let gain = if raw_demon == 0 {
        0
    } else {
        (raw_demon * demon_pct / 100).max(1)
    };
    if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
        cult.heart_demon = cult.heart_demon.saturating_add(gain).min(120);
        cult.karma = cult.karma.saturating_add(karma_delta);
    }
}

fn record_technique_practice(world: &mut World, actor: Entity, tech_id: &str, dao_id: Option<&str>, tech_pts: u32, dao_pts: u32) {
    if world.get::<Cultivation>(actor).is_none() {
        return;
    }
    if world.get::<DaoMastery>(actor).is_none() {
        world.entity_mut(actor).insert(DaoMastery::default());
    }
    let (old_tier, new_tier) = {
        let Some(mut dm) = world.get_mut::<DaoMastery>(actor) else { return };
        let entry = dm.techniques.entry(tech_id.to_string()).or_insert(0);
        let old = mastery_tier(*entry).0;
        *entry = entry.saturating_add(tech_pts);
        let new = mastery_tier(*entry).0;
        if let Some(dao) = dao_id {
            let d = dm.daos.entry(dao.to_string()).or_insert(0);
            *d = d.saturating_add(dao_pts);
        }
        (old, new)
    };
    if new_tier > old_tier && world.get::<DirectPlayerControl>(actor).is_some() {
        let (base_name, evolved) = {
            let reg = world.resource::<ContentRegistry>();
            reg.techniques
                .get(tech_id)
                .map_or_else(|| (tech_id.to_string(), None), |t| (t.name.clone(), t.evolved_name.clone()))
        };
        let label_tier = match new_tier {
            1 => "Minor Mastery",
            2 => "Major Mastery",
            3 => "Perfect Mastery",
            _ => "Dao Mastery",
        };
        if new_tier >= 4 && let Some(evo) = evolved {
            push_log(world, format!("Insight crystallises! {base_name} transcends into {evo} ({label_tier})!"));
        } else {
            push_log(world, format!("Your mastery of {base_name} reaches {label_tier}!"));
        }
    }
}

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
        let mut physique_qi_pct = 100u64;
        if let Some(phys) = world.get::<InnatePhysiques>(e) {
            for p in phys.0.iter().filter_map(|id| reg.physiques.get(id)) {
                mods = add_mods(mods, p.modifiers);
                physique_qi_pct = physique_qi_pct * p.qi_percent as u64 / 100;
            }
        }
        if let Some(paths) = world.get::<ThreePaths>(e) {
            mods.max_hp += paths.body_stage as i32 * 5;
            mods.accuracy += paths.soul_stage as i32 * 3;
        }
        let (limb_spd, limb_acc) = crate::meridians::limb_penalties(world, e);
        mods.speed += limb_spd;
        mods.accuracy += limb_acc;
        (
            (def.max_hp + mods.max_hp).max(1),
            (def.speed + mods.speed).max(10),
            (def.accuracy as i32 + mods.accuracy).clamp(0, 100) as u32,
            (def.sight_radius + mods.sight_radius).max(0),
            realm.map(|r| {
                let merid = crate::meridians::qi_capacity_percent(world, e) as u64;
                ((r.max_qi as u64 * merid / 100) * physique_qi_pct / 100) as i32
            }),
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

/// Focused spirit-root element resonance during meditation (+25% exact match, +12% generating).
pub fn element_affinity_percent(world: &World, e: Entity, method_elem: Option<Element>) -> u32 {
    let Some(elem) = method_elem else { return 100 };
    let Some(root) = world.get::<SpiritRoot>(e).and_then(|r| world.resource::<ContentRegistry>().spirit_roots.get(&r.0)) else {
        return 100;
    };
    let focused = !root.elements.is_empty() && (root.elements.len() <= 2 || root.mutated);
    if !focused {
        return 100;
    }
    if root.elements.contains(&elem) {
        125
    } else if root.elements.iter().any(|re| re.generates() == elem) {
        112
    } else {
        100
    }
}

fn dominant_element(world: &World, e: Entity) -> Option<Element> {
    let reg = world.resource::<ContentRegistry>();
    if let Some(elem) = world
        .get::<Cultivation>(e)
        .and_then(|c| c.method.as_ref())
        .and_then(|m| reg.methods.get(m))
        .map(|m| m.element)
    {
        return Some(elem);
    }
    world
        .get::<InnatePhysiques>(e)
        .and_then(|p| p.0.iter().filter_map(|id| reg.physiques.get(id).and_then(|d| d.element)).next())
}

/// Elemental damage multiplier combining focused root, Five-Phase cycle, and tile surfaces.
fn element_damage_percent(world: &World, attacker: Entity, victim: Entity, tech_elem: Option<Element>, dao: Option<&str>) -> i32 {
    let mut pct = 100i32;
    let reg = world.resource::<ContentRegistry>();
    if let Some(elem) = tech_elem {
        if let Some(root) = world.get::<SpiritRoot>(attacker).and_then(|r| reg.spirit_roots.get(&r.0))
            && (root.elements.len() <= 2 || root.mutated)
            && root.elements.contains(&elem)
        {
            pct += 20;
        }
        if let Some(def_elem) = dominant_element(world, victim) {
            if elem.overcomes() == def_elem {
                pct += 30;
            } else if def_elem.overcomes() == elem {
                pct -= 20;
            }
        }
    }
    if let Some(vpos) = world.get::<GridPos>(victim).copied()
        && let Some(cell) = world.resource::<SurfaceMap>().get(vpos)
        && cell.kind == SurfaceKind::Water
    {
        if tech_elem == Some(Element::Water) {
            pct += 20;
        }
        if dao == Some("thunder") {
            pct += 35;
        }
    }
    pct.max(30)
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
    let (qi_gain, progress_gain, hp_regen, method_id, method_elem) = {
        let Some(cult) = world.get::<Cultivation>(actor) else { return };
        let reg = world.resource::<ContentRegistry>();
        let Some(realm) = reg.realms.get(&cult.realm) else { return };
        let method = cult.method.as_ref().and_then(|m| reg.methods.get(m));
        let mut qi_gain = realm.qi_per_meditation + method.map_or(0, |m| m.qi_bonus);
        let percent = method.map_or(0, |m| m.progress_percent);
        let base = (realm.progress_per_meditation.saturating_mul(percent).saturating_add(50) / 100).max(1);
        // The spirit root scales everything; focused elemental affinity boosts matching methods.
        let root_scaled = (base.saturating_mul(root_percent(world, actor)).saturating_add(50) / 100).max(1);
        let aff = element_affinity_percent(world, actor, method.map(|m| m.element));
        let mut progress_gain = (root_scaled.saturating_mul(aff).saturating_add(50) / 100).max(1);
        if let Some(pos) = world.get::<GridPos>(actor).copied()
            && let Some(cell) = world.resource::<SurfaceMap>().get(pos)
        {
            match cell.kind {
                SurfaceKind::SpiritSpring => {
                    qi_gain = (qi_gain * 3 / 2).max(qi_gain + 1);
                    progress_gain = (progress_gain * 5 / 4).max(progress_gain + 1);
                }
                SurfaceKind::Water if method.is_some_and(|m| m.element == Element::Water) => {
                    progress_gain = (progress_gain * 6 / 5).max(progress_gain + 1);
                }
                _ => {}
            }
        }
        let (form_pct, _) = crate::crafts::formation_bonuses_at(world, actor);
        if form_pct > 0 {
            qi_gain = (qi_gain * (100 + form_pct) / 100).max(qi_gain + 1);
            progress_gain = (progress_gain * (100 + form_pct as u32) / 100).max(progress_gain + 1);
        }
        let world_qi_pct = crate::immortal::world_qi_density_percent(world);
        if world_qi_pct != 100 {
            qi_gain = ((qi_gain * world_qi_pct as i32 + 50) / 100).max(1);
            progress_gain = ((progress_gain * world_qi_pct + 50) / 100).max(1);
        }
        (
            qi_gain,
            progress_gain,
            realm.meditation_hp_regen,
            cult.method.clone(),
            method.map(|m| m.element),
        )
    };
    let before = meditation_snapshot(world, actor);
    let standing_surface = world.get::<GridPos>(actor).copied().and_then(|p| world.resource::<SurfaceMap>().get(p).map(|c| c.kind));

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
        gain_soul_exp(world, actor, 1);
        let on_spring = standing_surface == Some(SurfaceKind::SpiritSpring);
        if method_id.as_deref() != Some("rustic_breathing") || on_spring {
            let chance = if on_spring { 8 } else { 2 };
            if world.resource_mut::<SimRng>().chance(chance) {
                trigger_enlightenment(world, actor, method_elem);
            }
        }
    }
    if standing_surface == Some(SurfaceKind::PoisonMist)
        && world.resource_mut::<SimRng>().chance(5)
        && let Some((name, cond)) = crate::meridians::injure_random_meridian(world, actor)
    {
        let (who, is_player) = label(world, actor);
        let msg = if is_player {
            format!("You inhale toxic miasma while circulating qi — your {name} turns {}!", cond.label())
        } else {
            format!("{} suffers miasma backlash in its {name}.", capitalize(&who))
        };
        push_log_seen(world, &[actor], msg);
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

/// Rare moment of sudden comprehension during meditation.
pub fn trigger_enlightenment(world: &mut World, actor: Entity, elem: Option<Element>) {
    if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
        cult.heart_demon = cult.heart_demon.saturating_sub(15);
    }
    if can_progress(world, actor) {
        add_progress(world, actor, 20);
    }
    gain_soul_exp(world, actor, 10);
    let dao_id = {
        let reg = world.resource::<ContentRegistry>();
        elem.and_then(|el| reg.daos.values().find(|d| d.element == Some(el)).map(|d| d.id.clone()))
            .or_else(|| reg.daos.keys().next().cloned())
    };
    if let Some(dao) = dao_id {
        if world.get::<DaoMastery>(actor).is_none() {
            world.entity_mut(actor).insert(DaoMastery::default());
        }
        if let Some(mut dm) = world.get_mut::<DaoMastery>(actor) {
            let e = dm.daos.entry(dao).or_insert(0);
            *e = e.saturating_add(15);
        }
    }
    let (who, is_player) = label(world, actor);
    let msg = if is_player {
        "Sudden Enlightenment! Confusion clears from your mind and Dao patterns shimmer (+20 progress, +15 Dao, -15 heart demon)."
            .to_string()
    } else {
        format!("{} enters a fleeting moment of enlightenment.", capitalize(&who))
    };
    push_log_seen(world, &[actor], msg);
}

/// Success chance (percent) of a breakthrough attempt right now, if one is possible at all.
pub fn breakthrough_chance(world: &World, actor: Entity) -> Option<u32> {
    let cult = world.get::<Cultivation>(actor)?;
    let reg = world.resource::<ContentRegistry>();
    let realm = reg.realms.get(&cult.realm)?;
    let method = cult.method.as_ref().and_then(|m| reg.methods.get(m))?;
    let soul_resist = world.get::<ThreePaths>(actor).map_or(0, |p| p.soul_stage as i32 * 3);
    let demon_penalty = (cult.heart_demon as i32 / 2 - soul_resist).max(0);
    let chance = realm.breakthrough_chance as i32 + method.breakthrough_bonus + cult.breakthrough_aid - demon_penalty;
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
    let (next_id, next_name, deviation_chance, deviation_pool, tribulation_waves, actor_karma) = {
        let cult = world.get::<Cultivation>(actor).expect("validated");
        let reg = world.resource::<ContentRegistry>();
        let realm = &reg.realms[&cult.realm];
        let next = reg.next_realm(&cult.realm).expect("validated");
        let owned = world.get::<Mutations>(actor).map(|m| m.0.clone()).unwrap_or_default();
        let pool: Vec<String> = realm.deviation_mutations.iter().filter(|m| !owned.contains(m)).cloned().collect();
        (next.id.clone(), next.name.clone(), realm.deviation_chance, pool, realm.tribulation_waves, cult.karma)
    };
    let (who, is_player) = label(world, actor);
    let success = world.resource_mut::<SimRng>().chance(chance);
    if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
        cult.breakthrough_aid = 0;
    }

    if success {
        if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
            cult.realm = next_id.clone();
            cult.stage = 0;
            cult.progress = 0;
        }
        // Awakening a mortal physique on entering Foundation Establishment if unawakened.
        if next_id == "foundation_establishment"
            && world.get::<InnatePhysiques>(actor).is_none_or(|p| p.0.is_empty())
        {
            let candidates: Vec<_> = world
                .resource::<ContentRegistry>()
                .physiques
                .values()
                .filter(|p| p.kind == PhysiqueKind::Physique && p.weight > 0)
                .cloned()
                .collect();
            if let Some(picked) = world.resource_mut::<SimRng>().pick_weighted(&candidates, |p| p.weight).cloned() {
                if world.get::<InnatePhysiques>(actor).is_none() {
                    world.entity_mut(actor).insert(InnatePhysiques(vec![picked.id.clone()]));
                } else if let Some(mut ip) = world.get_mut::<InnatePhysiques>(actor) {
                    ip.0.push(picked.id.clone());
                }
                push_log_seen(world, &[actor], format!("Your foundation awakens the {}! [{}]", picked.name, picked.badge));
            }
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
        if tribulation_waves > 0 {
            start_tribulation(world, actor, tribulation_waves, actor_karma);
        }
        return;
    }

    // Failure: qi deviation + added heart demon.
    add_heart_demon(world, actor, 10, 0);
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

fn pick_strike_cells(world: &mut World, center: GridPos) -> Vec<GridPos> {
    let candidates: Vec<GridPos> = {
        let map = world.resource::<TileMap>();
        let mut list = Vec::new();
        for dy in -2..=2 {
            for dx in -2..=2 {
                let p = GridPos::new(center.x + dx, center.y + dy);
                if p != center && map.is_walkable(p) {
                    list.push(p);
                }
            }
        }
        list
    };
    let mut strikes = vec![center];
    for _ in 0..2 {
        if let Some(p) = world.resource_mut::<SimRng>().pick_weighted(&candidates, |_| 1).copied()
            && !strikes.contains(&p)
        {
            strikes.push(p);
        }
    }
    strikes
}

/// Start a multi-wave Heavenly Tribulation storm around `actor`.
pub fn start_tribulation(world: &mut World, actor: Entity, base_waves: u8, karma: i32) {
    let Some(sid) = world.get::<StableId>(actor).map(|s| s.0) else { return };
    let Some(pos) = world.get::<GridPos>(actor).copied() else { return };
    let extra = u8::from(karma < -15);
    let total_waves = base_waves.saturating_add(extra);
    let strikes = pick_strike_cells(world, pos);
    world.resource_mut::<TribulationState>().active = Some(ActiveTribulation {
        target_id: sid,
        waves_left: total_waves,
        waves_done: 0,
        strikes,
        spawn_avatar: total_waves >= 2 || karma < -15,
        delay_ticks: 1,
    });
    push_log_seen(
        world,
        &[actor],
        format!("Dark thunderclouds gather overhead — {total_waves} waves of Heavenly Tribulation descend!"),
    );
}

/// Advance the active Heavenly Tribulation by one turn.
pub fn tick_tribulation(world: &mut World) {
    let Some(mut active) = world.resource_mut::<TribulationState>().active.take() else { return };
    if active.delay_ticks > 0 {
        active.delay_ticks -= 1;
        world.resource_mut::<TribulationState>().active = Some(active);
        return;
    }
    let strikes = active.strikes.clone();
    let dmg = 6 + active.waves_done as i32 * 3;
    let strike_set: BTreeSet<GridPos> = strikes.iter().copied().collect();
    let hit_targets: Vec<Entity> = {
        let mut q = world.query_filtered::<(Entity, &GridPos), (With<Health>, Without<Dead>)>();
        q.iter(world).filter(|(_, p)| strike_set.contains(*p)).map(|(e, _)| e).collect()
    };
    for &p in &strikes {
        crate::surfaces::place_surface(world, p, SurfaceKind::Fire, Some(3));
    }
    for victim in &hit_targets {
        let marrow_lv = crate::skills::skill_level(world, *victim, crate::skills::SkillId::ThunderMarrow) as i32;
        let red_pct = (marrow_lv * 5).min(40);
        let eff_dmg = ((dmg * (100 - red_pct)) / 100).max(1);
        let (who, is_player) = label(world, *victim);
        let msg = if is_player {
            format!("Tribulation lightning strikes you for {eff_dmg} damage!")
        } else {
            format!("Tribulation lightning strikes {} for {eff_dmg} damage!", capitalize(&who))
        };
        push_log_seen(world, &[*victim], msg);
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: *victim, source: None, amount: eff_dmg });
        crate::skills::practice(world, *victim, crate::skills::SkillId::ThunderMarrow, 1);
    }
    if hit_targets.is_empty() && !strikes.is_empty() {
        push_log(world, "A bolt of tribulation lightning shatters the stone beside you.");
    }

    let target_entity = world
        .resource::<crate::social::StableIndex>()
        .get(StableId(active.target_id))
        .filter(|e| world.get::<Dead>(*e).is_none());

    if active.waves_left <= 1 {
        if let Some(te) = target_entity {
            if active.spawn_avatar
                && let Some(pos) = world.get::<GridPos>(te).copied()
            {
                let spot = Direction::ALL
                    .iter()
                    .map(|d| pos.step(*d))
                    .find(|p| world.resource::<TileMap>().is_walkable(*p))
                    .unwrap_or(pos);
                world.resource_mut::<PendingTribulationSpawn>().0 = Some(spot);
            }
            gain_body_exp(world, te, 20);
            gain_soul_exp(world, te, 20);
            if let Some(mut cult) = world.get_mut::<Cultivation>(te) {
                cult.heart_demon = cult.heart_demon.saturating_sub(10);
            }
            push_log_seen(world, &[te], "The thunderclouds part — Heaven's lightning tempers your body and soul!");
        }
        return;
    }

    active.waves_left -= 1;
    active.waves_done += 1;
    let center = target_entity
        .and_then(|te| world.get::<GridPos>(te).copied())
        .or_else(|| strikes.first().copied())
        .unwrap_or_default();
    active.strikes = pick_strike_cells(world, center);
    world.resource_mut::<TribulationState>().active = Some(active);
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
            let realm_order = world
                .get::<Cultivation>(actor)
                .and_then(|c| world.resource::<ContentRegistry>().realms.get(&c.realm))
                .map_or(0, |r| r.order);
            let severed_legs = world.get::<Body>(actor).is_some_and(|b| {
                b.parts
                    .iter()
                    .any(|p| !p.internal && matches!(p.kind.as_str(), "legs" | "feet") && p.condition == PartCondition::Severed)
            });
            if severed_legs && realm_order < 3 {
                return Err("You cannot leap with severed legs before reaching Core Formation flight!".to_string());
            }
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

/// Display name of a technique for `actor`, switching to `evolved_name` at Dao mastery (tier 4).
pub fn technique_display_name(world: &World, actor: Entity, tech: &crate::content::TechniqueDef) -> String {
    let exp = world.get::<DaoMastery>(actor).and_then(|dm| dm.techniques.get(&tech.id).copied()).unwrap_or(0);
    if mastery_tier(exp).0 >= 4 && let Some(evo) = &tech.evolved_name {
        evo.clone()
    } else {
        tech.name.clone()
    }
}

/// Qi cost of a technique for this actor: -1 at Perfect/Dao mastery, costlier when meridian is blocked.
pub fn technique_cost(world: &World, actor: Entity, tech: &crate::content::TechniqueDef) -> i32 {
    let exp = world.get::<DaoMastery>(actor).and_then(|dm| dm.techniques.get(&tech.id).copied()).unwrap_or(0);
    let base_cost = if mastery_tier(exp).0 >= 3 { (tech.qi_cost - 1).max(1) } else { tech.qi_cost };
    let blocked = tech
        .meridian
        .as_ref()
        .and_then(|part| crate::meridians::part_condition(world, actor, part))
        .is_some_and(|(_, c)| c == PartCondition::Blocked);
    if blocked {
        let percent = world.resource::<ContentRegistry>().rules.blocked_technique_cost_percent as i32;
        (base_cost * percent + 99) / 100
    } else {
        base_cost
    }
}

fn technique_power_percent(world: &World, actor: Entity, tech: &crate::content::TechniqueDef) -> i32 {
    let dm = world.get::<DaoMastery>(actor);
    let t_exp = dm.and_then(|d| d.techniques.get(&tech.id).copied()).unwrap_or(0);
    let tier = mastery_tier(t_exp).0 as i32;
    let dao_pts = tech.dao.as_ref().and_then(|id| dm.and_then(|d| d.daos.get(id).copied())).unwrap_or(0) as i32;
    100 + tier * 12 + (dao_pts / 25) * 3
}

fn technique_hit(world: &mut World, actor: Entity, victim: Entity, tech: &crate::content::TechniqueDef) {
    let tech_name = technique_display_name(world, actor, tech);
    let damage = tech.damage.expect("validated content");
    let accuracy = (world.get::<Combat>(actor).map_or(50, |c| c.accuracy) as i32 + tech.accuracy_bonus).clamp(5, 100) as u32;
    let armor = total_armor(world, victim);
    let power_pct = technique_power_percent(world, actor, tech);
    let elem_pct = element_damage_percent(world, actor, victim, tech.element, tech.dao.as_deref());
    let combined_pct = (power_pct * elem_pct + 50) / 100;
    let vpos = world.get::<GridPos>(victim).copied();
    let reaction_dmg = match (tech.element, vpos) {
        (Some(elem), Some(p)) => crate::surfaces::react_element_at(world, p, elem),
        _ => 0,
    };

    let (hit, roll, heavy_trauma) = {
        let victim_max = world.get::<Health>(victim).map_or(20, |h| h.max);
        let mut rng = world.resource_mut::<SimRng>();
        let hit = rng.chance(accuracy);
        let base_roll = rng.range_inclusive(damage.min, damage.max);
        let scaled = ((base_roll * combined_pct + 50) / 100) + reaction_dmg;
        let amount = (scaled - armor).max(0);
        let heavy = hit && amount >= (victim_max * 35 / 100).max(6) && rng.chance(25);
        (hit, amount, heavy)
    };
    let (victim_name, _) = label(world, victim);
    if !hit {
        push_log_seen(world, &[actor, victim], format!("{tech_name} misses {victim_name}."));
    } else if roll == 0 {
        push_log_seen(world, &[actor, victim], format!("{tech_name} glances off {victim_name}."));
    } else {
        push_log_seen(world, &[actor, victim], format!("{tech_name} hits {victim_name} for {roll} damage!"));
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: victim, source: Some(actor), amount: roll });
        if tech.dao.as_deref() == Some("thunder") {
            crate::skills::practice(world, victim, crate::skills::SkillId::ThunderMarrow, 1);
        }
        if world.get::<DirectPlayerControl>(actor).is_some() {
            crate::knowledge::reveal_to_player(world, victim, crate::knowledge::KNOW_REALM_HP | crate::knowledge::KNOW_GEAR_WALLET);
        } else if crate::systems::witnessed(world, &[actor]) {
            crate::knowledge::reveal_to_player(world, actor, crate::knowledge::KNOW_SKILLS_ARTS);
        }
        if heavy_trauma && let Some((part, cond, ext)) = crate::meridians::injure_limb_or_meridian(world, victim) {
            let whose = if world.get::<DirectPlayerControl>(victim).is_some() {
                "Your".to_string()
            } else {
                format!("{}'s", capitalize(&victim_name))
            };
            let suffix = if ext && cond == PartCondition::Damaged { "crippled" } else { cond.label() };
            push_log_seen(world, &[actor, victim], format!("{whose} {part} is {suffix} by the blast!"));
        }
    }
}

pub fn handle_technique(world: &mut World, actor: Entity, slot: u8, target: GridPos) {
    if technique_usable(world, actor, slot, target).is_err() {
        return;
    }
    let tech = technique_at(world, actor, slot).expect("validated");
    let cost = technique_cost(world, actor, &tech);
    let shown_name = technique_display_name(world, actor, &tech);
    let power_pct = technique_power_percent(world, actor, &tech);
    if let Some(mut qi) = world.get_mut::<Qi>(actor) {
        qi.current -= cost;
    }
    let (who, is_player) = label(world, actor);
    let verb = if is_player { "use" } else { "uses" };
    push_log_seen(world, &[actor], format!("{} {verb} {shown_name}.", capitalize(&who)));
    let from = *world.get::<GridPos>(actor).expect("validated");

    match tech.effect {
        TechniqueEffect::Strike => {
            if let Some(victim) = living_blocker_at(world, target, actor) {
                technique_hit(world, actor, victim, &tech);
            }
        }
        TechniqueEffect::Bolt => {
            let mut struck = None;
            let mut stop_pos = target;
            for cell in TileMap::line(from, target) {
                if !world.resource::<TileMap>().is_walkable(cell) {
                    break;
                }
                stop_pos = cell;
                if let Some(victim) = living_blocker_at(world, cell, actor) {
                    struck = Some(victim);
                    break;
                }
            }
            match struck {
                Some(victim) => technique_hit(world, actor, victim, &tech),
                None => {
                    if let Some(elem) = tech.element {
                        crate::surfaces::react_element_at(world, stop_pos, elem);
                    }
                    push_log_seen(world, &[actor], format!("{shown_name} dissipates into the air."));
                }
            }
        }
        TechniqueEffect::Heal => {
            let heal_amt = ((tech.heal * power_pct + 50) / 100).max(1);
            let healed = if let Some(mut h) = world.get_mut::<Health>(actor) {
                let before = h.current;
                h.current = (h.current + heal_amt).min(h.max);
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
    record_technique_practice(world, actor, &tech.id, tech.dao.as_deref(), 5, 3);
}

/// Fire a technique from a single-use talisman for 0 qi (automatically picks nearest visible hostile or leap cell).
pub fn fire_talisman_technique(world: &mut World, actor: Entity, tech_id: &str) {
    let Some(tech) = world.resource::<ContentRegistry>().techniques.get(tech_id).cloned() else { return };
    let Some(from) = world.get::<GridPos>(actor).copied() else { return };
    let faction = world.get::<Faction>(actor).map(|f| f.0.clone()).unwrap_or_default();
    let visible = world.get::<Viewshed>(actor).map(|v| v.visible.clone());
    let shown = tech.name.clone();
    push_log_seen(world, &[actor], format!("You crush the talisman, unleashing {shown}!"));
    match tech.effect {
        TechniqueEffect::Heal => {
            if let Some(mut h) = world.get_mut::<Health>(actor) {
                h.current = (h.current + tech.heal).min(h.max);
            }
        }
        TechniqueEffect::Strike | TechniqueEffect::Bolt => {
            let range = if tech.effect == TechniqueEffect::Strike { 1 } else { tech.range };
            let mut q = world.query_filtered::<(Entity, &GridPos, &Faction), (With<HostileAi>, Without<Dead>)>();
            let victim = q
                .iter(world)
                .filter(|(_, p, f)| {
                    f.0 != faction
                        && from.chebyshev(**p) <= range
                        && visible.as_ref().is_none_or(|vis| vis.contains(**p))
                })
                .min_by_key(|(_, p, _)| from.chebyshev(**p))
                .map(|(e, _, _)| e);
            if let Some(v) = victim {
                technique_hit(world, actor, v, &tech);
            } else {
                push_log_seen(world, &[actor], format!("{shown} crackles without a target."));
            }
        }
        TechniqueEffect::Leap => {
            let map = world.resource::<TileMap>().clone();
            let occupied: std::collections::BTreeSet<GridPos> = {
                let mut q = world.query_filtered::<&GridPos, (With<BlocksMovement>, Without<Dead>)>();
                q.iter(world).copied().collect()
            };
            let best = (0..map.height())
                .flat_map(|y| (0..map.width()).map(move |x| GridPos::new(x, y)))
                .filter(|p| {
                    *p != from
                        && from.chebyshev(*p) <= tech.range
                        && map.is_walkable(*p)
                        && !occupied.contains(p)
                        && visible.as_ref().is_none_or(|vis| vis.contains(*p))
                })
                .max_by_key(|p| from.chebyshev(*p));
            if let Some(dest) = best
                && let Some(mut p) = world.get_mut::<GridPos>(actor)
            {
                *p = dest;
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
    pub mastery_label: String,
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
    pub body_stage_label: String,
    pub soul_stage_label: String,
    pub heart_demon: u32,
    pub karma: i32,
    pub physiques: Vec<MutationView>,
    pub daos: Vec<(String, u32)>,
    pub wounds: Vec<String>,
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
        let dm = world.get::<DaoMastery>(creature);
        let order = realm.order;
        let techniques = known
            .iter()
            .enumerate()
            .filter_map(|(i, id)| {
                let t = reg.techniques.get(id)?;
                let needed = t.min_realm.as_ref().and_then(|r| reg.realms.get(r));
                let cost = technique_cost(world, creature, t);
                let exp = dm.and_then(|d| d.techniques.get(id).copied()).unwrap_or(0);
                let (m_tier, m_label) = mastery_tier(exp);
                let shown_name = if m_tier >= 4 {
                    t.evolved_name.clone().unwrap_or_else(|| t.name.clone())
                } else {
                    t.name.clone()
                };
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
                    name: shown_name,
                    mastery_label: m_label.to_string(),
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
        let physiques = world
            .get::<InnatePhysiques>(creature)
            .map(|p| {
                p.0.iter()
                    .filter_map(|id| reg.physiques.get(id))
                    .map(|d| MutationView { name: d.name.clone(), badge: d.badge.clone(), description: d.description.clone() })
                    .collect()
            })
            .unwrap_or_default();
        let paths = world.get::<ThreePaths>(creature).copied().unwrap_or_default();
        let daos = dm
            .map(|d| {
                d.daos
                    .iter()
                    .filter(|(_, v)| **v > 0)
                    .map(|(k, v)| (reg.daos.get(k).map_or_else(|| k.clone(), |def| def.name.clone()), *v))
                    .collect()
            })
            .unwrap_or_default();
        let wounds = crate::meridians::external_wounds(world, creature)
            .into_iter()
            .map(|(name, c)| {
                let tag = if c == PartCondition::Damaged { "Crippled" } else { "Severed" };
                format!("{tag} {name}")
            })
            .collect();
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
            body_stage_label: body_stage_name(paths.body_stage).to_string(),
            soul_stage_label: soul_stage_name(paths.soul_stage).to_string(),
            heart_demon: cult.heart_demon,
            karma: cult.karma,
            physiques,
            daos,
            wounds,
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
