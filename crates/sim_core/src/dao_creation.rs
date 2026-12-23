//! Player-created Martial Arts & Cultivation Scriptures (`CustomArtsRegistry`),
//! revision of low-comprehension flaws in seclusion, and transcription onto Jade-Slip manuals.

use crate::components::*;
use crate::content::{CultivationMethodDef, Element, IntRange, TechniqueDef, TechniqueEffect};
use crate::nemesis::{NemesisBoard, NemesisMark};
use crate::rng::{SimRng, WorldSeed, streams};
use crate::skills::{SkillId, skill_level};
use crate::systems::{capitalize, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CustomArtKind {
    MartialStrike,
    QiBolt,
    FootworkLeap,
    GuardHeal,
    CultivationMethod,
}

impl CustomArtKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::MartialStrike => "Martial Strike",
            Self::QiBolt => "Qi Projection",
            Self::FootworkLeap => "Footwork Art",
            Self::GuardHeal => "Breathing Recovery",
            Self::CultivationMethod => "Cultivation Scripture",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtFlaw {
    QiBacklashOnMiss,
    MeridianStrain,
    HeartDemonWhisper,
    ElementalVulnerability,
    LeakyQiCost,
}

impl ArtFlaw {
    pub fn label(self) -> &'static str {
        match self {
            Self::QiBacklashOnMiss => "Qi Backlash on Miss",
            Self::MeridianStrain => "Meridian Strain",
            Self::HeartDemonWhisper => "Heart-Demon Whisper",
            Self::ElementalVulnerability => "Elemental Bleed",
            Self::LeakyQiCost => "Leaky Qi Cost (+2 qi)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomArtSpec {
    pub name: String,
    pub kind: CustomArtKind,
    pub dao: String,
    pub element: Option<Element>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomTechniqueDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub effect: TechniqueEffect,
    pub qi_cost: i32,
    pub damage: Option<IntRange>,
    pub heal: i32,
    pub range: i32,
    pub accuracy_bonus: i32,
    pub min_realm: Option<String>,
    pub element: Option<Element>,
    pub dao: Option<String>,
    pub meridian: Option<String>,
    pub grade: String,
    pub perfection: u8,
    pub flaws: Vec<ArtFlaw>,
    pub creator_name: String,
    pub revisions: u8,
}

impl CustomTechniqueDef {
    pub fn to_technique_def(&self) -> TechniqueDef {
        let cost_mod = if self.flaws.contains(&ArtFlaw::LeakyQiCost) { 2 } else { 0 };
        TechniqueDef {
            id: self.id.clone(),
            name: self.name.clone(),
            description: self.description.clone(),
            effect: self.effect,
            qi_cost: self.qi_cost + cost_mod,
            damage: self.damage,
            heal: self.heal,
            range: self.range,
            accuracy_bonus: self.accuracy_bonus,
            min_realm: self.min_realm.clone(),
            element: self.element,
            dao: self.dao.clone(),
            evolved_name: Some(format!("Dao Essence: {}", self.name)),
            evolutions: Vec::new(),
            meridian: self.meridian.clone(),
            source: "custom".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomMethodDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub element: Element,
    pub progress_percent: u32,
    pub qi_bonus: i32,
    pub breakthrough_bonus: i32,
    pub max_realm: String,
    pub grade: String,
    pub perfection: u8,
    pub flaws: Vec<ArtFlaw>,
    pub creator_name: String,
    pub revisions: u8,
}

impl CustomMethodDef {
    pub fn to_method_def(&self) -> CultivationMethodDef {
        CultivationMethodDef {
            id: self.id.clone(),
            name: self.name.clone(),
            description: self.description.clone(),
            element: self.element,
            progress_percent: self.progress_percent,
            qi_bonus: self.qi_bonus,
            breakthrough_bonus: self.breakthrough_bonus,
            max_realm: self.max_realm.clone(),
            source: "custom".to_string(),
        }
    }
}

#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomArtsRegistry {
    pub next_id: u32,
    pub techniques: BTreeMap<String, CustomTechniqueDef>,
    pub methods: BTreeMap<String, CustomMethodDef>,
}

impl Default for CustomArtsRegistry {
    fn default() -> Self {
        Self {
            next_id: 1,
            techniques: BTreeMap::new(),
            methods: BTreeMap::new(),
        }
    }
}

pub fn ensure_custom_arts_registry(world: &mut World) {
    if world.get_resource::<CustomArtsRegistry>().is_none() {
        world.insert_resource(CustomArtsRegistry::default());
    }
}

pub fn resolve_technique(world: &World, id: &str) -> Option<TechniqueDef> {
    if let Some(t) = world.resource::<crate::content::ContentRegistry>().techniques.get(id) {
        return Some(t.clone());
    }
    world
        .get_resource::<CustomArtsRegistry>()
        .and_then(|r| r.techniques.get(id).map(CustomTechniqueDef::to_technique_def))
}

pub fn resolve_method(world: &World, id: &str) -> Option<CultivationMethodDef> {
    if let Some(m) = world.resource::<crate::content::ContentRegistry>().methods.get(id) {
        return Some(m.clone());
    }
    world
        .get_resource::<CustomArtsRegistry>()
        .and_then(|r| r.methods.get(id).map(CustomMethodDef::to_method_def))
}

pub fn technique_flaws(world: &World, id: &str) -> Vec<ArtFlaw> {
    world
        .get_resource::<CustomArtsRegistry>()
        .and_then(|r| r.techniques.get(id))
        .map(|t| t.flaws.clone())
        .unwrap_or_default()
}

pub fn method_flaws(world: &World, id: &str) -> Vec<ArtFlaw> {
    world
        .get_resource::<CustomArtsRegistry>()
        .and_then(|r| r.methods.get(id))
        .map(|m| m.flaws.clone())
        .unwrap_or_default()
}

pub fn apply_technique_flaws(world: &mut World, actor: Entity, id: &str, missed: bool) {
    let flaws = technique_flaws(world, id);
    if flaws.is_empty() {
        return;
    }
    for flaw in flaws {
        match flaw {
            ArtFlaw::QiBacklashOnMiss if missed => {
                if let Some(mut hp) = world.get_mut::<Health>(actor) {
                    hp.current = (hp.current - 3).max(1);
                }
                push_log_seen(world, &[actor], "Your unpolished technique rebounds against your own chest (-3 HP)!");
            }
            ArtFlaw::MeridianStrain => {
                if world.resource_mut::<SimRng>().chance(20) {
                    crate::meridians::injure_random_meridian(world, actor);
                    crate::mishaps::apply_mishap_from_strain(world, actor);
                }
            }
            ArtFlaw::HeartDemonWhisper => {
                crate::cultivation::add_heart_demon(world, actor, 2, 0);
            }
            _ => {}
        }
    }
}

pub fn domain_comprehension_score(world: &World, actor: Entity, dao: &str, kind: CustomArtKind) -> u32 {
    let dao_pts = world
        .get::<DaoMastery>(actor)
        .and_then(|d| d.daos.get(dao).copied())
        .unwrap_or(0);
    let soul_stage = world.get::<ThreePaths>(actor).map_or(0, |p| p.soul_stage as u32);
    let qi_lv = skill_level(world, actor, SkillId::QiControl) as u32;
    let ins_lv = skill_level(world, actor, SkillId::TalismanInscription) as u32;
    let rel_skill = match (dao, kind) {
        ("sword", _) => skill_level(world, actor, SkillId::Swordplay).max(skill_level(world, actor, SkillId::DualWielding)),
        ("sabre", _) => skill_level(world, actor, SkillId::SabreCleaving),
        ("fist", _) => skill_level(world, actor, SkillId::IronFist).max(skill_level(world, actor, SkillId::HeavyImpact)),
        ("thunder", _) => skill_level(world, actor, SkillId::ThunderMarrow),
        ("seal", _) => skill_level(world, actor, SkillId::ArrayComprehension),
        ("void", _) | (_, CustomArtKind::FootworkLeap) => skill_level(world, actor, SkillId::QinggongLightness).max(skill_level(world, actor, SkillId::SevenStarEvasion)),
        ("blood", _) => skill_level(world, actor, SkillId::OrganButchery),
        ("soul", _) => skill_level(world, actor, SkillId::HeartCalm).max(skill_level(world, actor, SkillId::DivineVigilance)),
        _ => skill_level(world, actor, SkillId::MeridianTempering),
    } as u32;
    dao_pts + rel_skill * 18 + soul_stage * 15 + qi_lv * 8 + ins_lv * 6
}

pub fn grade_for_score(score: u32) -> (&'static str, u8) {
    match score {
        0..=49 => ("mortal", 45),
        50..=119 => ("spirit", 65),
        120..=219 => ("earth", 82),
        220..=349 => ("heaven", 93),
        _ => ("immortal", 100),
    }
}

pub fn predicted_flaw_count(score: u32) -> usize {
    if score >= 140 {
        0
    } else if score >= 80 {
        1
    } else if score >= 40 {
        2
    } else {
        3
    }
}

fn initial_flaws(score: u32, kind: CustomArtKind, seed: u64) -> Vec<ArtFlaw> {
    let flaw_count = predicted_flaw_count(score);
    let mut pool = match kind {
        CustomArtKind::CultivationMethod => vec![
            ArtFlaw::MeridianStrain,
            ArtFlaw::HeartDemonWhisper,
            ArtFlaw::ElementalVulnerability,
        ],
        _ => vec![
            ArtFlaw::QiBacklashOnMiss,
            ArtFlaw::MeridianStrain,
            ArtFlaw::LeakyQiCost,
            ArtFlaw::HeartDemonWhisper,
        ],
    };
    let mut rng = SimRng::derive(seed, streams::SKILLS);
    let mut out = Vec::new();
    while out.len() < flaw_count && !pool.is_empty() {
        let idx = rng.below(pool.len() as u32) as usize;
        out.push(pool.remove(idx));
    }
    out
}

pub fn handle_inscribed_slip_used(world: &mut World, actor: Entity, item: Entity) -> bool {
    let Some(art_id) = world.get::<ItemInstance>(item).and_then(|i| i.inscribed_art.clone()) else {
        return false;
    };
    ensure_custom_arts_registry(world);
    let (who, is_player) = label(world, actor);
    if let Some(tech) = world.resource::<CustomArtsRegistry>().techniques.get(&art_id).cloned() {
        if world.get::<Techniques>(actor).is_some_and(|t| t.0.contains(&tech.id)) {
            if is_player {
                push_log(world, format!("You already grasp {}.", tech.name));
            }
            return true;
        }
        match world.get_mut::<Techniques>(actor) {
            Some(mut t) => t.0.push(tech.id.clone()),
            None => {
                world.entity_mut(actor).insert(Techniques(vec![tech.id.clone()]));
            }
        }
        push_log_seen(world, &[actor], format!("{} comprehends custom art [{}] ({})!", capitalize(&who), tech.name, tech.grade));
        crate::cultivation::gain_soul_exp(world, actor, 12);
        return true;
    }
    if let Some(method) = world.resource::<CustomArtsRegistry>().methods.get(&art_id).cloned() {
        if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
            cult.method = Some(method.id.clone());
        }
        push_log_seen(
            world,
            &[actor],
            format!("{} adopts custom scripture [{}] ({})!", capitalize(&who), method.name, method.grade),
        );
        crate::cultivation::gain_soul_exp(world, actor, 15);
        return true;
    }
    false
}

/// If a Nemesis loots/carries an inscribed jade slip, teach its technique to that Nemesis too.
pub fn teach_slip_to_holder_on_pickup(world: &mut World, picker: Entity, item: Entity) {
    let Some(art_id) = world.get::<ItemInstance>(item).and_then(|i| i.inscribed_art.clone()) else {
        return;
    };
    if world.get::<DirectPlayerControl>(picker).is_some() || world.get::<NemesisMark>(picker).is_none() {
        return;
    }
    ensure_custom_arts_registry(world);
    let has_tech = world.resource::<CustomArtsRegistry>().techniques.contains_key(&art_id);
    if has_tech && !world.get::<Techniques>(picker).is_some_and(|t| t.0.contains(&art_id)) {
        match world.get_mut::<Techniques>(picker) {
            Some(mut t) => t.0.push(art_id.clone()),
            None => {
                world.entity_mut(picker).insert(Techniques(vec![art_id.clone()]));
            }
        }
        let day = world.resource::<crate::systems::GameTime>().day() as u32;
        if let Some(mark) = world.get::<NemesisMark>(picker).map(|m| m.0)
            && let Some(rec) = world.resource_mut::<NemesisBoard>().get_mut(mark)
        {
            rec.remember(day, "Plunder", format!("Mastered your stolen scripture [{art_id}]."));
        }
    }
}

#[derive(Debug, Clone)]
pub struct CustomArtView {
    pub id: String,
    pub name: String,
    pub kind_label: String,
    pub grade: String,
    pub perfection: u8,
    pub flaws: Vec<String>,
    pub summary: String,
}

impl crate::sim::Simulation {
    pub fn custom_arts_view(&self) -> Vec<CustomArtView> {
        let Some(reg) = self.world().get_resource::<CustomArtsRegistry>() else { return Vec::new() };
        let mut out = Vec::new();
        for t in reg.techniques.values() {
            out.push(CustomArtView {
                id: t.id.clone(),
                name: t.name.clone(),
                kind_label: format!("{:?}", t.effect),
                grade: t.grade.clone(),
                perfection: t.perfection,
                flaws: t.flaws.iter().map(|f| f.label().to_string()).collect(),
                summary: format!("{} · Grade {} ({}%){}", t.dao.as_deref().unwrap_or("qi"), t.grade, t.perfection, if t.flaws.is_empty() { "" } else { " [Flawed]" }),
            });
        }
        for m in reg.methods.values() {
            out.push(CustomArtView {
                id: m.id.clone(),
                name: m.name.clone(),
                kind_label: "Method".to_string(),
                grade: m.grade.clone(),
                perfection: m.perfection,
                flaws: m.flaws.iter().map(|f| f.label().to_string()).collect(),
                summary: format!("{} · {}% speed · Grade {} ({}%)", m.element.label(), m.progress_percent, m.grade, m.perfection),
            });
        }
        out
    }

    pub fn custom_art_realm_gates(&mut self) -> (bool, bool) {
        let Some(player) = self.player() else {
            return (false, false);
        };
        let ord = self
            .world()
            .get::<Cultivation>(player)
            .and_then(|c| self.content().realms.get(&c.realm))
            .map_or(0, |r| r.order);
        let foundation_ok = self.content().realms.get("foundation_establishment").map_or(3, |r| r.order);
        let core_ok = self.content().realms.get("core_formation").map_or(4, |r| r.order);
        (ord >= foundation_ok, ord >= core_ok)
    }

    pub fn adopt_custom_method(&mut self, art_id: &str) -> Result<String, String> {
        ensure_custom_arts_registry(self.world_mut());
        let player = self.player().ok_or("No active protagonist.")?;
        let name = self
            .world()
            .resource::<CustomArtsRegistry>()
            .methods
            .get(art_id)
            .map(|m| m.name.clone())
            .ok_or("Custom scripture not found.")?;
        if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
            cult.method = Some(art_id.to_string());
        }
        crate::cultivation::recompute_stats(self.world_mut(), player);
        self.push_replay(crate::save::ReplayCommand::AdoptCustomMethod(art_id.to_string()));
        let msg = format!("You switch your active cultivation scripture to [{name}].");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn create_custom_art(&mut self, spec: CustomArtSpec) -> Result<String, String> {
        ensure_custom_arts_registry(self.world_mut());
        let player = self.player().ok_or("No active protagonist.")?;
        let (realm_ord, creator_name) = {
            let world = self.world();
            let reg = self.content();
            let ord = world
                .get::<Cultivation>(player)
                .and_then(|c| reg.realms.get(&c.realm))
                .map_or(0, |r| r.order);
            let cname = world.get::<DisplayName>(player).map_or_else(|| "Wanderer".to_string(), |n| n.0.clone());
            (ord, cname)
        };
        let foundation_ok = self.content().realms.get("foundation_establishment").map_or(3, |r| r.order);
        let core_ok = self.content().realms.get("core_formation").map_or(4, |r| r.order);
        let req = if spec.kind == CustomArtKind::CultivationMethod { core_ok } else { foundation_ok };
        if realm_ord < req {
            return Err(if spec.kind == CustomArtKind::CultivationMethod {
                "Founding an original Cultivation Scripture requires Core Formation or higher.".to_string()
            } else {
                "Creating an original Martial Art requires Foundation Establishment or higher.".to_string()
            });
        }

        let qi_cur = self.world().get::<Qi>(player).map_or(0, |q| q.current);
        if qi_cur < 6 {
            return Err("Need at least 6 Qi to condense your comprehension into a form.".to_string());
        }
        if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
            qi.current -= 6;
        }

        let score = domain_comprehension_score(self.world(), player, &spec.dao, spec.kind);
        let (grade, perfection) = grade_for_score(score);
        let seed = self.world().resource::<WorldSeed>().0 ^ self.world().resource::<CustomArtsRegistry>().next_id as u64;
        let flaws = initial_flaws(score, spec.kind, seed);
        let clean_name: String = spec.name.trim().chars().take(40).collect();
        let title = if clean_name.is_empty() {
            format!("{} {}", capitalize(&spec.dao), spec.kind.label())
        } else {
            clean_name.clone()
        };
        let element = spec.element.or_else(|| self.content().daos.get(&spec.dao).and_then(|d| d.element));
        let art_num = {
            let mut reg = self.world_mut().resource_mut::<CustomArtsRegistry>();
            let n = reg.next_id.max(1);
            reg.next_id = n + 1;
            n
        };
        let art_id = format!("custom_art_{art_num}");

        if spec.kind == CustomArtKind::CultivationMethod {
            let max_realm = match grade {
                "immortal" => "immortal_monarch",
                "heaven" => "tribulation_transcendence",
                "earth" => "nascent_soul",
                "spirit" => "core_formation",
                _ => "foundation_establishment",
            };
            let fallback_max = if self.content().realms.contains_key(max_realm) {
                max_realm.to_string()
            } else {
                self.content().realm_ladder().last().map_or_else(|| "mortal".to_string(), |r| r.id.clone())
            };
            let pct = 95 + (score / 4).min(135);
            let mdef = CustomMethodDef {
                id: art_id.clone(),
                name: title.clone(),
                description: format!("Original scripture founded by {creator_name} from the Dao of {}.", spec.dao),
                element: element.unwrap_or(Element::Earth),
                progress_percent: pct,
                qi_bonus: 2 + (score / 60) as i32,
                breakthrough_bonus: (score / 50) as i32,
                max_realm: fallback_max,
                grade: grade.to_string(),
                perfection,
                flaws: flaws.clone(),
                creator_name,
                revisions: 0,
            };
            self.world_mut().resource_mut::<CustomArtsRegistry>().methods.insert(art_id.clone(), mdef);
            if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                cult.method = Some(art_id.clone());
            }
        } else {
            let (effect, range, base_dmg, heal, qi_cost) = match spec.kind {
                CustomArtKind::MartialStrike => (TechniqueEffect::Strike, 1, Some(IntRange { min: 5 + (score / 35) as i32, max: 9 + (score / 22) as i32 }), 0, 4),
                CustomArtKind::QiBolt => (TechniqueEffect::Bolt, 4 + (score / 80) as i32, Some(IntRange { min: 4 + (score / 40) as i32, max: 8 + (score / 25) as i32 }), 0, 5),
                CustomArtKind::FootworkLeap => (TechniqueEffect::Leap, 3 + (score / 90) as i32, None, 0, 4),
                CustomArtKind::GuardHeal => (TechniqueEffect::Heal, 1, None, 8 + (score / 20) as i32, 5),
                CustomArtKind::CultivationMethod => unreachable!(),
            };
            let tdef = CustomTechniqueDef {
                id: art_id.clone(),
                name: title.clone(),
                description: format!("Created by {creator_name} along the {} path.", spec.dao),
                effect,
                qi_cost,
                damage: base_dmg,
                heal,
                range,
                accuracy_bonus: 5 + (score / 45) as i32,
                min_realm: None,
                element,
                dao: Some(spec.dao.clone()),
                meridian: Some("ren_vessel".to_string()),
                grade: grade.to_string(),
                perfection,
                flaws: flaws.clone(),
                creator_name,
                revisions: 0,
            };
            self.world_mut().resource_mut::<CustomArtsRegistry>().techniques.insert(art_id.clone(), tdef);
            match self.world_mut().get_mut::<Techniques>(player) {
                Some(mut ts) => ts.0.push(art_id.clone()),
                None => {
                    self.world_mut().entity_mut(player).insert(Techniques(vec![art_id.clone()]));
                }
            }
        }

        self.push_replay(crate::save::ReplayCommand::CreateCustomArt(spec));
        let flaw_note = if flaws.is_empty() {
            "flawless comprehension".to_string()
        } else {
            format!("{} flaw(s): {}", flaws.len(), flaws.iter().map(|f| f.label()).collect::<Vec<_>>().join(", "))
        };
        let msg = format!("You forge [{title}] ({grade}-grade, {perfection}% perfection, {flaw_note})!");
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_CUSTOM_ART);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn revise_custom_art(&mut self, art_id: &str) -> Result<String, String> {
        ensure_custom_arts_registry(self.world_mut());
        let player = self.player().ok_or("No active protagonist.")?;
        let qi_cur = self.world().get::<Qi>(player).map_or(0, |q| q.current);
        if qi_cur < 5 {
            return Err("Need 5 Qi to refine an existing scripture's flaws.".to_string());
        }
        let dao_id = {
            let reg = self.world().resource::<CustomArtsRegistry>();
            if let Some(t) = reg.techniques.get(art_id) {
                t.dao.clone().unwrap_or_else(|| "sword".to_string())
            } else if let Some(m) = reg.methods.get(art_id) {
                m.element.label().to_string()
            } else {
                return Err("Custom art not found.".to_string());
            }
        };
        let score = domain_comprehension_score(self.world(), player, &dao_id, CustomArtKind::MartialStrike);
        if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
            qi.current -= 5;
        }
        let mut reg = self.world_mut().resource_mut::<CustomArtsRegistry>();
        let msg = if let Some(t) = reg.techniques.get_mut(art_id) {
            let removed = if !t.flaws.is_empty() { Some(t.flaws.remove(0)) } else { None };
            t.perfection = (t.perfection + 10 + (score / 60).min(15) as u8).min(100);
            t.revisions = t.revisions.saturating_add(1);
            if let Some(ref mut d) = t.damage {
                d.min += 2;
                d.max += 3;
            }
            if t.heal > 0 {
                t.heal += 4;
            }
            let (ng, _) = grade_for_score(score.max(t.perfection as u32 * 2));
            t.grade = ng.to_string();
            match removed {
                Some(f) => format!("You polish [{}], purging [{}] (Perfection {}%).", t.name, f.label(), t.perfection),
                None => format!("You temper [{}] deeper toward perfection ({}%).", t.name, t.perfection),
            }
        } else if let Some(m) = reg.methods.get_mut(art_id) {
            let removed = if !m.flaws.is_empty() { Some(m.flaws.remove(0)) } else { None };
            m.perfection = (m.perfection + 12).min(100);
            m.revisions = m.revisions.saturating_add(1);
            m.progress_percent += 25;
            m.qi_bonus += 1;
            let (ng, _) = grade_for_score(score.max(m.perfection as u32 * 2));
            m.grade = ng.to_string();
            match removed {
                Some(f) => format!("You revise scripture [{}], eliminating [{}] ({}% perfection).", m.name, f.label(), m.perfection),
                None => format!("You elevate scripture [{}] (+25% speed, {}% perfection).", m.name, m.perfection),
            }
        } else {
            return Err("Custom art not found.".to_string());
        };
        self.push_replay(crate::save::ReplayCommand::ReviseCustomArt(art_id.to_string()));
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn transcribe_art_manual(&mut self, art_id: &str) -> Result<Entity, String> {
        ensure_custom_arts_registry(self.world_mut());
        let player = self.player().ok_or("No active protagonist.")?;
        let blank_slip = self
            .world()
            .get::<Inventory>(player)
            .and_then(|inv| {
                inv.items
                    .iter()
                    .copied()
                    .find(|e| self.world().get::<ItemKind>(*e).is_some_and(|k| k.0 == "blank_jade_slip"))
            })
            .ok_or("Carry a blank dao-scripture jade slip to transcribe this art.")?;

        let (art_name, grade) = {
            let reg = self.world().resource::<CustomArtsRegistry>();
            if let Some(t) = reg.techniques.get(art_id) {
                (t.name.clone(), t.grade.clone())
            } else if let Some(m) = reg.methods.get(art_id) {
                (m.name.clone(), m.grade.clone())
            } else {
                return Err("Custom art not found.".to_string());
            }
        };

        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.retain(|e| *e != blank_slip);
        }
        if self.world().get_entity(blank_slip).is_ok() {
            self.world_mut().despawn(blank_slip);
        }

        let slip = self.spawn_item_entity("inscribed_jade_slip", None).map_err(|e| format!("{e}"))?;
        if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(slip) {
            dn.0 = format!("Jade Slip: {art_name}");
        }
        if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(slip) {
            inst.grade = grade;
            inst.inscribed_art = Some(art_id.to_string());
        }
        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.push(slip);
        }
        crate::skills::practice(self.world_mut(), player, SkillId::TalismanInscription, 2);
        self.push_replay(crate::save::ReplayCommand::TranscribeArtManual(art_id.to_string()));
        push_log(self.world_mut(), format!("You carve [{art_name}] into a spiritual Jade Slip!"));
        Ok(slip)
    }
}
