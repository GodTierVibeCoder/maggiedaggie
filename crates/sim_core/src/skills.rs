//! Skills: foundational martial, footwork, cultivation, and craft proficiencies (`Dual Wielding` + 12 hidden skills).
//!
//! Creatures start without awakened skills (`level == 0`). Repeated practice through actual
//! actions awakens a skill at Lv 1 and advances it up to Lv 10, turning steep untrained penalties
//! (like wild off-hand strikes while dual-wielding) into hard-earned mastery.

use crate::components::StableId;
use crate::systems::{capitalize, label, push_log_seen};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_SKILL_LEVEL: u8 = 10;

/// Every core skill proficiency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillId {
    DualWielding,
    OneArmedBalance,
    IronFist,
    HeavyImpact,
    PoisonStomach,
    DrunkenSway,
    ThunderMarrow,
    BreathStealth,
    DivineVigilance,
    ScarBody,
    FurnaceTamer,
    SilverTongue,
    OrganButchery,
}

impl SkillId {
    pub const ALL: [SkillId; 13] = [
        SkillId::DualWielding,
        SkillId::OneArmedBalance,
        SkillId::IronFist,
        SkillId::HeavyImpact,
        SkillId::PoisonStomach,
        SkillId::DrunkenSway,
        SkillId::ThunderMarrow,
        SkillId::BreathStealth,
        SkillId::DivineVigilance,
        SkillId::ScarBody,
        SkillId::FurnaceTamer,
        SkillId::SilverTongue,
        SkillId::OrganButchery,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::DualWielding => "Twin-Blade Coordination",
            Self::OneArmedBalance => "Single-Arm Sword Stance",
            Self::IronFist => "Bare-Knuckle Temper",
            Self::HeavyImpact => "Mountain-Cleaving Force",
            Self::PoisonStomach => "Hundred-Poison Stomach",
            Self::DrunkenSway => "Drunken Immortal Step",
            Self::ThunderMarrow => "Thunder-Tempered Marrow",
            Self::BreathStealth => "Breath-Veiling Shadow",
            Self::DivineVigilance => "Keen Divine Vigilance",
            Self::ScarBody => "Unyielding Scar-Body",
            Self::FurnaceTamer => "Flame & Furnace Tamer",
            Self::SilverTongue => "Silver-Tongued Appraisal",
            Self::OrganButchery => "Demonic Core & Organ Stripper",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::DualWielding => "Reduces untrained main/off-hand accuracy and damage penalties when wielding 2+ weapons.",
            Self::OneArmedBalance => "Restores accuracy and strikes deeper when fighting one-armed after losing a limb.",
            Self::IronFist => "Raises unarmed fist accuracy and strike damage.",
            Self::HeavyImpact => "Increases knockback force, slamming enemies through interior walls.",
            Self::PoisonStomach => "Softens pill toxicity buildup from swallowing medicinal & forbidden elixirs.",
            Self::DrunkenSway => "Turns wine-soaked sway into evasive strikes and balance.",
            Self::ThunderMarrow => "Tempers marrow against heavenly lightning and thunder techniques.",
            Self::BreathStealth => "Conceals your qi breath at dusk/night and masks your aura against probes.",
            Self::DivineVigilance => "Sharpens spiritual Probing range/penetration and appraisal insight.",
            Self::ScarBody => "Hardens skin when fighting through severe wounds below 35% HP.",
            Self::FurnaceTamer => "Stabilizes pill refinement, forging, and furnace work.",
            Self::SilverTongue => "Reads people faster in conversation and boosts social appraisal.",
            Self::OrganButchery => "Sharpens beast harvesting and future organ/core extraction.",
        }
    }

    /// Uses required before an unawakened character (`level == 0`) awakens Lv 1.
    pub fn awaken_threshold(self) -> u32 {
        match self {
            Self::DualWielding => 8,
            Self::OneArmedBalance => 6,
            Self::IronFist => 10,
            Self::HeavyImpact => 6,
            Self::PoisonStomach => 5,
            Self::DrunkenSway => 6,
            Self::ThunderMarrow => 4,
            Self::BreathStealth => 12,
            Self::DivineVigilance => 5,
            Self::ScarBody => 6,
            Self::FurnaceTamer => 5,
            Self::SilverTongue => 8,
            Self::OrganButchery => 6,
        }
    }

    /// XP required to advance from `level` (`1..10`) to `level + 1`.
    pub fn xp_for_next(self, level: u8) -> u32 {
        if level == 0 {
            self.awaken_threshold()
        } else {
            15 * (level as u32) * (level as u32)
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillProgress {
    pub level: u8,
    pub xp: u32,
}

/// Emergent skills learned and levelled by doing things in the world.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LearnedSkills(pub BTreeMap<SkillId, SkillProgress>);

impl LearnedSkills {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn level(&self, id: SkillId) -> u8 {
        self.0.get(&id).map_or(0, |p| p.level)
    }

    pub fn progress(&self, id: SkillId) -> SkillProgress {
        self.0.get(&id).copied().unwrap_or_default()
    }
}

/// Current level of `id` on `actor` (0 if unawakened).
pub fn skill_level(world: &World, actor: Entity, id: SkillId) -> u8 {
    world.get::<LearnedSkills>(actor).map_or(0, |s| s.level(id))
}

/// Record practice for `id` on `actor`. Awakens Lv 1 or advances up to Lv 10 cleanly.
/// Returns `Some(new_level)` if the skill awakened or leveled up.
pub fn practice(world: &mut World, actor: Entity, id: SkillId, amount: u32) -> Option<u8> {
    if amount == 0 || world.get::<StableId>(actor).is_none() {
        return None;
    }
    world.get::<LearnedSkills>(actor)?;
    let mut leveled_to = None;
    {
        let mut skills = world.get_mut::<LearnedSkills>(actor)?;
        let entry = skills.0.entry(id).or_default();
        if entry.level >= MAX_SKILL_LEVEL {
            return None;
        }
        entry.xp = entry.xp.saturating_add(amount);
        while entry.level < MAX_SKILL_LEVEL {
            let need = id.xp_for_next(entry.level);
            if entry.xp < need {
                break;
            }
            entry.xp -= need;
            entry.level += 1;
            leveled_to = Some(entry.level);
        }
        if entry.level >= MAX_SKILL_LEVEL {
            entry.xp = 0;
        }
    }
    if let Some(new_lv) = leveled_to {
        let (who, is_player) = label(world, actor);
        let msg = if new_lv == 1 {
            if is_player {
                format!("Through stubborn practice, you awaken {} (Lv 1)!", id.name())
            } else {
                format!("{} awakens {} (Lv 1)!", capitalize(&who), id.name())
            }
        } else if is_player {
            format!("Your mastery of {} rises to Lv {new_lv}!", id.name())
        } else {
            format!("{}'s mastery of {} rises to Lv {new_lv}!", capitalize(&who), id.name())
        };
        push_log_seen(world, &[actor], msg);
    }
    leveled_to
}
