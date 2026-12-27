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


pub mod keystones;
pub mod crucible;
pub mod tribulation;
pub mod techniques;
pub mod views;

pub use keystones::*;
pub use techniques::*;
pub use tribulation::*;
pub use views::*;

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
        0 => "Grade 0 Heaven-Defying Dao Core",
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

/// Compute permanent Golden Core quality (`0..=9`, `0` = Heaven-Defying Dao Core, `1` = flawless) upon condensing at Core Formation.
pub fn compute_golden_core_grade(world: &World, actor: Entity) -> u8 {
    crucible::evaluate_crucible(world, actor).projected_grade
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
    let monastic_calm = world.get::<DirectPlayerControl>(actor).is_some()
        && crate::sect_politics::is_monastic_precept_active(world);
    let heart_focus = crate::dao_creation::active_custom_method(world, actor)
        .is_some_and(|m| m.meridian_focus.iter().take(2).any(|id| id == "heart"));
    let will_resist = world
        .get::<crate::persona_stats::PersonaStats>(actor)
        .is_some_and(|s| s.willpower >= 85);
    let gain = if raw_demon == 0 {
        0
    } else {
        let mut base = (raw_demon * demon_pct / 100).max(1);
        if will_resist {
            base = (base * 65 / 100).max(1);
        }
        if monastic_calm {
            base = (base / 2).max(1);
        }
        if heart_focus {
            base = (base * 75 / 100).max(1);
        }
        base
    };
    if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
        cult.heart_demon = cult.heart_demon.saturating_add(gain).min(120);
        cult.karma = cult.karma.saturating_add(karma_delta);
    }
}

pub(super) fn record_technique_practice(world: &mut World, actor: Entity, tech_id: &str, dao_id: Option<&str>, tech_pts: u32, dao_pts: u32) {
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
        attack: a.attack + b.attack,
        defense: a.defense + b.defense,
        speed: a.speed + b.speed,
        accuracy: a.accuracy + b.accuracy,
        sight_radius: a.sight_radius + b.sight_radius,
    }
}

/// Innate attack power added above the creature definition's base unarmed strike
/// (derived from realm + stage + physique/mutation modifiers).
pub fn innate_attack_bonus(world: &World, actor: Entity) -> i32 {
    let Some(kind) = world.get::<CreatureKind>(actor) else { return 0 };
    let Some(def) = world.resource::<ContentRegistry>().creatures.get(&kind.0) else { return 0 };
    world
        .get::<Combat>(actor)
        .map_or(0, |c| (c.damage.max - def.damage.max).max(0))
}

/// Recompute derived stats while clamping current HP/Qi without granting a free heal on gear swap.
pub fn recompute_stats_preserve_vitals(world: &mut World, e: Entity) {
    let old_hp = world.get::<Health>(e).map(|h| h.current);
    let old_qi = world.get::<Qi>(e).map(|q| q.current);
    recompute_stats(world, e);
    if let (Some(hp_cur), Some(mut h)) = (old_hp, world.get_mut::<Health>(e)) {
        h.current = hp_cur.min(h.max);
    }
    if let (Some(qi_cur), Some(mut q)) = (old_qi, world.get_mut::<Qi>(e)) {
        q.current = qi_cur.min(q.max);
    }
}

