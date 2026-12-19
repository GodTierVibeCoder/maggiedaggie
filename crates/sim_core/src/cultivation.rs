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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeatherKind {
    Clear,
    Rain,
    Thunderstorm,
    SpiritFog,
    ScorchingSun,
    FrostWind,
}

impl WeatherKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::Rain => "Spirit Rain",
            Self::Thunderstorm => "Thunderstorm",
            Self::SpiritFog => "Dense Spirit Fog",
            Self::ScorchingSun => "Scorching Sun",
            Self::FrostWind => "North Frost Wind",
        }
    }

    pub fn meditation_percent(self, elem: Option<Element>) -> u32 {
        match self {
            Self::Clear => 100,
            Self::SpiritFog => 120,
            Self::Rain => match elem {
                Some(Element::Water) => 125,
                Some(Element::Wood) => 110,
                Some(Element::Fire) => 85,
                _ => 100,
            },
            Self::Thunderstorm => match elem {
                Some(Element::Metal) => 125,
                Some(Element::Water) => 115,
                _ => 100,
            },
            Self::ScorchingSun => match elem {
                Some(Element::Fire) => 125,
                Some(Element::Earth) => 110,
                Some(Element::Water) => 85,
                _ => 100,
            },
            Self::FrostWind => match elem {
                Some(Element::Water | Element::Metal) => 120,
                Some(Element::Wood) => 85,
                _ => 100,
            },
        }
    }
}

/// Deterministic daily Jianghu weather (`Day 1` stays Clear for consistent starting conditions).
pub fn current_weather(world: &World) -> WeatherKind {
    let day = world.resource::<crate::systems::GameTime>().day();
    if day <= 1 {
        return WeatherKind::Clear;
    }
    let seed = world.resource::<crate::rng::WorldSeed>().0;
    let roll = crate::rng::splitmix64(seed ^ day.wrapping_mul(0x9E37_79B9_7F4A_7C15)) % 100;
    match roll {
        0..=34 => WeatherKind::Clear,
        35..=51 => WeatherKind::Rain,
        52..=63 => WeatherKind::Thunderstorm,
        64..=77 => WeatherKind::SpiritFog,
        78..=89 => WeatherKind::ScorchingSun,
        _ => WeatherKind::FrostWind,
    }
}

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
    /// Realm id granted upon surviving all waves of this tribulation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_realm: Option<String>,
    /// Target realm order for bolt scaling.
    #[serde(default)]
    pub realm_order: u32,
    #[serde(default)]
    pub scarlet_karma: bool,
    #[serde(default)]
    pub spawned_heart_clone: bool,
}

/// Ongoing Heavenly Tribulation storm across turns.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TribulationState {
    pub active: Option<ActiveTribulation>,
}

/// Coordinates and creature id queued for spawning during tribulation settlement.
#[derive(Resource, Debug, Clone, Default)]
pub struct PendingTribulationSpawn(pub Option<(GridPos, String)>);

pub fn mastery_tier(exp: u32) -> (u8, &'static str) {
    match exp {
        0..=49 => (0, "Initial"),
        50..=199 => (1, "Minor"),
        200..=599 => (2, "Major"),
        600..=1499 => (3, "Perfect"),
        _ => (4, "Dao"),
    }
}

/// `(exp_into_current_tier, tier_span)` for progress gauge rendering.
pub fn mastery_progress_bar(exp: u32) -> (u32, u32) {
    match exp {
        0..=49 => (exp, 50),
        50..=199 => (exp - 50, 150),
        200..=599 => (exp - 200, 400),
        600..=1499 => (exp - 600, 900),
        _ => (1500, 1500),
    }
}

pub fn golden_core_label(grade: u8) -> &'static str {
    match grade {
        1 => "Grade 1 Flawless Nine-Pattern Core",
        2 => "Grade 2 Supreme Jade Core",
        3 => "Grade 3 Heaven-Piercing Core",
        4 => "Grade 4 Upper Golden Core",
        5 => "Grade 5 True Golden Core",
        6 => "Grade 6 Balanced Core",
        7 => "Grade 7 Pale Core",
        8 => "Grade 8 Cracked Ash Core",
        _ => "Grade 9 Mottled Mortal Core",
    }
}

