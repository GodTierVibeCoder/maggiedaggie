//! Gear overhaul systems:
//! - Upper-realm `% Realm Resonance` scaling derived from grade, sub-grade, quality, refinement,
//!   inscriptions, sockets, blood-binding, and artifact spirits.
//! - 8 iconic 2-piece / 4-piece Sect & Dao gear sets.
//! - Combat procs (lifesteal, qi-on-hit, crit, armor-rend, chain lightning, sword arc, dragon roar,
//!   phoenix ember, bleed edge, soul reap, frost chill, vajra thorns).
//! - Deterministic boss unique relic & set-piece drops with provenance history.

use crate::components::*;
use crate::content::ContentRegistry;
use crate::events::{EventQueue, SimEvent};
use crate::grid::GridPos;
use crate::rng::SimRng;
use crate::systems::{GameTime, capitalize, label, push_log_seen};
use bevy_ecs::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub struct GearSetBonus {
    pub pieces: u8,
    pub atk_res_pct: i32,
    pub def_res_pct: i32,
    pub hp_pct: i32,
    pub qi_pct: i32,
    pub speed_bonus: i32,
    pub accuracy_bonus: i32,
    pub crit_chance: i32,
    pub lifesteal_pct: i32,
    pub qi_on_hit: i32,
    pub armor_rend_pct: i32,
    pub tribulation_ward: i32,
    pub weiya_pierce: bool,
    pub passive: Option<&'static str>,
    pub summary: &'static str,
}

#[derive(Debug, Clone)]
pub struct GearSetDef {
    pub id: &'static str,
    pub name: &'static str,
    pub bonuses: [GearSetBonus; 2],
}

#[derive(Debug, Clone)]
pub struct ActiveGearSet {
    pub id: &'static str,
    pub name: &'static str,
    pub count: u8,
    pub active_summaries: Vec<&'static str>,
}

#[derive(Debug, Clone, Default)]
pub struct EquippedGearSummary {
    pub atk_resonance_pct: i32,
    pub def_resonance_pct: i32,
    pub hp_pct: i32,
    pub qi_pct: i32,
    pub speed_bonus: i32,
    pub accuracy_bonus: i32,
    pub crit_chance: i32,
    pub lifesteal_pct: i32,
    pub qi_on_hit: i32,
    pub armor_rend_pct: i32,
    pub tribulation_ward_pct: i32,
    pub weiya_pierce: bool,
    pub passives: BTreeSet<String>,
    pub active_sets: Vec<ActiveGearSet>,
}