/// Recompute derived stats from definition, realm and mutations.
/// Gains in max HP / qi are added to the current values; losses clamp them.
pub fn recompute_stats(world: &mut World, e: Entity) {
    let (max_hp, atk_range, natural_armor, speed, accuracy, sight, max_qi) = {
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
                    attack: b.attack * stage,
                    defense: b.defense * stage,
                    speed: b.speed * stage,
                    accuracy: b.accuracy * stage,
                    sight_radius: b.sight_radius * stage,
                },
            );
        }
        let mut mut_qi_bonus: i32 = 0;
        if let Some(muts) = world.get::<Mutations>(e) {
            for m in muts.0.iter().filter_map(|id| reg.mutations.get(id)) {
                mods = add_mods(mods, m.modifiers);
                mut_qi_bonus = mut_qi_bonus.saturating_add(m.qi_pct_bonus);
            }
        }
        let mut_qi_pct = (100 + mut_qi_bonus).max(40) as u64;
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
        mods.speed += crate::skills::effective_skill_power(crate::skills::skill_level(world, e, crate::skills::SkillId::QinggongLightness)) * 2;
        mods.max_hp += crate::skills::effective_skill_power(crate::skills::skill_level(world, e, crate::skills::SkillId::ScarBody)) * 2;
        let mut qi_ctl_pct = 100u64 + crate::skills::effective_skill_power(crate::skills::skill_level(world, e, crate::skills::SkillId::QiControl)) as u64 * 4;
        if let Some(cm) = crate::dao_creation::active_custom_method(world, e) {
            for m_id in cm.meridian_focus.iter().take(2) {
                match m_id.as_str() {
                    "kidney" => mods.max_hp += (def.max_hp * 6 / 100).max(4),
                    "lung" => mods.speed += 1,
                    "ren_vessel" => qi_ctl_pct = qi_ctl_pct * 106 / 100,
                    _ => {}
                }
            }
        }
        let mut core_qi_pct = 100u64;
        if let Some(grade) = world.get::<Cultivation>(e).and_then(|c| c.golden_core_grade) {
            let bonus = if grade == 0 { 10 } else { (9 - grade.clamp(1, 9) as i32).max(0) };
            mods.max_hp += bonus * 4;
            mods.accuracy += bonus * 2;
            core_qi_pct += (bonus as u64) * 8;
        }
        let (limb_spd, limb_acc) = crate::meridians::limb_penalties(world, e);
        mods.speed += limb_spd;
        mods.accuracy += limb_acc;
        let (sp_hp, sp_spd, _sp_dmg, sp_acc, _sp_arm) = crate::species::stat_modifiers_for(world, e);
        let (path_hp, _path_dmg, _path_arm, path_spd) = crate::ascension_paths::tixiu_and_soul_bonuses(world, e);
        let (imm_hp, imm_dmg, imm_arm, imm_spd) = crate::heaven_court_depth::heaven_heritage_bonuses(world, e);
        let gear = crate::gear::equipped_gear_summary(world, e);
        mods.max_hp += sp_hp + path_hp + imm_hp;
        mods.attack += imm_dmg;
        mods.defense += imm_arm;
        mods.speed += sp_spd + path_spd + imm_spd + gear.speed_bonus + crate::swimming::bathhouse_speed_bonus(world, e);
        mods.accuracy += sp_acc + gear.accuracy_bonus;
        if let Some(cp) = world.get::<ConstructPuppet>(e) {
            let extra = cp.tier.saturating_sub(cp.base_tier) as i32;
            let cb = cp.craft_bonus as i32;
            mods.max_hp += extra * 28 + cb * 3;
            mods.attack += extra * 4 + (cb / 2);
            mods.defense += extra * 3 + (cb / 3);
            if cp.overclock_turns > 0 {
                mods.speed += 25;
                mods.attack += 4;
            }
            if cp.core_charge == 0 {
                mods.speed -= 15;
            }
        }
        if let Some(tb) = world.get::<TamedBeast>(e) {
            let (b_hp, b_atk, b_def, b_spd) = match tb.bloodline_stage {
                0 => (0, 0, 0, 0),
                1 => (22, 3, 2, 8),
                2 => (57, 8, 5, 16),
                _ => (112, 16, 10, 24),
            };
            let bb = tb.bond_bonus as i32;
            mods.max_hp += b_hp + bb * 2;
            mods.attack += b_atk + (bb / 3);
            mods.defense += b_def + (bb / 4);
            mods.speed += b_spd;
        }
        let raw_hp = (def.max_hp as i64 + mods.max_hp as i64).max(1);
        let titan_hp = if world
            .get::<crate::persona_stats::PersonaStats>(e)
            .is_some_and(|s| s.constitution >= 85)
        {
            raw_hp * 115 / 100
        } else {
            raw_hp
        };
        let gear_hp = if gear.hp_pct != 0 {
            (titan_hp * (100 + gear.hp_pct as i64) / 100).max(1)
        } else {
            titan_hp
        };
        let atk_min = (def.damage.min as i64 + mods.attack as i64).clamp(0, i32::MAX as i64) as i32;
        let atk_max = (def.damage.max as i64 + mods.attack as i64).clamp(1, i32::MAX as i64) as i32;
        let nat_arm = (def.armor as i64 + mods.defense as i64).clamp(0, i32::MAX as i64) as i32;
        (
            gear_hp.min(i32::MAX as i64) as i32,
            crate::content::IntRange { min: atk_min, max: atk_max.max(atk_min) },
            nat_arm,
            (def.speed + mods.speed).max(10),
            (def.accuracy as i32 + mods.accuracy).clamp(0, 100) as u32,
            (def.sight_radius + mods.sight_radius).max(0),
            realm.map(|r| {
                let merid = crate::meridians::qi_capacity_percent(world, e) as u64;
                let base_qi = ((((((r.max_qi as u64 * merid / 100) * physique_qi_pct / 100) * mut_qi_pct / 100) * core_qi_pct / 100) * qi_ctl_pct) / 100) as i64;
                let (_, _, gu_qi, _, _, _) = crate::gu_worms::active_gu_bonuses(world, e);
                let scaled_qi = if gear.qi_pct != 0 {
                    (base_qi * (100 + gear.qi_pct as i64) / 100).max(0) + gu_qi as i64
                } else {
                    base_qi + gu_qi as i64
                };
                scaled_qi.min(i32::MAX as i64) as i32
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
        combat.damage = atk_range;
        combat.armor = natural_armor;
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
pub(super) fn element_damage_percent(world: &World, attacker: Entity, victim: Entity, tech_elem: Option<Element>, dao: Option<&str>) -> i32 {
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

/// Name of the nearest visible hostile creature of another faction (or personal enemy), if any.
pub fn hostile_in_view(world: &mut World, actor: Entity) -> Option<String> {
    let viewshed = world.get::<Viewshed>(actor)?.visible.clone();
    let faction = world.get::<Faction>(actor)?.0.clone();
    let a_sid = world.get::<StableId>(actor).copied();
    let pos = *world.get::<GridPos>(actor)?;
    let social = world.resource::<crate::social::SocialGraph>().clone();
    let mut q = world.query_filtered::<(&GridPos, &Faction, &DisplayName, &StableId), (With<HostileAi>, Without<Dead>)>();
    q.iter(world)
        .filter(|(p, f, _, osid)| {
            viewshed.contains(**p)
                && (f.0 != faction
                    || a_sid.is_some_and(|asid| {
                        social.get(**osid, asid).is_some_and(|r| {
                            r.bonds.contains(&crate::social::Bond::Enemy)
                                || r.bonds.contains(&crate::social::Bond::Nemesis)
                        })
                    }))
        })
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
        if world.get::<DirectPlayerControl>(actor).is_none() {
            crate::skills::sync_npc_skills_to_realm(world, actor);
        }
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

pub fn meditation_rates(world: &World, actor: Entity) -> Option<(i32, u32, i32, Option<String>, Option<Element>)> {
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
    let mode_pct = crate::manuals::mode_meditation_mult_pct(world, actor);
    let mut progress_gain = (root_scaled.saturating_mul(aff).saturating_add(50) / 100).max(1);
    progress_gain = (progress_gain.saturating_mul(mode_pct).saturating_add(50) / 100).max(1);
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
        let (fs_pct, _fs_hd) = crate::dongfu::meditation_feng_shui_bonus(world, pos);
        if fs_pct != 0 {
            qi_gain = ((qi_gain * (100 + fs_pct) + 50) / 100).max(1);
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
    if world
        .get::<crate::persona_stats::PersonaStats>(actor)
        .is_some_and(|s| s.wit >= 85)
    {
        progress_gain = (progress_gain * 120 + 50) / 100;
    }
    let (_, _, _, _, gu_med, _) = crate::gu_worms::active_gu_bonuses(world, actor);
    if gu_med > 0 {
        progress_gain = (progress_gain * (100 + gu_med as u32) + 50) / 100;
    }
    let hp_regen = if realm.meditation_hp_regen == 0 {
        0
    } else {
        realm
            .meditation_hp_regen
            .max(world.get::<Health>(actor).map_or(1, |h| (h.max / 25).max(1)))
    };
    Some((qi_gain, progress_gain, hp_regen, cult.method.clone(), method.map(|m| m.element)))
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
        let tea_qi = crate::teahouse::active_drink_meditate_qi_bonus(world, actor);
        if let Some(mut qi) = world.get_mut::<Qi>(actor) {
            qi.current = (qi.current.saturating_add(qi_gain.max(0) + tea_qi)).min(qi.max);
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
    crate::dongfu::attune_dongfu_resonance_on_meditate(world, actor);
    let hd_relief = crate::main_saga::signature_companion_meditate_heart_demon_relief(world, actor);
    if hd_relief > 0
        && let Some(mut cult) = world.get_mut::<Cultivation>(actor)
        && cult.heart_demon > 0
    {
        cult.heart_demon = cult.heart_demon.saturating_sub(hd_relief);
    }
    if standing_surface == Some(SurfaceKind::PoisonMist)
        && world.resource_mut::<SimRng>().chance(5)
        && let Some((name, cond)) = crate::meridians::injure_random_meridian(world, actor)
    {
        let (who, is_player) = label(world, actor);
        let msg = if is_player {
            format!("You inhale toxic miasma while circulating qi, your {name} turns {}!", cond.label())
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
    let fortune_bonus = if world
        .get::<crate::persona_stats::PersonaStats>(actor)
        .is_some_and(|s| s.fortune >= 85)
    {
        8
    } else {
        0
    };
    let vein_bonus = if world.get::<DirectPlayerControl>(actor).is_some()
        && !world.resource::<crate::world_sim::WorldState>().in_overworld_map
        && world.resource::<crate::dungeon::Dungeon>().floor == 0
    {
        let ws = world.resource::<crate::world_sim::WorldState>();
        let (ox, oy) = ws.player_overworld_pos();
        crate::dongfu::dongfu_vein_spec(crate::dongfu::dongfu_vein_tier_at(ws, ox, oy))
            .map_or(0, |s| s.breakthrough_bonus)
    } else {
        0
    };
    let alch_bonus = crate::natal_alchemy::alchemical_breakthrough_bonus(world, actor);
    let comp_bonus = crate::main_saga::signature_companion_breakthrough_bonus(world, actor);
    let chance = realm.breakthrough_chance as i32 + method_bonus + core_bonus + cult.breakthrough_aid + fortune_bonus + vein_bonus + alch_bonus + comp_bonus - demon_penalty;
    Some(chance.clamp(reg.rules.breakthrough_min_chance, reg.rules.breakthrough_max_chance) as u32)
}

pub(super) fn validate_breakthrough(world: &mut World, actor: Entity) -> Result<(), String> {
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

pub(super) fn complete_realm_promotion(world: &mut World, actor: Entity, next_id: &str) {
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
        cap_low && reg.methods.contains_key("jade_cloud_entry_verse")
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
            cult.method = Some("jade_cloud_entry_verse".to_string());
        }
    }
    if let Some(grade) = core_grade {
        push_log_seen(world, &[actor], format!("Your qi condenses into a {}!", golden_core_label(grade)));
        if world.get::<DirectPlayerControl>(actor).is_some() {
            if let Some(mut st) = world.get_resource_mut::<crucible::CultivationRitualState>() {
                st.lightning_gamble_armed = false;
            }
            if let Some(pos) = world.get::<GridPos>(actor).copied() {
                world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
                    crate::scene_popups::VfxEvent::CellBurst {
                        cx: pos.x,
                        cy: pos.y,
                        cells: vec![(pos.x, pos.y)],
                        motif: "core_condense".to_string(),
                        color_slot: if grade == 0 { 31 } else { 29 },
                        shockwave: true,
                    },
                );
            }
        }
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
    if world.get::<DirectPlayerControl>(actor).is_none() {
        crate::skills::sync_npc_skills_to_realm(world, actor);
    }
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
    if let Some(bpos) = world.get::<GridPos>(actor).copied() {
        let mut q = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
        q.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
            cx: bpos.x,
            cy: bpos.y,
            cells: vec![(bpos.x, bpos.y)],
            motif: "lotus_bloom".to_string(),
            color_slot: 29,
            shockwave: true,
        });
        q.push_vfx(crate::scene_popups::VfxEvent::CameraPulse {
            shake_px: 5,
            duration_ms: 210,
            flash_slot: 29,
        });
        q.push_floating(bpos, format!("BREAKTHROUGH! {next_name}"), "callout");
    }
    if is_player {
        crate::duels::record_deed(world, &format!("broke through to {next_name}"));
        crate::persona_stats::grow_persona_stat(
            world,
            actor,
            crate::persona_stats::PersonaAttr::Presence,
            2,
            &format!("ascending to {next_name}"),
        );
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
                stop_reason = "bottleneck reached, ready for Breakthrough!";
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
        if days >= 1 {
            let _ = crate::proc_events::maybe_trigger_proc_event(
                self.world_mut(),
                crate::proc_events::EventTriggerContext::MeditationSeclusionCamp,
            );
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
                    format!("Your bottleneck yields toward {next_name}, survive the Heavenly Tribulation to seal your realm!")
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
    let cur_hd = world.get::<Cultivation>(actor).map_or(0, |c| c.heart_demon);
    let mishap_odds = if cur_hd >= 30 { 100 } else { 50 };
    if world.resource_mut::<SimRng>().chance(mishap_odds) {
        crate::mishaps::apply_mishap_from_strain(world, actor);
    }
    if is_player
        && let Some(pos) = world.get::<GridPos>(actor).copied()
        && let Some(mut pq) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>()
    {
        pq.push_floating(pos, "QI DEVIATION!", "damage");
    }
}

/// Actions players can perform to stabilize, purge, or refine mutations and qi deviations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MutationAction {
    StabilizeMishap,
    PurgeDeviation,
    RefineMutation,
}

/// Remove a mutation from `actor`, safely returning any equipped items from removed body parts to `Inventory`.
pub fn remove_mutation(world: &mut World, actor: Entity, mutation_id: &str) -> bool {
    let had = world
        .get::<Mutations>(actor)
        .is_some_and(|m| m.0.iter().any(|x| x == mutation_id));
    if !had {
        return false;
    }
    let part_ids: Vec<String> = world
        .resource::<ContentRegistry>()
        .mutations
        .get(mutation_id)
        .map(|d| d.adds_parts.iter().map(|p| p.id.clone()).collect())
        .unwrap_or_default();
    if !part_ids.is_empty() {
        let mut returned_items: Vec<Entity> = Vec::new();
        if let Some(mut body) = world.get_mut::<Body>(actor) {
            for p in &mut body.parts {
                if part_ids.iter().any(|pid| pid == &p.id)
                    && let Some(it) = p.equipped.take()
                {
                    returned_items.push(it);
                }
            }
            body.parts.retain(|p| !part_ids.iter().any(|pid| pid == &p.id));
        }
        if !returned_items.is_empty() {
            if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
                inv.items.extend(returned_items);
            } else {
                world.entity_mut(actor).insert(Inventory { items: returned_items, ..Default::default() });
            }
        }
    }
    if let Some(mut muts) = world.get_mut::<Mutations>(actor) {
        muts.0.retain(|x| x != mutation_id);
    }
    recompute_stats(world, actor);
    true
}

/// Remove a harmful qi-deviation mutation (`specific` if provided and harmful, else first harmful owned).
pub fn purge_harmful_mutation(world: &mut World, actor: Entity, specific: Option<&str>) -> Option<String> {
    let (target_id, target_name) = {
        let reg = world.resource::<ContentRegistry>();
        let muts = world.get::<Mutations>(actor)?;
        if let Some(req) = specific {
            muts.0
                .iter()
                .find(|id| id.as_str() == req)
                .and_then(|id| reg.mutations.get(id).filter(|d| d.harmful).map(|d| (d.id.clone(), d.name.clone())))
        } else {
            muts.0
                .iter()
                .find_map(|id| reg.mutations.get(id).filter(|d| d.harmful).map(|d| (d.id.clone(), d.name.clone())))
        }?
    };
    if remove_mutation(world, actor, &target_id) {
        Some(target_name)
    } else {
        None
    }
}

impl crate::sim::Simulation {
    /// Stabilize an active qi mishap, purge a harmful deviation, or refine a mutation into a higher Dao trait.
    pub fn mutation_action(&mut self, act: MutationAction, mutation_id: &str) -> Result<String, String> {
        self.mutation_action_inner(act, mutation_id, true)
    }

    pub(crate) fn mutation_action_inner(
        &mut self,
        act: MutationAction,
        mutation_id: &str,
        record: bool,
    ) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let msg = match act {
            MutationAction::StabilizeMishap => {
                let has_mishap = self.world().get::<QiMishap>(player).is_some();
                let hd = self.world().get::<Cultivation>(player).map_or(0, |c| c.heart_demon);
                if !has_mishap && hd < 15 {
                    return Err("Your qi channels are already calm and steady.".to_string());
                }
                let qi_now = self.world().get::<Qi>(player).map_or(0, |q| q.current);
                let cost_note = if qi_now >= 10 {
                    if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                        q.current -= 10;
                    }
                    "10 Qi"
                } else {
                    let (pack, chest) = crate::crafts::count_craft_material(self.world(), player, "spirit_stone");
                    if pack + chest < 1 {
                        return Err("Need 10 Qi or 1 Spirit Stone to stabilize erratic qi.".to_string());
                    }
                    crate::crafts::consume_craft_materials(self.world_mut(), player, "spirit_stone", 1);
                    "1 Spirit Stone"
                };
                self.world_mut().entity_mut(player).remove::<QiMishap>();
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.heart_demon = c.heart_demon.saturating_sub(6);
                }
                crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::QiControl, 3);
                format!("You guide your stray qi back through the central channel ({cost_note}, -6 Heart Demon).")
            }
            MutationAction::PurgeDeviation => {
                let mdef = self
                    .content()
                    .mutations
                    .get(mutation_id)
                    .cloned()
                    .ok_or("Unknown mutation.")?;
                let owned = self
                    .world()
                    .get::<Mutations>(player)
                    .is_some_and(|m| m.0.iter().any(|x| x == mutation_id));
                if !owned {
                    return Err("You do not bear that deviation.".to_string());
                }
                if !mdef.harmful {
                    return Err(format!("{} is a stable physical or Dao trait, not a harmful deviation.", mdef.name));
                }
                let (pill_pack, pill_chest) =
                    crate::crafts::count_craft_material(self.world(), player, "jade_marrow_cleansing_pill");
                let cost_note = if pill_pack + pill_chest >= 1 {
                    crate::crafts::consume_craft_materials(self.world_mut(), player, "jade_marrow_cleansing_pill", 1);
                    "1 jade-marrow detox elixir".to_string()
                } else {
                    let (st_pack, st_chest) = crate::crafts::count_craft_material(self.world(), player, "spirit_stone");
                    let qi_now = self.world().get::<Qi>(player).map_or(0, |q| q.current);
                    let ppos = self.player_pos();
                    let near_healer = ppos.is_some_and(|pp| {
                        self.world().iter_entities().any(|er| {
                            if er.get::<Dead>().is_some() {
                                return false;
                            }
                            let Some(gp) = er.get::<GridPos>().copied() else { return false };
                            if gp.chebyshev(pp) > 2 {
                                return false;
                            }
                            er.get::<CreatureKind>().is_some_and(|k| k.0 == "physician")
                                || er.get::<PlacedFurniture>().is_some_and(|pf| pf.def_id == "lotus_ablution_basin")
                        })
                    });
                    let need_stones = if qi_now >= 15 {
                        2
                    } else if near_healer {
                        1
                    } else {
                        return Err("Need 1 jade-marrow detox elixir, or 2 Spirit Stones + 15 Qi (or visit a physician / lotus basin).".to_string());
                    };
                    if st_pack + st_chest < need_stones {
                        return Err(format!("Need {need_stones} Spirit Stone(s) to purge {}.", mdef.name));
                    }
                    crate::crafts::consume_craft_materials(self.world_mut(), player, "spirit_stone", need_stones);
                    if qi_now >= 15
                        && let Some(mut q) = self.world_mut().get_mut::<Qi>(player)
                    {
                        q.current -= 15;
                        format!("{need_stones} Spirit Stones + 15 Qi")
                    } else {
                        format!("{need_stones} Spirit Stone (assisted)")
                    }
                };
                let _ = remove_mutation(self.world_mut(), player, mutation_id);
                self.world_mut().entity_mut(player).remove::<QiMishap>();
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.heart_demon = c.heart_demon.saturating_sub(8);
                }
                if let Some(mut tox) = self.world_mut().get_mut::<PillToxicity>(player) {
                    tox.0 = tox.0.saturating_sub(15);
                }
                crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::MeridianTempering, 4);
                format!("Purged {} ({cost_note}, -8 Heart Demon, -15 Toxicity).", mdef.name)
            }
            MutationAction::RefineMutation => {
                let mdef = self
                    .content()
                    .mutations
                    .get(mutation_id)
                    .cloned()
                    .ok_or("Unknown mutation.")?;
                let owned = self
                    .world()
                    .get::<Mutations>(player)
                    .is_some_and(|m| m.0.iter().any(|x| x == mutation_id));
                if !owned {
                    return Err("You do not bear that mutation.".to_string());
                }
                let next_id = mdef
                    .refines_into
                    .clone()
                    .ok_or_else(|| format!("{} cannot be refined further.", mdef.name))?;
                let next_def = self
                    .content()
                    .mutations
                    .get(&next_id)
                    .cloned()
                    .ok_or("Refined mutation definition missing.")?;
                let already_next = self
                    .world()
                    .get::<Mutations>(player)
                    .is_some_and(|m| m.0.iter().any(|x| x == &next_id));
                if already_next {
                    return Err(format!("You already possess {}.", next_def.name));
                }
                let realm_ord = self
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|c| self.content().realms.get(&c.realm))
                    .map_or(0, |r| r.order);
                let mer_lv = crate::skills::skill_level(self.world(), player, crate::skills::SkillId::MeridianTempering);
                if realm_ord < 1 && mer_lv < 3 {
                    return Err("Reach Body Tempering or Meridian Tempering Lv 3 to refine a mutation.".to_string());
                }
                let (st_pack, st_chest) = crate::crafts::count_craft_material(self.world(), player, "spirit_stone");
                if st_pack + st_chest < 2 {
                    return Err("Need 2 Spirit Stones to refine this mutation.".to_string());
                }
                crate::crafts::consume_craft_materials(self.world_mut(), player, "spirit_stone", 2);
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = q.current.saturating_sub(15);
                }
                let _ = remove_mutation(self.world_mut(), player, mutation_id);
                apply_mutation(self.world_mut(), player, &next_id);
                self.world_mut().entity_mut(player).remove::<QiMishap>();
                crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::MeridianTempering, 6);
                format!("Refined {} into {} (2 Spirit Stones)!", mdef.name, next_def.name)
            }
        };
        push_log(self.world_mut(), msg.clone());
        if record {
            self.push_replay(crate::save::ReplayCommand::MutationAct {
                act,
                mutation_id: mutation_id.to_string(),
            });
        }
        Ok(msg)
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