/// Compute permanent Golden Core quality (`1..=9`, `1` = flawless) upon condensing at Core Formation.
pub fn compute_golden_core_grade(world: &World, actor: Entity) -> u8 {
    let root_score = (root_percent(world, actor) / 3) as i32;
    let path_score = world
        .get::<ThreePaths>(actor)
        .map_or(0, |p| (p.body_stage as i32 + p.soul_stage as i32) * 6);
    let dao_total: u32 = world.get::<DaoMastery>(actor).map_or(0, |d| d.daos.values().sum());
    let dao_score = (dao_total as i32 / 4).min(25);
    let phys_score = world.get::<InnatePhysiques>(actor).map_or(0, |p| p.0.len() as i32 * 12);
    let cult = world.get::<Cultivation>(actor);
    let conviction = (cult.map_or(0, |c| c.karma.abs()) / 5).min(12);
    let demon_pen = cult.map_or(0, |c| c.heart_demon as i32 * 2 / 3);
    let tox_pen = world.get::<PillToxicity>(actor).map_or(0, |t| t.0 as i32 / 2);
    let score = root_score + path_score + dao_score + phys_score + conviction - demon_pen - tox_pen;
    match score {
        110.. => 1,
        95..=109 => 2,
        80..=94 => 3,
        66..=79 => 4,
        52..=65 => 5,
        38..=51 => 6,
        25..=37 => 7,
        12..=24 => 8,
        _ => 9,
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
    let bath_pct = crate::swimming::bathhouse_body_bonus_pct(world, actor);
    let amount = if bath_pct > 0 {
        (amount.saturating_mul(100 + bath_pct) + 50) / 100
    } else {
        amount
    };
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
        mods.speed += crate::skills::skill_level(world, e, crate::skills::SkillId::QinggongLightness) as i32 * 2;
        mods.max_hp += crate::skills::skill_level(world, e, crate::skills::SkillId::ScarBody) as i32 * 2;
        let qi_ctl_pct = 100u64 + crate::skills::skill_level(world, e, crate::skills::SkillId::QiControl) as u64 * 4;
        let mut core_qi_pct = 100u64;
        if let Some(grade) = world.get::<Cultivation>(e).and_then(|c| c.golden_core_grade) {
            let bonus = (9 - grade.clamp(1, 9) as i32).max(0);
            mods.max_hp += bonus * 4;
            mods.accuracy += bonus * 2;
            core_qi_pct += (bonus as u64) * 8;
        }
        let (limb_spd, limb_acc) = crate::meridians::limb_penalties(world, e);
        mods.speed += limb_spd;
        mods.accuracy += limb_acc;
        let (sp_hp, sp_spd, _sp_dmg, sp_acc, _sp_arm) = crate::species::stat_modifiers_for(world, e);
        let (path_hp, _path_dmg, _path_arm, path_spd) = crate::ascension_paths::tixiu_and_soul_bonuses(world, e);
        mods.max_hp += sp_hp + path_hp;
        mods.speed += sp_spd + path_spd + crate::swimming::bathhouse_speed_bonus(world, e);
        mods.accuracy += sp_acc;
        (
            (def.max_hp + mods.max_hp).max(1),
            (def.speed + mods.speed).max(10),
            (def.accuracy as i32 + mods.accuracy).clamp(0, 100) as u32,
            (def.sight_radius + mods.sight_radius).max(0),
            realm.map(|r| {
                let merid = crate::meridians::qi_capacity_percent(world, e) as u64;
                (((((r.max_qi as u64 * merid / 100) * physique_qi_pct / 100) * core_qi_pct / 100) * qi_ctl_pct) / 100) as i32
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

/// Percent of normal cultivation speed from the spirit root (supports Chimera grafted secondary root).
pub fn root_percent(world: &World, e: Entity) -> u32 {
    let reg = world.resource::<ContentRegistry>();
    let primary = world
        .get::<SpiritRoot>(e)
        .and_then(|r| reg.spirit_roots.get(&r.0))
        .map_or(100, |r| r.progress_percent);
    let chimera = world
        .get::<GraftedOrgans>(e)
        .and_then(|g| g.chimera_root.as_ref())
        .and_then(|id| reg.spirit_roots.get(id))
        .map(|r| r.progress_percent);
    match chimera {
        Some(sec) => (primary.max(sec) + primary.min(sec) / 5).min(195),
        None => primary,
    }
}

fn root_affinity(root: &crate::content::SpiritRootDef, elem: Element) -> u32 {
    let focused = !root.elements.is_empty() && (root.elements.len() <= 2 || root.mutated);
    if !focused {
        return 100;
    }
    if root.elements.contains(&elem) {
        125
    } else if root.elements.iter().any(|re| re.generates() == elem) {
        112
    } else if root.elements.iter().all(|re| re.overcomes() == elem || elem.overcomes() == *re) {
        75
    } else {
        100
    }
}

/// Focused spirit-root element resonance (+25% exact match, +12% generating, -25% opposing).
pub fn element_affinity_percent(world: &World, e: Entity, method_elem: Option<Element>) -> u32 {
    let Some(elem) = method_elem else { return 100 };
    let reg = world.resource::<ContentRegistry>();
    let primary = world
        .get::<SpiritRoot>(e)
        .and_then(|r| reg.spirit_roots.get(&r.0))
        .map_or(100, |r| root_affinity(r, elem));
    let chimera = world
        .get::<GraftedOrgans>(e)
        .and_then(|g| g.chimera_root.as_ref())
        .and_then(|id| reg.spirit_roots.get(id))
        .map_or(0, |r| root_affinity(r, elem));
    primary.max(chimera)
}

/// Attack/technique bonus percent from negative Demonic Karma when using demonic arts or blood-bound relics.
pub fn demonic_power_bonus_pct(world: &World, actor: Entity) -> i32 {
    let Some(cult) = world.get::<Cultivation>(actor) else { return 0 };
    if cult.karma > -20 {
        return 0;
    }
    let reg = world.resource::<ContentRegistry>();
    let demonic_method = matches!(cult.method.as_deref(), Some("blood_furnace_art" | "crimson_slaughter_canon"));
    let blood_relic = world.get::<Body>(actor).is_some_and(|b| {
        b.equipped().any(|item| {
            world.get::<ItemInstance>(item).is_some_and(|inst| inst.bound_to.is_some())
                || world
                    .get::<ItemKind>(item)
                    .and_then(|k| reg.items.get(&k.0))
                    .is_some_and(|d| d.tags.iter().any(|t| t == "demonic"))
        })
    });
    if demonic_method || blood_relic {
        ((-cult.karma) / 4).clamp(5, 25)
    } else {
        0
    }
}

fn dominant_element(world: &World, e: Entity) -> Option<Element> {
    let reg = world.resource::<ContentRegistry>();
    if let Some(elem) = world
        .get::<Cultivation>(e)
        .and_then(|c| c.method.as_ref())
        .and_then(|m| crate::dao_creation::resolve_method(world, m))
        .map(|m| m.element)
    {
        return Some(elem);
    }
    world
        .get::<InnatePhysiques>(e)
        .and_then(|p| p.0.iter().filter_map(|id| reg.physiques.get(id).and_then(|d| d.element)).next())
}

/// Elemental damage multiplier combining focused root, chimera root, Five-Phase cycle, Nemesis adaptation, and tile surfaces.
fn element_damage_percent(world: &World, attacker: Entity, victim: Entity, tech_elem: Option<Element>, dao: Option<&str>) -> i32 {
    let mut pct = 100i32;
    let reg = world.resource::<ContentRegistry>();
    if let Some(elem) = tech_elem {
        let primary_match = world.get::<SpiritRoot>(attacker).and_then(|r| reg.spirit_roots.get(&r.0)).is_some_and(|root| {
            (root.elements.len() <= 2 || root.mutated) && root.elements.contains(&elem)
        });
        let chimera_match = world
            .get::<GraftedOrgans>(attacker)
            .and_then(|g| g.chimera_root.as_ref())
            .and_then(|id| reg.spirit_roots.get(id))
            .is_some_and(|root| (root.elements.len() <= 2 || root.mutated) && root.elements.contains(&elem));
        if primary_match || chimera_match {
            pct += 20;
        }
        if let Some(def_elem) = dominant_element(world, victim) {
            if elem.overcomes() == def_elem {
                pct += 30;
            } else if def_elem.overcomes() == elem {
                pct -= 20;
            }
        }
        if world
            .get::<crate::nemesis::NemesisMark>(victim)
            .and_then(|m| world.resource::<crate::nemesis::NemesisBoard>().get(m.0))
            .is_some_and(|r| r.adapted_element.as_deref() == Some(elem.label()))
        {
            pct -= 50;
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
    pct.max(25)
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
    let Some(method) = cult.method.as_ref().and_then(|m| crate::dao_creation::resolve_method(world, m)) else { return false };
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
    if crate::captivity::is_sealed(world, actor) {
        return false;
    }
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
    if let Action::ChooseTechniqueEvolution(slot, choice) = action {
        match choose_technique_evolution(world, actor, slot, choice) {
            Ok(msg) | Err(msg) if is_player => push_log(world, msg),
            _ => {}
        }
        return;
    }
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
    let sealed = crate::captivity::is_sealed(world, actor);
    if sealed {
        if let Some(pos) = world.get::<GridPos>(actor).copied()
            && let Some(fac) = world.get::<Faction>(actor).map(|f| f.0.clone())
        {
            let mut q = world.query_filtered::<(&GridPos, &Faction, &DisplayName), (With<HostileAi>, Without<Dead>)>();
            if let Some((_, _, adj_name)) = q.iter(world).find(|(p, f, _)| f.0 != fac && p.chebyshev(pos) <= 1) {
                return Err(format!("Cannot meditate with {} right beside you!", adj_name.0));
            }
        }
    } else if let Some(enemy) = hostile_in_view(world, actor) {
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
    let method = cult.method.as_ref().and_then(|m| crate::dao_creation::resolve_method(world, m));
    if method.is_none() {
        return Some("You have no cultivation method; your qi has nowhere to go.".to_string());
    }
    if cult.stage < realm.last_stage() {
        return None;
    }
    let next = reg.next_realm(&cult.realm)?;
    match &method {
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

pub fn meditation_progress_rate(world: &World, actor: Entity) -> u32 {
    meditation_rates(world, actor).map_or(0, |(_, p, _, _, _)| p)
}

fn meditation_rates(world: &World, actor: Entity) -> Option<(i32, u32, i32, Option<String>, Option<Element>)> {
    let cult = world.get::<Cultivation>(actor)?;
    let reg = world.resource::<ContentRegistry>();
    let realm = reg.realms.get(&cult.realm)?;
    let method = cult.method.as_ref().and_then(|m| crate::dao_creation::resolve_method(world, m));
    let mut qi_gain = realm.qi_per_meditation + method.as_ref().map_or(0, |m| m.qi_bonus);
    let percent = method.as_ref().map_or(0, |m| m.progress_percent);
    let base = (realm.progress_per_meditation.saturating_mul(percent).saturating_add(50) / 100).max(1);
    // The spirit root scales everything; focused elemental affinity boosts matching methods.
    let root_scaled = (base.saturating_mul(root_percent(world, actor)).saturating_add(50) / 100).max(1);
    let aff = element_affinity_percent(world, actor, method.as_ref().map(|m| m.element));
    let mut progress_gain = (root_scaled.saturating_mul(aff).saturating_add(50) / 100).max(1);
    if let Some(pos) = world.get::<GridPos>(actor).copied()
        && let Some(cell) = world.resource::<SurfaceMap>().get(pos)
    {
        match cell.kind {
            SurfaceKind::SpiritVein => {
                qi_gain = (qi_gain * 2).max(qi_gain + 2);
                progress_gain = (progress_gain * 8 / 5).max(progress_gain + 1);
            }
            SurfaceKind::SpiritSpring => {
                qi_gain = (qi_gain * 3 / 2).max(qi_gain + 1);
                progress_gain = (progress_gain * 5 / 4).max(progress_gain + 1);
            }
            SurfaceKind::Water if method.as_ref().is_some_and(|m| m.element == Element::Water) => {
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
    let weather_pct = current_weather(world).meditation_percent(method.as_ref().map(|m| m.element));
    if weather_pct != 100 {
        progress_gain = ((progress_gain * weather_pct + 50) / 100).max(1);
    }
    let world_qi_pct = crate::immortal::world_qi_density_percent(world);
    if world_qi_pct != 100 {
        qi_gain = ((qi_gain * world_qi_pct as i32 + 50) / 100).max(1);
        progress_gain = ((progress_gain * world_qi_pct + 50) / 100).max(1);
    }
    if let Some(pos) = world.get::<GridPos>(actor).copied() {
        let (fs_qi, fs_pct) = crate::dongfu::meditation_feng_shui_bonus(world, pos);
        qi_gain = (qi_gain + fs_qi).max(1);
        if fs_pct != 0 {
            progress_gain = (((progress_gain as i32 * (100 + fs_pct)).max(50) as u32) + 50) / 100;
        }
        if let Some(st) = world.get::<crate::species::NonHumanState>(actor) {
            if st.species == crate::species::PlayableSpecies::PlantSpirit && st.rooted {
                progress_gain = (progress_gain * 140 + 50) / 100;
            } else if st.species == crate::species::PlayableSpecies::YinGhost {
                let floor = world.resource::<crate::dungeon::Dungeon>().floor;
                let tod = world.resource::<crate::systems::GameTime>().time_of_day();
                if floor > 0 || matches!(tod, crate::systems::TimeOfDay::Night | crate::systems::TimeOfDay::Dusk) {
                    progress_gain = (progress_gain * 135 + 50) / 100;
                }
            }
        }
    }
    let bath_pct = crate::swimming::bathhouse_meditation_bonus_pct(world, actor);
    if bath_pct > 0 {
        qi_gain += 1;
        progress_gain = (progress_gain * (100 + bath_pct) + 50) / 100;
    }
    Some((qi_gain, progress_gain, realm.meditation_hp_regen, cult.method.clone(), method.map(|m| m.element)))
}

pub fn handle_meditated(world: &mut World, actor: Entity) {
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    if world.get::<Meditating>(actor).is_none() {
        world.entity_mut(actor).insert(Meditating);
        if is_player {
            push_log(world, "You sit cross-legged and begin to circulate your qi.");
        }
    }
    let Some((qi_gain, progress_gain, hp_regen, method_id, method_elem)) = meditation_rates(world, actor) else {
        return;
    };
    let before = meditation_snapshot(world, actor);
    if let Some(seal_msg) = crate::captivity::erode_seal_on_meditate(world, actor) {
        push_log_seen(world, &[actor], seal_msg);
        if !crate::captivity::is_sealed(world, actor) {
            world.entity_mut(actor).remove::<Meditating>();
        }
        return;
    }
    let standing_surface = world.get::<GridPos>(actor).copied().and_then(|p| world.resource::<SurfaceMap>().get(p).map(|c| c.kind));
    let actor_karma = world.get::<Cultivation>(actor).map_or(0, |c| c.karma);

    let qi_full = world.get::<Qi>(actor).is_none_or(|q| q.current >= q.max);
    if !qi_full {
        if let Some(mut qi) = world.get_mut::<Qi>(actor) {
            qi.current = (qi.current.saturating_add(qi_gain.max(0))).min(qi.max);
        }
        crate::skills::practice(world, actor, crate::skills::SkillId::QiControl, 1);
    } else if can_progress(world, actor) {
        crate::skills::practice(world, actor, crate::skills::SkillId::QiControl, 1);
        crate::skills::practice(world, actor, crate::skills::SkillId::HeartCalm, 1);
        if is_player
            && matches!(current_weather(world), WeatherKind::Thunderstorm | WeatherKind::SpiritFog)
            && world.resource_mut::<SimRng>().chance(15)
        {
            crate::skills::trigger_fortuitous_encounter(
                world,
                actor,
                crate::skills::FortuitousTrigger::StormMeditation,
            );
        }
        let bonus_gain = if crate::family::has_dual_cultivation_partner(world, actor) {
            let fidelity = world.get::<StableId>(actor).is_some_and(|sid| {
                world
                    .resource::<crate::oaths::OathLedger>()
                    .active_fidelity_partner(sid.0, world.resource::<crate::systems::GameTime>().day() as u32)
                    .is_some()
            });
            if fidelity {
                (progress_gain * 7 / 4).max(progress_gain + 2)
            } else {
                (progress_gain * 3 / 2).max(progress_gain + 1)
            }
        } else {
            progress_gain
        };
        add_progress(world, actor, bonus_gain);
        gain_soul_exp(world, actor, 1);
        let on_vein = standing_surface == Some(SurfaceKind::SpiritVein);
        let on_spring = standing_surface == Some(SurfaceKind::SpiritSpring);
        if method_id.as_deref() != Some("rustic_breathing") || on_spring || on_vein {
            let base_chance = if on_vein { 12 } else if on_spring { 8 } else { 2 };
            let chance = base_chance + if actor_karma >= 30 { 2 } else { 0 };
            if world.resource_mut::<SimRng>().chance(chance) {
                trigger_enlightenment(world, actor, method_elem);
            }
        }
    }
    crate::dongfu::tick_feng_shui_exposure(world, actor, true);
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
    let method = cult.method.as_ref().and_then(|m| crate::dao_creation::resolve_method(world, m))?;
    let soul_resist = world.get::<ThreePaths>(actor).map_or(0, |p| p.soul_stage as i32 * 3);
    let demon_penalty = (cult.heart_demon as i32 / 2 - soul_resist).max(0);
    let core_bonus = cult.golden_core_grade.map_or(0, |g| (5 - g as i32) * 3);
    let method_bonus = if cult.karma <= -20 && method.breakthrough_bonus < 0 {
        method.breakthrough_bonus / 2
    } else {
        method.breakthrough_bonus
    };
    let chance = realm.breakthrough_chance as i32 + method_bonus + core_bonus + cult.breakthrough_aid - demon_penalty;
    Some(chance.clamp(reg.rules.breakthrough_min_chance, reg.rules.breakthrough_max_chance) as u32)
}

fn validate_breakthrough(world: &mut World, actor: Entity) -> Result<(), String> {
    if crate::captivity::is_sealed(world, actor) {
        return Err("Silver meridian-sealing needles lock your dantian!".to_string());
    }
    if world.resource::<TribulationState>().active.is_some() {
        return Err("A Heavenly Tribulation is already descending upon this realm!".to_string());
    }
    let cult = world.get::<Cultivation>(actor).ok_or("You don't know how to cultivate.")?.clone();
    let (realm, next) = {
        let reg = world.resource::<ContentRegistry>();
        let realm = reg.realms.get(&cult.realm).cloned().ok_or("Your realm is unknown.")?;
        let next = reg.next_realm(&cult.realm).cloned().ok_or("There is no higher realm known to you.")?;
        let method = cult.method.as_ref().and_then(|m| crate::dao_creation::resolve_method(world, m));
        let cap = method.as_ref().and_then(|m| reg.realms.get(&m.max_realm)).map_or(0, |r| r.order);
        match method {
            None => return Err("You need a cultivation method to break through.".to_string()),
            Some(m) if next.order > cap => {
                return Err(format!("Your {} cannot take you to {}. Find a better manual.", m.name, next.name));
            }
            _ => {}
        }
        (realm, next)
    };
    if cult.stage < realm.last_stage() || cult.progress < realm.progress_per_stage {
        return Err(format!(
            "You are not ready: {} ({}/{}).",
            realm.stage_label(cult.stage),
            cult.progress,
            realm.progress_per_stage
        ));
    }
    if next.order >= 5 {
        let total_dao: u32 = world.get::<DaoMastery>(actor).map_or(0, |d| d.daos.values().sum());
        let need_dao = (next.order - 4) * 25;
        if total_dao < need_dao {
            return Err(format!(
                "Comprehend at least {need_dao} total Dao before breaking through to {} ({total_dao}/{need_dao}).",
                next.name
            ));
        }
        if cult.heart_demon >= 85 {
            return Err(format!(
                "Your heart demons ({}) threaten to devour your Dao! Purge them below 85 first.",
                cult.heart_demon
            ));
        }
    }
    if world.get::<Qi>(actor).is_some_and(|q| q.current < q.max) {
        return Err("Your dantian must be full of qi before you break through.".to_string());
    }
    if realm.tribulation_waves == 0
        && let Some(enemy) = hostile_in_view(world, actor)
    {
        return Err(format!("Not with the {enemy} watching!"));
    }
    Ok(())
}

fn complete_realm_promotion(world: &mut World, actor: Entity, next_id: &str) {
    let next_name = world
        .resource::<ContentRegistry>()
        .realms
        .get(next_id)
        .map_or_else(|| next_id.to_string(), |r| r.name.clone());
    let (who, is_player) = label(world, actor);
    let core_grade = (next_id == "core_formation"
        && world.get::<Cultivation>(actor).is_some_and(|c| c.golden_core_grade.is_none()))
    .then(|| compute_golden_core_grade(world, actor));

    let upgrade_method = if next_id == "true_immortal" {
        let reg = world.resource::<ContentRegistry>();
        let cap_low = world
            .get::<Cultivation>(actor)
            .and_then(|c| c.method.as_ref())
            .and_then(|m| reg.methods.get(m))
            .and_then(|m| reg.realms.get(&m.max_realm))
            .is_none_or(|r| r.tier == crate::content::Tier::Mortal);
        cap_low && reg.methods.contains_key("empyrean_monarch_canon")
    } else {
        false
    };

    if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
        cult.realm = next_id.to_string();
        cult.stage = 0;
        cult.progress = 0;
        if let Some(grade) = core_grade {
            cult.golden_core_grade = Some(grade);
        }
        if upgrade_method {
            cult.method = Some("empyrean_monarch_canon".to_string());
        }
    }
    if let Some(grade) = core_grade {
        push_log_seen(world, &[actor], format!("Your qi condenses into a {}!", golden_core_label(grade)));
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
    let hp_before = world.get::<Health>(actor).map_or(0, |h| h.max);
    let qi_before = world.get::<Qi>(actor).map_or(0, |q| q.max);
    let atk_before = world.get::<Combat>(actor).map_or(0, |c| c.damage.max);
    let arm_before = world.get::<Combat>(actor).map_or(0, |c| c.armor);
    recompute_stats(world, actor);
    if let Some(mut h) = world.get_mut::<Health>(actor) {
        h.current = h.max;
    }
    if let Some(mut q) = world.get_mut::<Qi>(actor) {
        q.current = q.max;
    }
    let hp_after = world.get::<Health>(actor).map_or(hp_before, |h| h.max);
    let qi_after = world.get::<Qi>(actor).map_or(qi_before, |q| q.max);
    let atk_after = world.get::<Combat>(actor).map_or(atk_before, |c| c.damage.max);
    let arm_after = world.get::<Combat>(actor).map_or(arm_before, |c| c.armor);
    let lifespan_yrs = world
        .resource::<ContentRegistry>()
        .realms
        .get(next_id)
        .map_or(0, |r| r.lifespan);
    if next_id == "true_immortal" && is_player {
        let karma = world.get::<Cultivation>(actor).map_or(0, |c| c.karma);
        let karma_merit = (karma.max(0) / 2).min(50);
        let mut imm = world.resource_mut::<crate::immortal::ImmortalState>();
        if !imm.ascended {
            imm.ascended = true;
            imm.merit += 25 + karma_merit;
        }
    }
    let text = if is_player {
        format!("Heaven and earth qi floods your meridians. You have broken through to {next_name}!")
    } else {
        format!("{} breaks through to {next_name}!", capitalize(&who))
    };
    push_log_seen(world, &[actor], text);
    if is_player {
        crate::duels::record_deed(world, &format!("broke through to {next_name}"));
        let mut lines = vec![
            format!("Max HP: {hp_before} -> {hp_after} (+{})", hp_after - hp_before),
            format!("Max Qi: {qi_before} -> {qi_after} (+{})", qi_after - qi_before),
            format!("Attack Power: {atk_before} -> {atk_after} (+{})", atk_after - atk_before),
            format!("Defense / Armor: {arm_before} -> {arm_after} (+{})", arm_after - arm_before),
        ];
        if lifespan_yrs > 0 {
            lines.push(format!("Lifespan Ceiling: ~{lifespan_yrs} years"));
        }
        let mut badges = vec![next_name.clone()];
        if let Some(grade) = core_grade {
            lines.push(format!("Golden Core Formed: {}", golden_core_label(grade)));
            badges.push(golden_core_label(grade).to_string());
        }
        if let Some(mut queue) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
            queue.push_scene(crate::scene_popups::ScenePopupData {
                kind: "breakthrough".to_string(),
                icon: "qi".to_string(),
                title: format!("Breakthrough: {next_name}"),
                subtitle: "Heaven & Earth Qi Resonate".to_string(),
                flavor: "Old bottlenecks shatter like winter ice as spiritual qi pours through every opened meridian."
                    .to_string(),
                lines,
                badges,
            });
        }
    }
}

impl crate::sim::Simulation {
    /// Run chunked meditation (`1`, `1 Day`, `7 Days`, or `Until Bottleneck`), stopping
    /// immediately on hostile sighting, low HP (<20%), enlightenment, or bottleneck.
    /// Records a single compact `ReplayCommand::MeditateChunk` for deterministic replay.
    pub fn meditate_chunk(&mut self, max_turns: u32) -> Result<String, String> {
        self.meditate_chunk_inner(max_turns, true)
    }

    pub(crate) fn meditate_chunk_inner(&mut self, max_turns: u32, record_replay: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active cultivator.")?;
        if let Some(enemy) = hostile_in_view(self.world_mut(), player) {
            return Err(format!("Cannot meditate with {enemy} in sight!"));
        }
        let steps = max_turns.clamp(1, 2500);
        let qi_start = self.world().get::<Qi>(player).map_or(0, |q| q.current);
        let prog_start = self.world().get::<Cultivation>(player).map_or(0, |c| c.progress);
        let stage_start = self.world().get::<Cultivation>(player).map_or(0, |c| c.stage);
        let realm_start = self.world().get::<Cultivation>(player).map_or_else(String::new, |c| c.realm.clone());
        let ticks_start = self.world().resource::<crate::systems::GameTime>().ticks;

        let saved_replay = self.take_replay_log();
        let mut ran = 0u32;
        let mut stop_reason = "completed";
        for _ in 0..steps {
            let Some(p) = self.player() else {
                stop_reason = "lost protagonist";
                break;
            };
            if self.world().get::<Dead>(p).is_some() {
                stop_reason = "fallen";
                break;
            }
            if steps > 1 && validate_breakthrough(self.world_mut(), p).is_ok() {
                stop_reason = "bottleneck reached — ready for Breakthrough!";
                break;
            }
            if steps > 1 && hostile_in_view(self.world_mut(), p).is_some() {
                stop_reason = "hostile spotted!";
                break;
            }
            if steps > 1
                && self
                    .world()
                    .get::<Health>(p)
                    .is_some_and(|h| h.current * 5 < h.max.max(1))
            {
                stop_reason = "low HP (<20%)";
                break;
            }
            if let Err(why) = validate_meditate(self.world_mut(), p) {
                if ran == 0 {
                    self.restore_replay_log(saved_replay);
                    return Err(why);
                }
                stop_reason = "interrupted";
                break;
            }
            self.submit(crate::Action::Meditate);
            let _ = self.advance_interactive_cycle();
            ran += 1;
        }
        self.replay_cancel_auto();
        self.restore_replay_log(saved_replay);

        let Some(p_after) = self.player() else {
            return Ok("Meditation ended.".to_string());
        };
        let qi_end = self.world().get::<Qi>(p_after).map_or(qi_start, |q| q.current);
        let prog_end = self.world().get::<Cultivation>(p_after).map_or(prog_start, |c| c.progress);
        let stage_end = self.world().get::<Cultivation>(p_after).map_or(stage_start, |c| c.stage);
        let realm_end = self.world().get::<Cultivation>(p_after).map_or_else(String::new, |c| c.realm.clone());
        let ticks_elapsed = self
            .world()
            .resource::<crate::systems::GameTime>()
            .ticks
            .saturating_sub(ticks_start);
        let days = ticks_elapsed / crate::systems::TICKS_PER_DAY;
        let qi_delta = qi_end - qi_start;
        let prog_delta = prog_end as i64 - prog_start as i64;
        let stage_note = if realm_end != realm_start || stage_end != stage_start {
            " · Realm/Stage advanced!"
        } else {
            ""
        };
        let msg = if days > 0 {
            format!("Meditated {days}d ({ran}t): Qi {qi_delta:+}, Progress {prog_delta:+}{stage_note} [{stop_reason}]")
        } else {
            format!("Meditated {ran}t: Qi {qi_delta:+}, Progress {prog_delta:+}{stage_note} [{stop_reason}]")
        };
        if record_replay {
            self.push_replay(crate::save::ReplayCommand::MeditateChunk(max_turns));
        }
        if ran > 0 {
            let ppos = self.player_pos().unwrap_or(GridPos::new(0, 0));
            self.world_mut()
                .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                .push_floating(ppos, format!("Qi {qi_delta:+}"), "qi");
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}

pub fn handle_breakthrough(world: &mut World, actor: Entity) {
    if validate_breakthrough(world, actor).is_err() {
        return;
    }
    if world.get::<DirectPlayerControl>(actor).is_some() {
        crate::tutorial::mark_milestone(world, crate::tutorial::MS_BREAKTHROUGH_ATTEMPTED);
    }
    let chance = breakthrough_chance(world, actor).unwrap_or(5);
    let (next_id, next_name, next_order, deviation_chance, deviation_pool, tribulation_waves, actor_karma) = {
        let cult = world.get::<Cultivation>(actor).expect("validated");
        let reg = world.resource::<ContentRegistry>();
        let realm = &reg.realms[&cult.realm];
        let next = reg.next_realm(&cult.realm).expect("validated");
        let owned = world.get::<Mutations>(actor).map(|m| m.0.clone()).unwrap_or_default();
        let pool: Vec<String> = realm.deviation_mutations.iter().filter(|m| !owned.contains(m)).cloned().collect();
        (
            next.id.clone(),
            next.name.clone(),
            next.order,
            realm.deviation_chance,
            pool,
            realm.tribulation_waves,
            cult.karma,
        )
    };
    let (who, is_player) = label(world, actor);
    let success = world.resource_mut::<SimRng>().chance(chance);
    if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
        cult.breakthrough_aid = 0;
    }

    if success {
        if tribulation_waves > 0 {
            push_log_seen(
                world,
                &[actor],
                if is_player {
                    format!("Your bottleneck yields toward {next_name} — survive the Heavenly Tribulation to seal your realm!")
                } else {
                    format!("{} summons a Heavenly Tribulation toward {next_name}!", capitalize(&who))
                },
            );
            start_tribulation(world, actor, tribulation_waves, actor_karma, Some(next_id), next_order);
        } else {
            complete_realm_promotion(world, actor, &next_id);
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

fn pick_strike_cells(world: &mut World, center: GridPos, target_entity: Option<Entity>) -> Vec<GridPos> {
    let trespassers: Vec<GridPos> = {
        let mut q = world.query_filtered::<(Entity, &GridPos), (With<Health>, Without<Dead>)>();
        q.iter(world)
            .filter(|(e, p)| Some(*e) != target_entity && center.chebyshev(**p) <= 3)
            .map(|(_, p)| *p)
            .take(2)
            .collect()
    };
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
    for p in trespassers {
        if !strikes.contains(&p) {
            strikes.push(p);
        }
    }
    for _ in 0..3 {
        if strikes.len() >= 4 {
            break;
        }
        if let Some(p) = world.resource_mut::<SimRng>().pick_weighted(&candidates, |_| 1).copied()
            && !strikes.contains(&p)
        {
            strikes.push(p);
        }
    }
    strikes
}

fn consume_sacrificial_tribulation_item(world: &mut World, victim: Entity) -> Option<String> {
    let reg = world.resource::<ContentRegistry>();
    let mut candidate: Option<(Entity, String, bool)> = None;
    if let Some(inv) = world.get::<Inventory>(victim) {
        for &item in &inv.items {
            if let Some(kind) = world.get::<ItemKind>(item)
                && let Some(def) = reg.items.get(&kind.0)
                && def.tags.iter().any(|t| t == "sacrificial_tribulation")
            {
                candidate = Some((item, def.name.clone(), false));
                break;
            }
        }
    }
    if candidate.is_none()
        && let Some(body) = world.get::<Body>(victim)
    {
        for item in body.equipped() {
            if let Some(kind) = world.get::<ItemKind>(item)
                && let Some(def) = reg.items.get(&kind.0)
                && def.tags.iter().any(|t| t == "sacrificial_tribulation")
            {
                candidate = Some((item, def.name.clone(), true));
                break;
            }
        }
    }
    let (item, name, equipped) = candidate?;
    if equipped {
        if let Some(mut body) = world.get_mut::<Body>(victim) {
            for part in &mut body.parts {
                if part.equipped == Some(item) {
                    part.equipped = None;
                }
            }
        }
    } else if let Some(mut inv) = world.get_mut::<Inventory>(victim) {
        inv.items.retain(|e| *e != item);
    }
    let _ = world.despawn(item);
    Some(name)
}

/// Start a multi-wave Heavenly Tribulation storm around `actor`.
pub fn start_tribulation(
    world: &mut World,
    actor: Entity,
    base_waves: u8,
    karma: i32,
    pending_realm: Option<String>,
    realm_order: u32,
) {
    let Some(sid) = world.get::<StableId>(actor).map(|s| s.0) else { return };
    let Some(pos) = world.get::<GridPos>(actor).copied() else { return };
    let extra = if karma <= -60 {
        2
    } else if karma <= -20 {
        1
    } else {
        0
    };
    let scarlet_karma = karma <= -20;
    let total_waves = base_waves.saturating_add(extra);
    let strikes = pick_strike_cells(world, pos, Some(actor));
    world.resource_mut::<TribulationState>().active = Some(ActiveTribulation {
        target_id: sid,
        waves_left: total_waves,
        waves_done: 0,
        strikes,
        spawn_avatar: total_waves >= 2 || scarlet_karma,
        delay_ticks: 1,
        pending_realm,
        realm_order,
        scarlet_karma,
        spawned_heart_clone: false,
    });
    let cloud_desc = if scarlet_karma { "Scarlet Karma thunderclouds" } else { "Dark thunderclouds" };
    push_log_seen(
        world,
        &[actor],
        format!("{cloud_desc} gather overhead — {total_waves} waves of Heavenly Tribulation descend!"),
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
    let mut base_dmg = 6 + active.realm_order.saturating_sub(3) as i32 * 4 + active.waves_done as i32 * 3;
    if active.scarlet_karma {
        base_dmg = base_dmg * 125 / 100;
    }
    let strike_set: BTreeSet<GridPos> = strikes.iter().copied().collect();
    let hit_targets: Vec<Entity> = {
        let mut q = world.query_filtered::<(Entity, &GridPos), (With<Health>, Without<Dead>)>();
        q.iter(world).filter(|(_, p)| strike_set.contains(*p)).map(|(e, _)| e).collect()
    };
    let target_entity = world
        .resource::<crate::social::StableIndex>()
        .get(StableId(active.target_id))
        .filter(|e| world.get::<Dead>(*e).is_none());

    for &p in &strikes {
        crate::surfaces::place_surface(world, p, SurfaceKind::Fire, Some(3));
    }
    for victim in &hit_targets {
        let vpos = world.get::<GridPos>(*victim).copied().unwrap_or_default();
        let rod_pct = crate::crafts::absorb_lightning_rod_at(world, vpos);
        let marrow_lv = crate::skills::skill_level(world, *victim, crate::skills::SkillId::ThunderMarrow) as i32;
        let marrow_pct = (marrow_lv * 5).min(40);
        let red_pct = (rod_pct + marrow_pct).min(85);
        let mut eff_dmg = ((base_dmg * (100 - red_pct)) / 100).max(1);
        let is_trespasser = Some(*victim) != target_entity;
        let mut notes: Vec<String> = Vec::new();
        if rod_pct > 0 {
            notes.push("Lightning Rod grounded".to_string());
        }
        let source = if is_trespasser {
            eff_dmg = (eff_dmg * 135 / 100).max(1);
            notes.push("Trespasser Wrath!".to_string());
            if let (Some(te), Some(vic_sid)) = (target_entity, world.get::<StableId>(*victim).map(|s| s.0))
                && let Some(te_sid) = world.get::<StableId>(te).map(|s| s.0)
                && world
                    .resource::<crate::oaths::OathLedger>()
                    .has_non_aggression(te_sid, vic_sid, world.resource::<crate::systems::GameTime>().day() as u32)
            {
                notes.push("Literal 'own-hand' Oath holds".to_string());
            }
            target_entity
        } else {
            let karma = world.get::<Cultivation>(*victim).map_or(0, |c| c.karma);
            if karma >= 20 {
                let shield = (karma / 4).clamp(5, 30);
                eff_dmg = (eff_dmg - shield).max(1);
                notes.push(format!("Golden Merit -{shield}"));
            }
            let court_blessing = world.get::<DirectPlayerControl>(*victim).is_some()
                && world.resource::<crate::immortal::ImmortalState>().tribulation_blessings > 0;
            if court_blessing {
                eff_dmg = (eff_dmg * 75 / 100).max(1);
                notes.push("Rigged Court Thunder-Ward -25%".to_string());
            }
            if let Some(ward_name) = consume_sacrificial_tribulation_item(world, *victim) {
                eff_dmg = (eff_dmg / 4).max(1);
                notes.push(format!("{ward_name} shattered"));
            }
            None
        };
        let (who, is_player) = label(world, *victim);
        let suffix = if notes.is_empty() { String::new() } else { format!(" [{}]", notes.join(", ")) };
        let msg = if is_player {
            format!("Tribulation lightning strikes you for {eff_dmg} damage!{suffix}")
        } else {
            format!("Tribulation lightning strikes {} for {eff_dmg} damage!{suffix}", capitalize(&who))
        };
        push_log_seen(world, &[*victim], msg);
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: *victim, source, amount: eff_dmg });
        crate::skills::practice(world, *victim, crate::skills::SkillId::ThunderMarrow, 1);
    }
    if hit_targets.is_empty() && !strikes.is_empty() {
        push_log(world, "A bolt of tribulation lightning shatters the stone beside you.");
    }

    if active.waves_left <= 1 {
        if let Some(te) = target_entity {
            if let Some(next_id) = active.pending_realm.take() {
                complete_realm_promotion(world, te, &next_id);
            }
            if active.spawn_avatar
                && !active.spawned_heart_clone
                && let Some(pos) = world.get::<GridPos>(te).copied()
            {
                let spot = Direction::ALL
                    .iter()
                    .map(|d| pos.step(*d))
                    .find(|p| world.resource::<TileMap>().is_walkable(*p))
                    .unwrap_or(pos);
                world.resource_mut::<PendingTribulationSpawn>().0 = Some((spot, "tribulation_lightning_spirit".to_string()));
            }
            gain_body_exp(world, te, 20);
            gain_soul_exp(world, te, 20);
            if let Some(mut cult) = world.get_mut::<Cultivation>(te) {
                cult.heart_demon = cult.heart_demon.saturating_sub(10);
            }
            push_log_seen(world, &[te], "The thunderclouds part — Heaven's lightning tempers your body and soul!");
            if world.get::<DirectPlayerControl>(te).is_some() {
                crate::duels::record_deed(world, "defied Heaven's Tribulation lightning");
            }
        }
        return;
    }

    if !active.spawned_heart_clone
        && let Some(te) = target_entity
        && world.get::<Cultivation>(te).is_some_and(|c| c.heart_demon >= 30)
        && let Some(pos) = world.get::<GridPos>(te).copied()
    {
        active.spawned_heart_clone = true;
        let spot = Direction::ALL
            .iter()
            .map(|d| pos.step(*d))
            .find(|p| world.resource::<TileMap>().is_walkable(*p))
            .unwrap_or(pos);
        world.resource_mut::<PendingTribulationSpawn>().0 = Some((spot, "heart_demon_shadow".to_string()));
        push_log_seen(world, &[te], "Your heart demons tear free and manifest in the storm!");
    }

    active.waves_left -= 1;
    active.waves_done += 1;
    let center = target_entity
        .and_then(|te| world.get::<GridPos>(te).copied())
        .or_else(|| strikes.first().copied())
        .unwrap_or_default();
    active.strikes = pick_strike_cells(world, center, target_entity);
    world.resource_mut::<TribulationState>().active = Some(active);
}

// ---------------------------------------------------------------------------
// Techniques
// ---------------------------------------------------------------------------

fn technique_at(world: &World, actor: Entity, slot: u8) -> Option<crate::content::TechniqueDef> {
    let id = world.get::<Techniques>(actor)?.0.get(slot as usize)?.clone();
    crate::dao_creation::resolve_technique(world, &id)
}

fn realm_order(world: &World, actor: Entity) -> u32 {
    let reg = world.resource::<ContentRegistry>();
    world.get::<Cultivation>(actor).and_then(|c| reg.realms.get(&c.realm)).map_or(0, |r| r.order)
}

fn living_blocker_at(world: &mut World, pos: GridPos, except: Entity) -> Option<Entity> {
    let mut q = world.query_filtered::<(Entity, &GridPos), (With<BlocksMovement>, Without<Dead>)>();
    q.iter(world).find(|(e, p)| **p == pos && *e != except).map(|(e, _)| e)
}

fn chosen_evolution<'a>(
    world: &World,
    actor: Entity,
    tech: &'a crate::content::TechniqueDef,
) -> Option<&'a crate::content::TechniqueEvolutionDef> {
    let evo_id = world.get::<DaoMastery>(actor)?.evolutions.get(&tech.id)?;
    tech.evolutions.iter().find(|e| &e.id == evo_id)
}

pub fn choose_technique_evolution(world: &mut World, actor: Entity, slot: u8, choice: u8) -> Result<String, String> {
    let tech = technique_at(world, actor, slot).ok_or("No technique in that slot.")?;
    if tech.evolutions.is_empty() {
        return Err(format!("{} has no further Dao branches.", tech.name));
    }
    let exp = world.get::<DaoMastery>(actor).and_then(|d| d.techniques.get(&tech.id).copied()).unwrap_or(0);
    if mastery_tier(exp).0 < 4 {
        return Err(format!("Reach Tier 4 Dao Mastery ({exp}/1500) with {} first.", tech.name));
    }
    if world
        .get::<DaoMastery>(actor)
        .is_some_and(|d| d.evolutions.contains_key(&tech.id))
    {
        return Err(format!("{} has already crystallized its Dao evolution.", tech.name));
    }
    let evo = tech.evolutions.get(choice as usize).ok_or("Invalid evolution branch.")?;
    if world.get::<DaoMastery>(actor).is_none() {
        world.entity_mut(actor).insert(DaoMastery::default());
    }
    if let Some(mut dm) = world.get_mut::<DaoMastery>(actor) {
        dm.evolutions.insert(tech.id.clone(), evo.id.clone());
    }
    Ok(format!("{} undergoes Dao Metamorphosis -> {}! ({})", tech.name, evo.name, evo.description))
}

pub fn technique_range(world: &World, actor: Entity, tech: &crate::content::TechniqueDef) -> i32 {
    (tech.range + chosen_evolution(world, actor, tech).map_or(0, |e| e.range_bonus)).max(1)
}

/// Why `actor` can't use technique `slot` on `target` right now (`Ok` if it can).
pub fn technique_usable(world: &mut World, actor: Entity, slot: u8, target: GridPos) -> Result<(), String> {
    if crate::captivity::is_sealed(world, actor) {
        return Err("Silver meridian-sealing needles lock your dantian!".to_string());
    }
    if crate::sealing::is_suppressed_by_sealing_array(world, actor) {
        return Err("Sealing Array runes crush your dantian qi — techniques cannot form!".to_string());
    }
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
    let range = technique_range(world, actor, &tech);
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
            if target == pos || pos.chebyshev(target) > range {
                return Err(format!("{} reaches {range} cells.", tech.name));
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
            if target == pos || pos.chebyshev(target) > range {
                return Err(format!("{} reaches {range} cells.", tech.name));
            }
            if !sees
                || !world.resource::<TileMap>().is_walkable(target)
                || living_blocker_at(world, target, actor).is_some()
                || crate::captivity::blocks_prison_door(world, actor, target).is_some()
            {
                return Err("You can't land there.".to_string());
            }
        }
    }
    Ok(())
}

fn validate_technique(world: &mut World, actor: Entity, slot: u8, target: GridPos) -> Result<(), String> {
    technique_usable(world, actor, slot, target)
}

/// Display name of a technique for `actor`, switching to chosen branch or `evolved_name` at Dao mastery (tier 4).
pub fn technique_display_name(world: &World, actor: Entity, tech: &crate::content::TechniqueDef) -> String {
    if let Some(evo) = chosen_evolution(world, actor, tech) {
        return evo.name.clone();
    }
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
    let mut base_cost = if mastery_tier(exp).0 >= 3 { (tech.qi_cost - 1).max(1) } else { tech.qi_cost };
    if let Some(evo) = chosen_evolution(world, actor, tech) {
        base_cost = (base_cost - evo.qi_discount).max(1);
    }
    let blocked = tech
        .meridian
        .as_ref()
        .and_then(|part| crate::meridians::part_condition(world, actor, part))
        .is_some_and(|(_, c)| c == PartCondition::Blocked);
    let final_cost = if blocked {
        let percent = world.resource::<ContentRegistry>().rules.blocked_technique_cost_percent as i32;
        (base_cost * percent + 99) / 100
    } else {
        base_cost
    };
    final_cost + crate::mortal_empire::longqi_qi_cost_surcharge(world, actor, final_cost)
}

fn technique_power_percent(world: &World, actor: Entity, tech: &crate::content::TechniqueDef) -> i32 {
    let dm = world.get::<DaoMastery>(actor);
    let t_exp = dm.and_then(|d| d.techniques.get(&tech.id).copied()).unwrap_or(0);
    let tier = mastery_tier(t_exp).0 as i32;
    let dao_pts = tech.dao.as_ref().and_then(|id| dm.and_then(|d| d.daos.get(id).copied())).unwrap_or(0) as i32;
    let evo_bonus = chosen_evolution(world, actor, tech).map_or(0, |e| e.power_bonus_pct);
    let rev_bonus = if world.get::<QiMishap>(actor).is_some_and(|m| m.reversed_turns > 0) { 35 } else { 0 };
    let qi_skill_bonus = crate::skills::skill_level(world, actor, crate::skills::SkillId::QiControl) as i32 * 3;
    100 + tier * 12 + (dao_pts / 25) * 3 + evo_bonus + demonic_power_bonus_pct(world, actor) + rev_bonus + qi_skill_bonus
}

fn technique_hit(world: &mut World, actor: Entity, victim: Entity, tech: &crate::content::TechniqueDef) {
    crate::oaths::check_direct_harm_oath_violation(world, actor, victim);
    let tech_name = technique_display_name(world, actor, tech);
    let damage = tech.damage.expect("validated content");
    let evo = chosen_evolution(world, actor, tech).cloned();
    let evo_acc = evo.as_ref().map_or(0, |e| e.accuracy_bonus);
    let evo_special = evo.as_ref().and_then(|e| e.special.clone());
    let accuracy = (world.get::<Combat>(actor).map_or(50, |c| c.accuracy) as i32 + tech.accuracy_bonus + evo_acc)
        .clamp(5, 100) as u32;
    let mut armor = total_armor(world, victim);
    if evo_special.as_deref() == Some("pierce_armor") {
        armor /= 2;
    }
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
        crate::dao_creation::apply_technique_flaws(world, actor, &tech.id, true);
    } else if roll == 0 {
        push_log_seen(world, &[actor, victim], format!("{tech_name} glances off {victim_name}."));
        crate::dao_creation::apply_technique_flaws(world, actor, &tech.id, false);
    } else {
        push_log_seen(world, &[actor, victim], format!("{tech_name} hits {victim_name} for {roll} damage!"));
        crate::dao_creation::apply_technique_flaws(world, actor, &tech.id, false);
        if let Some(elem) = tech.element {
            let adapted = world
                .get::<crate::nemesis::NemesisMark>(victim)
                .and_then(|m| world.resource::<crate::nemesis::NemesisBoard>().get(m.0))
                .is_some_and(|r| r.adapted_element.as_deref() == Some(elem.label()));
            if adapted {
                push_log_seen(
                    world,
                    &[actor, victim],
                    format!("{}'s {}-warded body shrugs off half the force!", capitalize(&victim_name), elem.label()),
                );
            }
            match world.get_mut::<ElementalDamageTaken>(victim) {
                Some(mut track) => *track.0.entry(elem.label().to_string()).or_insert(0) += roll,
                None => {
                    let mut m = std::collections::BTreeMap::new();
                    m.insert(elem.label().to_string(), roll);
                    world.entity_mut(victim).insert(ElementalDamageTaken(m));
                }
            }
        }
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: victim, source: Some(actor), amount: roll });
        record_technique_practice(world, actor, &tech.id, tech.dao.as_deref(), 12, 3);
        match evo_special.as_deref() {
            Some("burn") => {
                if let Some(p) = vpos {
                    crate::surfaces::place_surface(world, p, SurfaceKind::Fire, Some(3));
                    push_log_seen(world, &[actor, victim], format!("True fire clings to {victim_name}, igniting the ground!"));
                }
            }
            Some("freeze") => {
                if let Some(mut energy) = world.get_mut::<Energy>(victim) {
                    energy.current -= 40;
                    push_log_seen(world, &[actor, victim], format!("Glacial qi freezes {victim_name}'s steps!"));
                }
            }
            Some("knockback") => {
                if let (Some(apos), Some(vp)) = (world.get::<GridPos>(actor).copied(), vpos) {
                    let step = GridPos::new(vp.x + (vp.x - apos.x).signum(), vp.y + (vp.y - apos.y).signum());
                    if step != vp
                        && world.resource::<TileMap>().is_walkable(step)
                        && living_blocker_at(world, step, victim).is_none()
                        && let Some(mut vp_mut) = world.get_mut::<GridPos>(victim)
                    {
                        *vp_mut = step;
                        push_log_seen(world, &[actor, victim], format!("{victim_name} is hurled back by the shockwave!"));
                    }
                }
            }
            _ => {}
        }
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
    let evo_special = chosen_evolution(world, actor, &tech).and_then(|e| e.special.clone());
    if let Some(mut qi) = world.get_mut::<Qi>(actor) {
        qi.current -= cost;
    }
    let (who, is_player) = label(world, actor);
    let verb = if is_player { "use" } else { "uses" };
    push_log_seen(world, &[actor], format!("{} {verb} {shown_name}.", capitalize(&who)));
    let from = *world.get::<GridPos>(actor).expect("validated");

    let (base_t_xp, base_d_xp) = match tech.effect {
        TechniqueEffect::Strike => {
            if let Some(victim) = living_blocker_at(world, target, actor) {
                technique_hit(world, actor, victim, &tech);
            }
            (10, 3)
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
            (10, 3)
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
            if evo_special.as_deref() == Some("cleanse") {
                if let Some(mut tox) = world.get_mut::<PillToxicity>(actor) {
                    tox.0 = tox.0.saturating_sub(15);
                }
                if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
                    cult.heart_demon = cult.heart_demon.saturating_sub(5);
                }
                let _ = crate::meridians::try_clear_blocked(world, actor);
                push_log_seen(world, &[actor], format!("Wounds close (+{healed} HP) and impurities dissolve (-15 pill toxicity)!"));
            } else {
                push_log_seen(world, &[actor], format!("Wounds close (+{healed} HP)."));
            }
            (6, 2)
        }
        TechniqueEffect::Leap => {
            if !crate::oaths::blocks_sealing_cage(world, actor, from, target)
                && crate::captivity::blocks_prison_door(world, actor, target).is_none()
                && let Some(mut pos) = world.get_mut::<GridPos>(actor)
            {
                *pos = target;
            }
            (6, 2)
        }
    };
    record_technique_practice(world, actor, &tech.id, tech.dao.as_deref(), base_t_xp, base_d_xp);
    if is_player {
        crate::tutorial::mark_ch1_step(world, crate::tutorial::BIT_COMBAT_TECH);
    }
}

/// Fire a technique from a single-use talisman for 0 qi (automatically picks nearest visible hostile or leap cell).
pub fn fire_talisman_technique(world: &mut World, actor: Entity, tech_id: &str) {
    let Some(tech) = world.resource::<ContentRegistry>().techniques.get(tech_id).cloned() else { return };
    let Some(from) = world.get::<GridPos>(actor).copied() else { return };
    let faction = world.get::<Faction>(actor).map(|f| f.0.clone()).unwrap_or_default();
    let visible = world.get::<Viewshed>(actor).map(|v| v.visible.clone());
    let shown = tech.name.clone();
    let eff_range = technique_range(world, actor, &tech);
    push_log_seen(world, &[actor], format!("You crush the talisman, unleashing {shown}!"));
    match tech.effect {
        TechniqueEffect::Heal => {
            if let Some(mut h) = world.get_mut::<Health>(actor) {
                h.current = (h.current + tech.heal).min(h.max);
            }
        }
        TechniqueEffect::Strike | TechniqueEffect::Bolt => {
            let range = if tech.effect == TechniqueEffect::Strike { 1 } else { eff_range };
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
                        && from.chebyshev(*p) <= eff_range
                        && map.is_walkable(*p)
                        && !occupied.contains(p)
                        && visible.as_ref().is_none_or(|vis| vis.contains(*p))
                })
                .max_by_key(|p| from.chebyshev(*p));
            if let Some(dest) = best
                && !crate::sealing::is_suppressed_by_sealing_array_ref(world, actor)
                && crate::captivity::blocks_prison_door(world, actor, dest).is_none()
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
    pub exp: u32,
    pub next_exp: u32,
    pub chosen_evolution: Option<String>,
    pub available_evolutions: Vec<(u8, String, String)>,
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
    pub golden_core_label: Option<String>,
    pub pending_tribulation: Option<String>,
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
        let method = cult.method.as_ref().and_then(|m| crate::dao_creation::resolve_method(world, m));
        let breakthrough_chance =
            if breakthrough_blocked.is_none() { breakthrough_chance(world, creature) } else { None };
        let known = world.get::<Techniques>(creature).map(|t| t.0.clone()).unwrap_or_default();
        let dm = world.get::<DaoMastery>(creature);
        let order = realm.order;
        let techniques = known
            .iter()
            .enumerate()
            .filter_map(|(i, id)| {
                let t_owned = crate::dao_creation::resolve_technique(world, id)?;
                let t = &t_owned;
                let needed = t.min_realm.as_ref().and_then(|r| reg.realms.get(r));
                let cost = technique_cost(world, creature, t);
                let exp = dm.and_then(|d| d.techniques.get(id).copied()).unwrap_or(0);
                let (m_tier, m_label) = mastery_tier(exp);
                let (tier_exp, tier_span) = mastery_progress_bar(exp);
                let evo_opt = chosen_evolution(world, creature, t);
                let chosen_evolution = evo_opt.map(|e| e.name.clone());
                let available_evolutions = if m_tier >= 4 && evo_opt.is_none() {
                    t.evolutions
                        .iter()
                        .enumerate()
                        .map(|(idx, e)| (idx as u8, e.name.clone(), e.description.clone()))
                        .collect()
                } else {
                    Vec::new()
                };
                let shown_name = technique_display_name(world, creature, t);
                let eff_range = technique_range(world, creature, t);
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
                    exp: tier_exp,
                    next_exp: tier_span,
                    chosen_evolution,
                    available_evolutions,
                    description: t.description.clone(),
                    effect: t.effect,
                    qi_cost: cost,
                    range: eff_range,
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
        let golden_core_label = cult.golden_core_grade.map(|g| golden_core_label(g).to_string());
        let pending_tribulation = world
            .resource::<TribulationState>()
            .active
            .as_ref()
            .and_then(|t| t.pending_realm.as_deref())
            .and_then(|id| reg.realms.get(id))
            .map(|r| r.name.clone());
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
            method: method.as_ref().map(|m| m.name.clone()),
            element: method.as_ref().map(|m| m.element.label().to_string()),
            breakthrough_chance,
            breakthrough_blocked,
            golden_core_label,
            pending_tribulation,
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