const GEAR_SETS: &[GearSetDef] = &[
    GearSetDef {
        id: "azure_cloud_set",
        name: "Azure Cloud Sword Regalia",
        bonuses: [
            GearSetBonus {
                pieces: 2,
                atk_res_pct: 12,
                def_res_pct: 0,
                hp_pct: 0,
                qi_pct: 0,
                speed_bonus: 0,
                accuracy_bonus: 0,
                crit_chance: 0,
                lifesteal_pct: 0,
                qi_on_hit: 4,
                armor_rend_pct: 0,
                tribulation_ward: 0,
                weiya_pierce: false,
                passive: None,
                summary: "(2) +12% ATK Res, +4 Qi/hit",
            },
            GearSetBonus {
                pieces: 4,
                atk_res_pct: 10,
                def_res_pct: 0,
                hp_pct: 0,
                qi_pct: 20,
                speed_bonus: 0,
                accuracy_bonus: 0,
                crit_chance: 10,
                lifesteal_pct: 0,
                qi_on_hit: 0,
                armor_rend_pct: 0,
                tribulation_ward: 0,
                weiya_pierce: false,
                passive: Some("sword_arc"),
                summary: "(4) +20% Qi, +10% Crit, +10% ATK Res, Sword Arc",
            },
        ],
    },
    GearSetDef {
        id: "vajra_monk_set",
        name: "Monastic Vajra Vestments",
        bonuses: [
            GearSetBonus {
                pieces: 2,
                atk_res_pct: 0,
                def_res_pct: 12,
                hp_pct: 18,
                qi_pct: 0,
                speed_bonus: 0,
                accuracy_bonus: 0,
                crit_chance: 0,
                lifesteal_pct: 0,
                qi_on_hit: 0,
                armor_rend_pct: 0,
                tribulation_ward: 0,
                weiya_pierce: false,
                passive: None,
                summary: "(2) +18% HP, +12% DEF Res",
            },
            GearSetBonus {
                pieces: 4,
                atk_res_pct: 0,
                def_res_pct: 15,
                hp_pct: 0,
                qi_pct: 0,
                speed_bonus: 0,
                accuracy_bonus: 0,
                crit_chance: 0,
                lifesteal_pct: 0,
                qi_on_hit: 0,
                armor_rend_pct: 0,
                tribulation_ward: 25,
                weiya_pierce: false,
                passive: Some("vajra_thorns"),
                summary: "(4) +25% Trib Ward, +15% DEF Res, Vajra Thorns",
            },
        ],
    },
    GearSetDef {
        id: "black_wind_set",
        name: "Black Wind Blood-Saber Kit",
        bonuses: [
            GearSetBonus {
                pieces: 2,
                atk_res_pct: 0,
                def_res_pct: 0,
                hp_pct: 0,
                qi_pct: 0,
                speed_bonus: 0,
                accuracy_bonus: 0,
                crit_chance: 0,
                lifesteal_pct: 10,
                qi_on_hit: 0,
                armor_rend_pct: 0,
                tribulation_ward: 0,
                weiya_pierce: false,
                passive: Some("bleed_edge"),
                summary: "(2) +10% Lifesteal, Bleed Edge",
            },
            GearSetBonus {
                pieces: 4,
                atk_res_pct: 20,
                def_res_pct: 0,
                hp_pct: 0,
                qi_pct: 0,
                speed_bonus: 0,
                accuracy_bonus: 0,
                crit_chance: 12,
                lifesteal_pct: 8,
                qi_on_hit: 0,
                armor_rend_pct: 0,
                tribulation_ward: 0,
                weiya_pierce: false,
                passive: None,
                summary: "(4) +20% ATK Res, +12% Crit, +8% Lifesteal",
            },
        ],
    },
    GearSetDef {
        id: "beggar_set",
        name: "Gaibang Wandering Beggar Attire",
        bonuses: [
            GearSetBonus {
                pieces: 2,
                atk_res_pct: 0,
                def_res_pct: 0,
                hp_pct: 0,
                qi_pct: 0,
                speed_bonus: 12,
                accuracy_bonus: 10,
                crit_chance: 0,
                lifesteal_pct: 0,
                qi_on_hit: 0,
                armor_rend_pct: 0,
                tribulation_ward: 0,
                weiya_pierce: false,
                passive: None,
                summary: "(2) +12 Speed, +10 Accuracy",
            },
            GearSetBonus {
                pieces: 4,
                atk_res_pct: 15,
                def_res_pct: 12,
                hp_pct: 0,
                qi_pct: 0,
                speed_bonus: 8,
                accuracy_bonus: 0,
                crit_chance: 10,
                lifesteal_pct: 0,
                qi_on_hit: 0,
                armor_rend_pct: 0,
                tribulation_ward: 0,
                weiya_pierce: false,
                passive: None,
                summary: "(4) +15% ATK Res, +12% DEF Res, +10% Crit, +8 Speed",
            },
        ],
    },
    GearSetDef {
        id: "imperial_set",
        name: "Imperial Six-Doors Panoply",
        bonuses: [
            GearSetBonus {
                pieces: 2,
                atk_res_pct: 0,
                def_res_pct: 15,
                hp_pct: 0,
                qi_pct: 0,
                speed_bonus: 0,
                accuracy_bonus: 0,
                crit_chance: 0,
                lifesteal_pct: 0,
                qi_on_hit: 0,
                armor_rend_pct: 15,
                tribulation_ward: 0,
                weiya_pierce: false,
                passive: None,
                summary: "(2) +15% DEF Res, +15% Armor-Rend",
            },
            GearSetBonus {
                pieces: 4,
                atk_res_pct: 18,
                def_res_pct: 0,
                hp_pct: 14,
                qi_pct: 0,
                speed_bonus: 0,
                accuracy_bonus: 0,
                crit_chance: 0,
                lifesteal_pct: 0,
                qi_on_hit: 0,
                armor_rend_pct: 12,
                tribulation_ward: 0,
                weiya_pierce: false,
                passive: None,
                summary: "(4) +18% ATK Res, +14% HP, +12% Armor-Rend",
            },
        ],
    },
    GearSetDef {
        id: "dragon_set",
        name: "Primordial Dragon-Scale Raiment",
        bonuses: [
            GearSetBonus {
                pieces: 2,
                atk_res_pct: 0,
                def_res_pct: 20,
                hp_pct: 25,
                qi_pct: 0,
                speed_bonus: 0,
                accuracy_bonus: 0,
                crit_chance: 0,
                lifesteal_pct: 0,
                qi_on_hit: 0,
                armor_rend_pct: 0,
                tribulation_ward: 0,
                weiya_pierce: false,
                passive: None,
                summary: "(2) +25% HP, +20% DEF Res",
            },
            GearSetBonus {
                pieces: 4,
                atk_res_pct: 25,
                def_res_pct: 0,
                hp_pct: 0,
                qi_pct: 0,
                speed_bonus: 0,
                accuracy_bonus: 0,
                crit_chance: 0,
                lifesteal_pct: 0,
                qi_on_hit: 0,
                armor_rend_pct: 0,
                tribulation_ward: 30,
                weiya_pierce: true,
                passive: Some("dragon_roar"),
                summary: "(4) +25% ATK Res, +30% Trib Ward, Weiya Pierce, Dragon Roar",
            },
        ],
    },
    GearSetDef {
        id: "diyu_yama_set",
        name: "Ten-Hall Yama Nether Shroud",
        bonuses: [
            GearSetBonus {
                pieces: 2,
                atk_res_pct: 0,
                def_res_pct: 0,
                hp_pct: 0,
                qi_pct: 20,
                speed_bonus: 0,
                accuracy_bonus: 0,
                crit_chance: 0,
                lifesteal_pct: 12,
                qi_on_hit: 0,
                armor_rend_pct: 0,
                tribulation_ward: 0,
                weiya_pierce: false,
                passive: None,
                summary: "(2) +20% Qi, +12% Lifesteal",
            },
            GearSetBonus {
                pieces: 4,
                atk_res_pct: 24,
                def_res_pct: 0,
                hp_pct: 0,
                qi_pct: 0,
                speed_bonus: 0,
                accuracy_bonus: 0,
                crit_chance: 0,
                lifesteal_pct: 0,
                qi_on_hit: 0,
                armor_rend_pct: 25,
                tribulation_ward: 0,
                weiya_pierce: false,
                passive: Some("soul_reap"),
                summary: "(4) +24% ATK Res, +25% Armor-Rend, Soul Reap",
            },
        ],
    },
    GearSetDef {
        id: "celestial_court_set",
        name: "Celestial Empyrean Court Panoply",
        bonuses: [
            GearSetBonus {
                pieces: 2,
                atk_res_pct: 30,
                def_res_pct: 25,
                hp_pct: 0,
                qi_pct: 25,
                speed_bonus: 0,
                accuracy_bonus: 0,
                crit_chance: 0,
                lifesteal_pct: 0,
                qi_on_hit: 0,
                armor_rend_pct: 0,
                tribulation_ward: 0,
                weiya_pierce: false,
                passive: None,
                summary: "(2) +30% ATK Res, +25% DEF Res, +25% Qi",
            },
            GearSetBonus {
                pieces: 4,
                atk_res_pct: 35,
                def_res_pct: 0,
                hp_pct: 0,
                qi_pct: 0,
                speed_bonus: 0,
                accuracy_bonus: 0,
                crit_chance: 16,
                lifesteal_pct: 0,
                qi_on_hit: 0,
                armor_rend_pct: 0,
                tribulation_ward: 35,
                weiya_pierce: true,
                passive: Some("chain_lightning"),
                summary: "(4) +35% ATK Res, +35% Trib Ward, +16% Crit, Weiya Pierce, Lightning",
            },
        ],
    },
];

