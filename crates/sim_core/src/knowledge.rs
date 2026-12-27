//! Progressive multi-vector NPC information fog (`NpcKnowledge`) & Divine-Sense `Probe`.
//!
//! Strangers' realm, spirit root, physiques, traits, meridians, techniques, relics, and bonds
//! remain masked behind `???` until discovered through Soul Divine Sense superiority, relationship
//! trust, sparring/combat observation, social skills, or an active [`crate::Action::Probe`].

use crate::components::*;
use crate::content::ContentRegistry;
use crate::grid::GridPos;
use crate::rng::SimRng;
use crate::skills::{SkillId, skill_level};
use crate::social::{Bond, Memory, SocialGraph, has_memory, remember};
use crate::systems::{CurrentActor, GameTime, TurnOutcome, capitalize, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const KNOW_REALM_HP: u16 = 1 << 0;
pub const KNOW_TRAITS: u16 = 1 << 1;
pub const KNOW_ROOT_PHYSIQUE: u16 = 1 << 2;
pub const KNOW_MERIDIANS_WOUNDS: u16 = 1 << 3;
pub const KNOW_SKILLS_ARTS: u16 = 1 << 4;
pub const KNOW_GEAR_WALLET: u16 = 1 << 5;
pub const KNOW_RELATIONS: u16 = 1 << 6;
pub const KNOW_INNER_HEART: u16 = 1 << 7;
pub const KNOW_ALL: u16 = 0xFF;

pub const TOTAL_KNOWLEDGE_SECTORS: u8 = 8;

/// Permanent knowledge bits unlocked by the player's side about each NPC [`StableId`].
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NpcKnowledge(pub BTreeMap<u64, u16>);

impl NpcKnowledge {
    pub fn bits(&self, id: StableId) -> u16 {
        self.0.get(&id.0).copied().unwrap_or(0)
    }

    pub fn unlock(&mut self, id: StableId, bits: u16) -> u16 {
        let entry = self.0.entry(id.0).or_default();
        let added = bits & !*entry;
        *entry |= bits;
        added
    }
}

pub fn count_known_sectors(bits: u16) -> u8 {
    (bits & KNOW_ALL).count_ones() as u8
}

/// Grant permanent knowledge bits about `subject` (only meaningful when player is observing).
pub fn reveal_to_player(world: &mut World, subject: Entity, bits: u16) {
    let Some(sid) = world.get::<StableId>(subject).copied() else { return };
    if world.get::<DirectPlayerControl>(subject).is_some() {
        return;
    }
    world.resource_mut::<NpcKnowledge>().unlock(sid, bits & KNOW_ALL);
}

fn aura_sense_score(world: &World, entity: Entity) -> i32 {
    let reg = world.resource::<ContentRegistry>();
    let realm_order = world
        .get::<Cultivation>(entity)
        .and_then(|c| reg.realms.get(&c.realm))
        .map_or(0, |r| r.order as i32);
    let stage = world.get::<Cultivation>(entity).map_or(0, |c| c.stage as i32);
    let soul = world.get::<ThreePaths>(entity).map_or(0, |p| p.soul_stage as i32);
    let vig = skill_level(world, entity, SkillId::DivineVigilance) as i32;
    realm_order * 3 + stage + soul * 2 + vig
}

/// Combine permanent unlocked bits with passive Divine Sense, Social trust, and companion bonds.
pub fn effective_knowledge(world: &World, viewer: Option<Entity>, subject: Entity) -> u16 {
    let Some(viewer) = viewer else {
        return KNOW_ALL;
    };
    if viewer == subject || world.get::<DirectPlayerControl>(subject).is_some() {
        return KNOW_ALL;
    }
    let Some(sub_id) = world.get::<StableId>(subject).copied() else {
        return KNOW_ALL;
    };
    let Some(view_id) = world.get::<StableId>(viewer).copied() else {
        return KNOW_ALL;
    };
    let concealment = crate::oaths::concealment_of(world, subject) as i32;
    let inner_mask = if concealment == 0 { KNOW_ALL } else { KNOW_ALL & !KNOW_INNER_HEART };
    if world.get::<Companion>(subject).is_some_and(|c| c.leader == view_id.0) {
        return (world.resource::<NpcKnowledge>().bits(sub_id) | inner_mask) & KNOW_ALL;
    }

    let mut bits = world.resource::<NpcKnowledge>().bits(sub_id);

    // 1. Passive Divine Sense superiority (veiled by target's Breath-Veiling Shadow & Concealed AuraStance).
    let viewer_sense = aura_sense_score(world, viewer);
    let stance_veil = if crate::weiya::aura_stance_of(world, subject) == AuraStance::Concealed {
        9
    } else {
        0
    };
    let target_veil = skill_level(world, subject, SkillId::BreathStealth) as i32 + stance_veil;
    let target_sense = aura_sense_score(world, subject) + target_veil;
    let diff = viewer_sense - target_sense;
    if diff >= 0 {
        bits |= KNOW_REALM_HP | KNOW_GEAR_WALLET;
    }
    if diff >= 3 {
        bits |= KNOW_ROOT_PHYSIQUE | KNOW_MERIDIANS_WOUNDS;
    }
    if diff >= 6 {
        bits |= KNOW_ALL & !KNOW_INNER_HEART;
    }
    if diff >= 6 + (concealment / 20) {
        bits |= KNOW_INNER_HEART;
    }

    // 2. Relationship trust & social bonds.
    let now = world.resource::<GameTime>().ticks;
    let fade = world.resource::<ContentRegistry>().rules.memory_fade_ticks;
    if let Some(rel) = world.resource::<SocialGraph>().get(sub_id, view_id) {
        let op = rel.opinion(now, fade);
        if op >= 15 {
            bits |= KNOW_TRAITS;
        }
        if op >= 30 || rel.bonds.iter().any(|b| matches!(b, Bond::Friend | Bond::Master | Bond::Disciple)) {
            bits |= KNOW_REALM_HP | KNOW_TRAITS | KNOW_RELATIONS;
        }
        if op >= 60 || rel.bonds.iter().any(|b| matches!(b, Bond::Spouse | Bond::Partner | Bond::SwornSibling)) {
            bits |= inner_mask;
        }
    }

    // 3. Viewer appraisal skills.
    let tongue = skill_level(world, viewer, SkillId::SilverTongue);
    let vig = skill_level(world, viewer, SkillId::DivineVigilance);
    if tongue >= 2 || vig >= 2 {
        bits |= KNOW_GEAR_WALLET;
    }
    if tongue >= 4 || vig >= 4 {
        bits |= KNOW_TRAITS;
    }
    if tongue >= 6 || vig >= 5 {
        bits |= KNOW_INNER_HEART;
    }

    bits & KNOW_ALL
}

/// Resolve `Action::Probe(target)` on the current actor's turn.
pub fn resolve_probe_intent(world: &mut World) {
    let Some(actor) = world.resource::<CurrentActor>().0 else { return };
    let Some(action) = world.get::<Intent>(actor).and_then(|i| i.0) else { return };
    let crate::Action::Probe(target) = action else { return };
    if let Some(mut intent) = world.get_mut::<Intent>(actor) {
        intent.0 = None;
    }
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    match perform_probe(world, actor, target) {
        Ok(()) => world.resource_mut::<TurnOutcome>().spent = true,
        Err(msg) => {
            if is_player {
                push_log(world, msg);
            }
        }
    }
}

fn perform_probe(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    if actor == target {
        return Err("Turn your inner eye inward via Character Overview instead.".to_string());
    }
    if world.get_entity(target).is_err() || world.get::<Dead>(target).is_some() {
        return Err("There is no living aura there to probe.".to_string());
    }
    let (Some(apos), Some(tpos)) = (world.get::<GridPos>(actor).copied(), world.get::<GridPos>(target).copied()) else {
        return Err("Target position is obscured.".to_string());
    };
    let max_range = world.get::<Vision>(actor).map_or(8, |v| v.radius).max(6);
    if apos.chebyshev(tpos) > max_range {
        return Err("They stand beyond your spiritual sense range.".to_string());
    }
    let sees = world.get::<Viewshed>(actor).is_none_or(|v| v.visible.contains(tpos));
    if !sees {
        return Err("You cannot clearly sense behind solid obstructions.".to_string());
    }

    // Spend 2 Qi for early-stage cultivators without Soul Divine Sense training.
    let soul_stage = world.get::<ThreePaths>(actor).map_or(0, |p| p.soul_stage);
    let qi_cost = if soul_stage >= 1 { 0 } else { 2 };
    if qi_cost > 0
        && let Some(qi) = world.get::<Qi>(actor)
        && qi.max > 0
    {
        if qi.current < qi_cost {
            return Err(format!("Not enough qi to extend Divine Sense ({}/{qi_cost}).", qi.current));
        }
        if let Some(mut q) = world.get_mut::<Qi>(actor) {
            q.current -= qi_cost;
        }
    }

    let (tname, _) = label(world, target);
    if world.get::<DirectPlayerControl>(actor).is_some() {
        crate::tutorial::mark_milestone(world, crate::tutorial::MS_PROBED_OR_INSPECTED_NPC);
    }
    let actor_score = aura_sense_score(world, actor) * 4 + skill_level(world, actor, SkillId::DivineVigilance) as i32 * 3;
    let target_score = aura_sense_score(world, target) * 4 + skill_level(world, target, SkillId::BreathStealth) as i32 * 4;
    let diff = actor_score - target_score;

    let roll = world.resource_mut::<SimRng>().range_inclusive(0, 20);
    if diff + roll >= 14 {
        if world.get::<DisguisedOldMonster>(target).is_some_and(|dm| !dm.unveiled) {
            let _ = crate::chaos::unveil_old_monster(world, actor, target, true);
        }
        if world.get::<DirectPlayerControl>(actor).is_some() {
            reveal_to_player(world, target, KNOW_ALL);
            crate::nemesis::reveal_all(world, target);
        }
        crate::skills::practice(world, actor, SkillId::DivineVigilance, 2);
        crate::persona_stats::grow_persona_stat(
            world,
            actor,
            crate::persona_stats::PersonaAttr::Wit,
            1,
            "reading meridians with Divine Sense",
        );
        push_log_seen(
            world,
            &[actor, target],
            format!("Your Divine Sense glides cleanly past {}'s meridians, reading every secret.", capitalize(&tname)),
        );
    } else if diff + roll >= 4 {
        if world.get::<DirectPlayerControl>(actor).is_some() {
            reveal_to_player(
                world,
                target,
                KNOW_REALM_HP | KNOW_ROOT_PHYSIQUE | KNOW_MERIDIANS_WOUNDS | KNOW_SKILLS_ARTS | KNOW_GEAR_WALLET,
            );
        }
        crate::skills::practice(world, actor, SkillId::DivineVigilance, 1);
        if has_memory(world, target) {
            remember(world, target, actor, "probed my aura", -10, true);
        }
        push_log_seen(
            world,
            &[actor, target],
            format!("Your probe lays bare {}'s realm and roots, though they notice your gaze!", capitalize(&tname)),
        );
    } else {
        // Elder backlash (non-lethal mental jolt + harsh negative memory).
        if let Some(mut h) = world.get_mut::<Health>(actor) {
            let shock = ((target_score - actor_score).clamp(4, 16) / 4).max(2);
            h.current = (h.current - shock).max(1);
        }
        if has_memory(world, target)
            && let (Some(tsid), Some(asid)) = (world.get::<StableId>(target).copied(), world.get::<StableId>(actor).copied())
        {
            let now = world.resource::<GameTime>().ticks;
            world.resource_mut::<SocialGraph>().remember(
                tsid,
                asid,
                Memory {
                    tick: now,
                    reason: "impudently probed my sea of consciousness".to_string(),
                    opinion: -20,
                    fades: true,
                },
            );
        }
        push_log_seen(
            world,
            &[actor, target],
            format!("{}'s vast divine sense snaps back like thunder, rattling your mind!", capitalize(&tname)),
        );
    }
    Ok(())
}