/// Helper returning a sensible realm-scaled HP pool reference for `%`-based side-systems.
pub fn realm_scale_hp(world: &World, entity: Entity) -> i32 {
    world.get::<Health>(entity).map_or(40, |h| h.max.max(20))
}

/// Helper returning a sensible realm-scaled ATK reference for `%`-based side-systems.
pub fn realm_scale_atk(world: &World, entity: Entity) -> i32 {
    let base = world.get::<Combat>(entity).map_or(6, |c| c.damage.max.max(4));
    base + innate_attack_bonus(world, entity)
}

/// Kills feed cultivation: the killer gains the victim's `insight` scaled by realm parity.
pub fn grant_insight(world: &mut World, killer: Entity, victim: Entity) {
    if !can_progress(world, killer) {
        return;
    }
    let (base_insight, k_order, v_order, stage_req) = {
        let reg = world.resource::<ContentRegistry>();
        let base = world
            .get::<CreatureKind>(victim)
            .and_then(|k| reg.creatures.get(&k.0))
            .map_or(0, |d| d.insight);
        let k_realm = world.get::<Cultivation>(killer).and_then(|c| reg.realms.get(&c.realm));
        let v_realm = world.get::<Cultivation>(victim).and_then(|c| reg.realms.get(&c.realm));
        (
            base,
            k_realm.map_or(0, |r| r.order),
            v_realm.map_or(0, |r| r.order),
            k_realm.map_or(80, |r| r.progress_per_stage.max(20)),
        )
    };
    let insight = if v_order + 1 >= k_order {
        let peer_floor = (stage_req * 3 / 100).max(base_insight);
        if v_order > k_order {
            peer_floor * 3 / 2
        } else {
            peer_floor
        }
    } else if k_order.saturating_sub(v_order) <= 2 {
        base_insight.max(stage_req / 100)
    } else {
        (base_insight / 2).max(1)
    };
    add_progress(world, killer, insight);
}