pub fn set_def(set_id: &str) -> Option<&'static GearSetDef> {
    GEAR_SETS.iter().find(|s| s.id == set_id)
}

pub fn passive_label(id: &str) -> &'static str {
    match id {
        "sword_arc" => "Sword Arc",
        "vajra_thorns" => "Vajra Thorns",
        "bleed_edge" => "Bleed Edge",
        "dragon_roar" => "Dragon Roar",
        "soul_reap" => "Soul Reap",
        "chain_lightning" => "Chain Lightning",
        "phoenix_ember" => "Phoenix Ember",
        "frost_chill" => "Frost Chill",
        other => {
            if other.is_empty() { "" } else { "Relic Passive" }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArtifactSpiritTier {
    pub label: &'static str,
    pub res_mult_pct: i32,
    pub stat_pct_bonus: i64,
    pub flat_bonus: i32,
    pub crit_chance: i32,
    pub qi_on_hit: i32,
    pub next_opinion: Option<i32>,
}

pub fn artifact_spirit_tier(opinion: i32) -> ArtifactSpiritTier {
    if opinion >= 90 {
        ArtifactSpiritTier {
            label: "Soul-Linked",
            res_mult_pct: 128,
            stat_pct_bonus: 28,
            flat_bonus: 3,
            crit_chance: 6,
            qi_on_hit: 2,
            next_opinion: None,
        }
    } else if opinion >= 60 {
        ArtifactSpiritTier {
            label: "Harmonized",
            res_mult_pct: 118,
            stat_pct_bonus: 18,
            flat_bonus: 2,
            crit_chance: 4,
            qi_on_hit: 0,
            next_opinion: Some(90),
        }
    } else if opinion >= 25 {
        ArtifactSpiritTier {
            label: "Awakened",
            res_mult_pct: 110,
            stat_pct_bonus: 10,
            flat_bonus: 1,
            crit_chance: 0,
            qi_on_hit: 0,
            next_opinion: Some(60),
        }
    } else {
        ArtifactSpiritTier {
            label: "Dormant",
            res_mult_pct: 100,
            stat_pct_bonus: 0,
            flat_bonus: 0,
            crit_chance: 0,
            qi_on_hit: 0,
            next_opinion: Some(25),
        }
    }
}

pub fn artifact_spirit_opinion(world: &World, spirit_id: u64, wielder: Entity) -> i32 {
    let Some(wid) = world.get::<StableId>(wielder).copied() else {
        return 0;
    };
    let now = world.resource::<GameTime>().ticks;
    let fade = world.resource::<ContentRegistry>().rules.memory_fade_ticks;
    world
        .resource::<crate::social::SocialGraph>()
        .get(StableId(spirit_id), wid)
        .map_or(0, |r| r.opinion(now, fade))
}

pub fn five_phase_generates(a: crate::content::Element, b: crate::content::Element) -> bool {
    use crate::content::Element as E;
    matches!(
        (a, b),
        (E::Wood, E::Fire)
            | (E::Fire, E::Earth)
            | (E::Earth, E::Metal)
            | (E::Metal, E::Water)
            | (E::Water, E::Wood)
    )
}

pub fn item_elemental_harmony(reg: &ContentRegistry, inst: &ItemInstance) -> Option<String> {
    let elems: Vec<crate::content::Element> = inst
        .enchantments
        .iter()
        .filter_map(|eid| reg.enchantments.get(eid).and_then(|e| e.element))
        .collect();
    if elems.len() >= 2 {
        let (e1, e2) = (elems[0], elems[1]);
        if five_phase_generates(e1, e2) {
            return Some(format!("Five-Phase Harmony ({e1:?} -> {e2:?}, +6% Res)"));
        }
        if five_phase_generates(e2, e1) {
            return Some(format!("Five-Phase Harmony ({e2:?} -> {e1:?}, +6% Res)"));
        }
    }
    if let Some(mat_elem) = inst
        .material_id
        .as_deref()
        .and_then(|mid| reg.materials.get(mid))
        .and_then(|m| m.element)
    {
        for e in elems {
            if e == mat_elem || five_phase_generates(mat_elem, e) || five_phase_generates(e, mat_elem) {
                return Some(format!("Material Harmony ({e:?}, +6% Res)"));
            }
        }
    }
    None
}

/// Under-realmed or cracked penalty factor (`50` = half, `100` = full).
fn penalty_scale_pct(world: &World, item: Entity, wielder: Option<Entity>) -> i32 {
    let reg = world.resource::<ContentRegistry>();
    let Some(inst) = world.get::<ItemInstance>(item) else { return 100 };
    let mut scale = 100i32;
    if let (Some(w), Some(req)) = (wielder, reg.grades.get(&inst.grade).and_then(|g| g.wield_realm.as_ref())) {
        let have = world.get::<Cultivation>(w).and_then(|c| reg.realms.get(&c.realm)).map_or(0, |r| r.order);
        let need = reg.realms.get(req).map_or(0, |r| r.order);
        if have < need {
            scale = scale * reg.rules.underleveled_wield_percent as i32 / 100;
        }
    }
    if inst.cracked {
        scale = (scale / 2).max(10);
    }
    scale
}

/// Effective `% Realm Resonance` contributed by a single item.
pub fn item_resonance_pct(world: &World, item: Entity, wielder: Option<Entity>) -> i32 {
    let Some(inst) = world.get::<ItemInstance>(item) else { return 0 };
    if inst.is_broken() {
        return 0;
    }
    let Some(def) = crate::items::item_def(world, item) else { return 0 };
    let reg = world.resource::<ContentRegistry>();
    let grade = reg.grades.get(&inst.grade);
    let quality = reg.qualities.get(&inst.quality);
    let g_ord = grade.map_or(0, |g| g.order);
    let mut base = grade.map_or(0, |g| g.resonance_pct as i32) + def.resonance_bonus;
    if base > 0 {
        let sub_step = if g_ord >= 3 { 3 } else if g_ord >= 1 { 2 } else { 0 };
        base += inst.sub_grade as i32 * sub_step;
        if let Some(q) = quality {
            base += (q.stat_percent as i32 - 100) / 5;
        }
        base += inst.refinement as i32 * 2;
    }
    let mut extra = 0i32;
    for eid in &inst.enchantments {
        if let Some(e) = reg.enchantments.get(eid) {
            extra += e.resonance_pct;
        }
    }
    for sid in &inst.sockets {
        if let Some(s) = reg.items.get(sid) {
            extra += s.socket_resonance_pct;
        }
    }
    if item_elemental_harmony(reg, inst).is_some() {
        extra += 6;
    }
    let mut total = (base + extra).max(0);
    if let Some(owner) = inst.bound_to {
        let wid = wielder.and_then(|w| world.get::<StableId>(w).map(|s| s.0));
        if wid == Some(owner) {
            total = total * 115 / 100;
        } else if wid.is_some() {
            total /= 2;
        }
    }
    if let (Some(sid), Some(w)) = (inst.spirit_id, wielder) {
        let tier = artifact_spirit_tier(artifact_spirit_opinion(world, sid, w));
        total = total * tier.res_mult_pct / 100;
    }
    let pscale = penalty_scale_pct(world, item, wielder);
    (total * pscale / 100).max(0)
}

/// Active gear sets worn by `actor`.
pub fn active_sets_for(world: &World, actor: Entity) -> Vec<ActiveGearSet> {
    let counts = set_counts_for(world, actor);
    let mut out = Vec::new();
    for (sid, cnt) in counts {
        if let Some(def) = set_def(&sid) {
            let summaries: Vec<&'static str> = def
                .bonuses
                .iter()
                .filter(|b| cnt >= b.pieces)
                .map(|b| b.summary)
                .collect();
            if !summaries.is_empty() {
                out.push(ActiveGearSet {
                    id: def.id,
                    name: def.name,
                    count: cnt,
                    active_summaries: summaries,
                });
            }
        }
    }
    out
}

fn set_counts_for(world: &World, actor: Entity) -> BTreeMap<String, u8> {
    let mut counts: BTreeMap<String, u8> = BTreeMap::new();
    let Some(body) = world.get::<Body>(actor) else { return counts };
    for part in body.parts.iter().filter(|p| !p.internal && p.condition != PartCondition::Severed) {
        let Some(item) = part.equipped else { continue };
        if world.get::<ItemInstance>(item).is_some_and(|i| i.is_broken()) {
            continue;
        }
        if let Some(sid) = crate::items::item_def(world, item).and_then(|d| d.set_id.as_deref()) {
            *counts.entry(sid.to_string()).or_insert(0) += 1;
        }
    }
    counts
}

/// Full aggregated stats, passives, and set bonuses across all equipped working items.
pub fn equipped_gear_summary(world: &World, actor: Entity) -> EquippedGearSummary {
    let mut out = EquippedGearSummary::default();
    let Some(body) = world.get::<Body>(actor) else { return out };
    let reg = world.resource::<ContentRegistry>();

    let mut counts: BTreeMap<String, u8> = BTreeMap::new();
    for part in body.parts.iter().filter(|p| !p.internal && p.condition != PartCondition::Severed) {
        let Some(item) = part.equipped else { continue };
        let inst = world.get::<ItemInstance>(item);
        if inst.is_some_and(|i| i.is_broken()) {
            continue;
        }
        let Some(def) = crate::items::item_def(world, item) else { continue };
        let res = item_resonance_pct(world, item, Some(actor));
        let pscale = penalty_scale_pct(world, item, Some(actor));
        let scale_stat = |v: i32| (v * pscale + 50) / 100;

        match part.kind.as_str() {
            "hand" => {
                out.atk_resonance_pct += res;
            }
            "waist" | "ring" | "arm" => {
                out.atk_resonance_pct += res / 2;
                out.def_resonance_pct += res / 2;
            }
            _ => {
                out.def_resonance_pct += res;
            }
        }
        out.hp_pct += scale_stat(def.hp_pct);
        out.qi_pct += scale_stat(def.qi_pct);
        out.speed_bonus += scale_stat(def.speed_bonus);
        out.accuracy_bonus += scale_stat(def.accuracy_bonus);
        out.crit_chance += scale_stat(def.crit_chance);
        out.lifesteal_pct += scale_stat(def.lifesteal_pct);
        out.qi_on_hit += scale_stat(def.qi_on_hit);
        out.armor_rend_pct += scale_stat(def.armor_rend_pct);
        out.tribulation_ward_pct += scale_stat(def.tribulation_ward);
        if let Some(pid) = &def.passive_id {
            out.passives.insert(pid.clone());
        }
        if let Some(sid) = &def.set_id {
            *counts.entry(sid.clone()).or_insert(0) += 1;
        }
        if let Some(inst) = inst {
            for eid in &inst.enchantments {
                if let Some(enc) = reg.enchantments.get(eid) {
                    out.hp_pct += scale_stat(enc.hp_pct);
                    out.qi_pct += scale_stat(enc.qi_pct);
                    out.speed_bonus += scale_stat(enc.speed_bonus);
                    out.accuracy_bonus += scale_stat(enc.accuracy_bonus);
                    out.crit_chance += scale_stat(enc.crit_chance);
                    out.lifesteal_pct += scale_stat(enc.lifesteal_pct);
                    out.qi_on_hit += scale_stat(enc.qi_on_hit);
                    out.armor_rend_pct += scale_stat(enc.armor_rend_pct);
                    out.tribulation_ward_pct += scale_stat(enc.tribulation_ward);
                    if enc.weiya_pierce {
                        out.weiya_pierce = true;
                    }
                    if let Some(pid) = &enc.passive_id {
                        out.passives.insert(pid.clone());
                    }
                }
            }
            if let Some(sid) = inst.spirit_id {
                let tier = artifact_spirit_tier(artifact_spirit_opinion(world, sid, actor));
                out.crit_chance += tier.crit_chance;
                out.qi_on_hit += tier.qi_on_hit;
            }
            if let Some(curio) = &inst.curio {
                match &curio.power {
                    crate::proc_systems::CurioPower::BloodthirstyEdge => {
                        out.atk_resonance_pct += 20;
                        out.lifesteal_pct += 6;
                    }
                    crate::proc_systems::CurioPower::SpiritSiphon => {
                        out.qi_on_hit += 4;
                    }
                    crate::proc_systems::CurioPower::WeiyaNullifier => {
                        out.weiya_pierce = true;
                    }
                    crate::proc_systems::CurioPower::TribulationAttractor => {
                        out.tribulation_ward_pct += 25;
                    }
                    crate::proc_systems::CurioPower::SoulWhisperer => {
                        out.accuracy_bonus += 6;
                    }
                    crate::proc_systems::CurioPower::PhaseBlinkOnHit
                    | crate::proc_systems::CurioPower::SurfacePainter(_)
                    | crate::proc_systems::CurioPower::GuFeeder
                    | crate::proc_systems::CurioPower::CorpseEcho
                    | crate::proc_systems::CurioPower::DaoResonator(_) => {
                        out.atk_resonance_pct += 10;
                    }
                }
            }
        }
        if def.tags.iter().any(|t| t == "weiya_pierce") {
            out.weiya_pierce = true;
        }
    }

    for (sid, cnt) in counts {
        if let Some(def) = set_def(&sid) {
            let mut active_summaries = Vec::new();
            for b in &def.bonuses {
                if cnt >= b.pieces {
                    out.atk_resonance_pct += b.atk_res_pct;
                    out.def_resonance_pct += b.def_res_pct;
                    out.hp_pct += b.hp_pct;
                    out.qi_pct += b.qi_pct;
                    out.speed_bonus += b.speed_bonus;
                    out.accuracy_bonus += b.accuracy_bonus;
                    out.crit_chance += b.crit_chance;
                    out.lifesteal_pct += b.lifesteal_pct;
                    out.qi_on_hit += b.qi_on_hit;
                    out.armor_rend_pct += b.armor_rend_pct;
                    out.tribulation_ward_pct += b.tribulation_ward;
                    if b.weiya_pierce {
                        out.weiya_pierce = true;
                    }
                    if let Some(pid) = b.passive {
                        out.passives.insert(pid.to_string());
                    }
                    active_summaries.push(b.summary);
                }
            }
            if !active_summaries.is_empty() {
                out.active_sets.push(ActiveGearSet {
                    id: def.id,
                    name: def.name,
                    count: cnt,
                    active_summaries,
                });
            }
        }
    }

    out.atk_resonance_pct = out.atk_resonance_pct.clamp(0, 140);
    out.def_resonance_pct = out.def_resonance_pct.clamp(0, 130);
    out.hp_pct = out.hp_pct.clamp(0, 160);
    out.qi_pct = out.qi_pct.clamp(0, 180);
    out.crit_chance = out.crit_chance.clamp(0, 65);
    out.lifesteal_pct = out.lifesteal_pct.clamp(0, 45);
    out.armor_rend_pct = out.armor_rend_pct.clamp(0, 65);
    out.tribulation_ward_pct = out.tribulation_ward_pct.clamp(0, 55);
    out
}

/// Concise readout of resonance, stat mods, and passive traits on a single item.
pub fn item_passive_summary(world: &World, item: Entity, wielder: Option<Entity>) -> String {
    let Some(def) = crate::items::item_def(world, item) else { return String::new() };
    let reg = world.resource::<ContentRegistry>();
    let inst = world.get::<ItemInstance>(item);
    let mut parts: Vec<String> = Vec::new();
    let res = item_resonance_pct(world, item, wielder);
    if res > 0 {
        parts.push(format!("Res +{res}%"));
    }
    let mut hp = def.hp_pct;
    let mut qi = def.qi_pct;
    let mut spd = def.speed_bonus;
    let mut acc = def.accuracy_bonus;
    let mut crit = def.crit_chance;
    let mut ls = def.lifesteal_pct;
    let mut qih = def.qi_on_hit;
    let mut rend = def.armor_rend_pct;
    let mut ward = def.tribulation_ward;
    let mut weiya = def.tags.iter().any(|t| t == "weiya_pierce");
    let mut passives: BTreeSet<&str> = BTreeSet::new();
    if let Some(p) = def.passive_id.as_deref() {
        passives.insert(p);
    }
    if let Some(inst) = inst {
        for eid in &inst.enchantments {
            if let Some(enc) = reg.enchantments.get(eid) {
                hp += enc.hp_pct;
                qi += enc.qi_pct;
                spd += enc.speed_bonus;
                acc += enc.accuracy_bonus;
                crit += enc.crit_chance;
                ls += enc.lifesteal_pct;
                qih += enc.qi_on_hit;
                rend += enc.armor_rend_pct;
                ward += enc.tribulation_ward;
                weiya |= enc.weiya_pierce;
                if let Some(p) = enc.passive_id.as_deref() {
                    passives.insert(p);
                }
            }
        }
        if item_elemental_harmony(reg, inst).is_some() {
            parts.push("Harmony +6% Res".to_string());
        }
        if let (Some(sid), Some(w)) = (inst.spirit_id, wielder) {
            let tier = artifact_spirit_tier(artifact_spirit_opinion(world, sid, w));
            crit += tier.crit_chance;
            qih += tier.qi_on_hit;
        }
    }
    if hp != 0 { parts.push(format!("{hp:+}% HP")); }
    if qi != 0 { parts.push(format!("{qi:+}% Qi")); }
    if spd != 0 { parts.push(format!("{spd:+} Spd")); }
    if acc != 0 { parts.push(format!("{acc:+} Acc")); }
    if crit != 0 { parts.push(format!("{crit:+}% Crit")); }
    if ls != 0 { parts.push(format!("{ls:+}% LS")); }
    if qih != 0 { parts.push(format!("{qih:+} Qi/hit")); }
    if rend != 0 { parts.push(format!("{rend:+}% Rend")); }
    if ward != 0 { parts.push(format!("{ward:+}% Ward")); }
    if weiya { parts.push("Weiya Pierce".to_string()); }
    for p in passives {
        let lbl = passive_label(p);
        if !lbl.is_empty() {
            parts.push(lbl.to_string());
        }
    }
    parts.join(", ")
}

/// Set name, worn count by `actor`, and bonus descriptions for an item belonging to a set.
pub fn item_set_info(world: &World, item: Entity, actor: Entity) -> Option<(String, u8, Vec<String>)> {
    let sid = crate::items::item_def(world, item)?.set_id.as_deref()?;
    let def = set_def(sid)?;
    let count = set_counts_for(world, actor).get(sid).copied().unwrap_or(0);
    let lines = def.bonuses.iter().map(|b| b.summary.to_string()).collect();
    Some((def.name.to_string(), count, lines))
}

/// Trigger post-hit gear & set passives (lifesteal, qi-on-hit, arc, ember, soul reap, chill, thorns).
pub(crate) fn trigger_combat_gear_procs(
    world: &mut World,
    attacker: Entity,
    target: Entity,
    amount: i32,
    att_gear: &EquippedGearSummary,
    def_gear: &EquippedGearSummary,
) {
    if amount <= 0 {
        return;
    }
    if att_gear.lifesteal_pct > 0
        && let Some(mut hp) = world.get_mut::<Health>(attacker)
    {
        let heal = ((amount as i64 * att_gear.lifesteal_pct as i64) / 100).max(1) as i32;
        hp.current = (hp.current + heal).min(hp.max);
    }
    if att_gear.qi_on_hit > 0
        && let Some(mut qi) = world.get_mut::<Qi>(attacker)
    {
        qi.current = (qi.current + att_gear.qi_on_hit).min(qi.max);
    }
    if att_gear.passives.contains("frost_chill")
        && let Some(mut en) = world.get_mut::<Energy>(target)
    {
        en.current = (en.current - 25).max(-50);
    }
    if att_gear.passives.contains("soul_reap") {
        let siphon = ((amount as i64 * 15) / 100).max(1) as i32;
        if let Some(mut hp) = world.get_mut::<Health>(attacker) {
            hp.current = (hp.current + siphon).min(hp.max);
        }
        if let Some(mut qi) = world.get_mut::<Qi>(attacker) {
            qi.current = (qi.current + siphon).min(qi.max);
        }
    }
    let has_arc = att_gear.passives.contains("chain_lightning")
        || att_gear.passives.contains("sword_arc")
        || att_gear.passives.contains("dragon_roar");
    if has_arc && world.resource_mut::<SimRng>().chance(30) {
        let tpos = world.get::<GridPos>(target).copied();
        let att_fac = world.get::<Faction>(attacker).map(|f| f.0.clone()).unwrap_or_default();
        if let Some(tp) = tpos {
            let max_arcs = if att_gear.passives.contains("dragon_roar") { 2 } else { 1 };
            let splash_targets: Vec<Entity> = {
                let mut q = world.query_filtered::<(Entity, &GridPos, &Faction), (With<BlocksMovement>, Without<Dead>)>();
                q.iter(world)
                    .filter(|(e, p, f)| {
                        *e != attacker && *e != target && f.0 != att_fac && p.chebyshev(tp) <= 2
                    })
                    .take(max_arcs)
                    .map(|(e, _, _)| e)
                    .collect()
            };
            let arc_dmg = ((amount as i64 * 35) / 100).max(1) as i32;
            let arc_label = if att_gear.passives.contains("dragon_roar") {
                "dragon roar"
            } else if att_gear.passives.contains("chain_lightning") {
                "chain lightning"
            } else {
                "sword arc"
            };
            for st in splash_targets {
                world.resource_mut::<EventQueue>().push(SimEvent::Damage {
                    target: st,
                    source: Some(attacker),
                    amount: arc_dmg,
                });
                let (sname, _) = label(world, st);
                push_log_seen(world, &[attacker, st], format!("Your {arc_label} splashes {arc_dmg} damage onto {sname}!"));
            }
        }
    }
    if (att_gear.passives.contains("phoenix_ember") || att_gear.passives.contains("bleed_edge"))
        && world.resource_mut::<SimRng>().chance(30)
    {
        let dot_dmg = ((amount as i64 * 20) / 100).max(1) as i32;
        let kind_name = if att_gear.passives.contains("phoenix_ember") {
            "phoenix ember"
        } else {
            "bleeding gash"
        };
        world.resource_mut::<EventQueue>().push(SimEvent::Damage {
            target,
            source: Some(attacker),
            amount: dot_dmg,
        });
        let (tname, _) = label(world, target);
        push_log_seen(world, &[attacker, target], format!("A {kind_name} deals {dot_dmg} extra damage to {tname}!"));
    }
    if def_gear.passives.contains("vajra_thorns")
        && let (Some(ap), Some(tp)) = (world.get::<GridPos>(attacker).copied(), world.get::<GridPos>(target).copied())
        && ap.chebyshev(tp) <= 1
    {
        let refl = ((amount as i64 * 15) / 100).max(1) as i32;
        world.resource_mut::<EventQueue>().push(SimEvent::Damage {
            target: attacker,
            source: Some(target),
            amount: refl,
        });
        let (aname, _) = label(world, attacker);
        push_log_seen(world, &[attacker, target], format!("Vajra Thorns reflect {refl} damage into {aname}!"));
    }
}

/// Deterministically drop signature Unique Relics or tier-appropriate Set pieces from slain bosses.
pub(crate) fn drop_boss_unique_or_set_gear(world: &mut World, entity: Entity, killer: Option<Entity>) {
    let Some(pos) = world.get::<GridPos>(entity).copied() else { return };
    let cid = world.get::<CreatureKind>(entity).map(|k| k.0.clone()).unwrap_or_default();
    let is_guardian = world.get::<crate::dungeon::RealmGuardian>(entity).is_some();
    let sid = world.get::<StableId>(entity).map_or(0, |s| s.0);
    let seed = world.resource::<crate::rng::WorldSeed>().0;
    let mut rng = SimRng::derive(seed ^ sid.wrapping_mul(0xBF58_476D_1CE4_E5B9), 0x6EA2_0001);

    let pool: Vec<&'static str> = match cid.as_str() {
        "jade_sovereign_haotian" => vec![
            "haotian_celestial_jian",
            "haotian_jade_seal_sash",
            "empyrean_dao_sovereign_ring",
        ],
        "primordial_jade_horn_dragon" => vec!["primordial_dragon_band", "dragon_pearl_waist_jade"],
        "nine_plume_astral_roc" => vec!["astral_roc_feather_boots", "phoenix_plume_fan"],
        "star_iron_void_behemoth" => vec!["void_behemoth_gauntlets", "starfall_heaven_jian"],
        "abyssal_nether_qilin" => vec!["qilin_scale_greaves", "dragon_scale_war_robe"],
        "diyu_yama_judge" => vec!["yama_soul_judge_staff", "yama_karma_mirror_belt"],
        "fallen_star_monarch" => vec!["demon_sovereign_dao", "nine_heavens_immortal_jian"],
        "heavenly_marshal_warden" => vec!["marshal_heaven_halberd", "celestial_gold_vambraces"],
        "bandit_chief" => vec!["black_wind_blood_dao", "black_wind_skull_belt"],
        "sect_elder" | "law_enforcement_elder" => vec!["azure_cloud_jian", "jade_clarity_pendant"],
        "monastic_abbot" => vec!["arhat_zen_staff", "vajra_prayer_sash"],
        "vagrant_beggar_elder" => vec!["green_jade_dog_staff", "beggar_wind_sandals"],
        _ if is_guardian => {
            let ord = world
                .get::<Cultivation>(entity)
                .and_then(|c| world.resource::<ContentRegistry>().realms.get(&c.realm))
                .map_or(0, |r| r.order);
            if ord >= 11 {
                vec!["nine_heavens_immortal_jian", "nether_shatter_dao", "nether_bone_ring"]
            } else if ord >= 6 {
                vec!["starfall_heaven_jian", "asura_cleaver_dao", "thunder_marrow_ring"]
            } else {
                vec!["frost_jade_jian", "crimson_tiger_dao", "sword_heart_jade_ring"]
            }
        }
        _ => Vec::new(),
    };
    if pool.is_empty() {
        return;
    }
    let pick = pool[rng.below(pool.len() as u32) as usize];
    if !world.resource::<ContentRegistry>().items.contains_key(pick) {
        return;
    }
    let Some(item_e) = crate::items::spawn_standard_item(world, pick) else { return };
    let (boss_name, _) = label(world, entity);
    let killer_name = killer.map_or_else(|| "Fate".to_string(), |k| label(world, k).0);
    let (yr, era) = world
        .get_resource::<crate::world_sim::WorldState>()
        .map_or_else(|| (1, "Age of Dawning Meridians".to_string()), |ws| (ws.history.current_year, ws.history.active_era_name().to_string()));
    if let Some(mut inst) = world.get_mut::<ItemInstance>(item_e) {
        inst.history = Some(crate::world_history::ItemHistory {
            artifact_title: Some(format!("Trophy of {}", capitalize(&boss_name))),
            creator: capitalize(&boss_name),
            forged_year: yr,
            era_name: era.clone(),
            past_owners: vec![capitalize(&boss_name)],
            notable_kills: Vec::new(),
            provenance_events: vec![format!("Yr {yr} ({era}): Claimed from {} by {killer_name}.", capitalize(&boss_name))],
        });
    }
    crate::items::place_on_ground(world, item_e, pos);
    let iname = crate::items::display_name(world, item_e);
    push_log_seen(world, &[entity], format!("{} leaves behind a gleaming relic: {iname}!", capitalize(&boss_name)));
}
