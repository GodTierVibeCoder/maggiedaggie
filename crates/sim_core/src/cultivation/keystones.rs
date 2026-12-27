//! Pillar 3 (`v0.6`): 6 Emergent Build Synergy Keystones.
//! Derived purely from live player skills, alchemy, *Gu* worms, *Ti Xiu*, and soul progress
//! (zero new Bevy schedule systems and zero extra save fields).

use crate::components::{Body, DaoMastery, DirectPlayerControl, ItemKind, ThreePaths};
use crate::skills::{SkillId, skill_level};
use bevy_ecs::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BuildKeystone {
    SurfaceAlchemist,
    MeridianBreaker,
    SwordIntentCounter,
    RootlessWallSlam,
    GuSwarmHost,
    SoulSovereign,
}

impl BuildKeystone {
    pub const ALL: [Self; 6] = [
        Self::SurfaceAlchemist,
        Self::MeridianBreaker,
        Self::SwordIntentCounter,
        Self::RootlessWallSlam,
        Self::GuSwarmHost,
        Self::SoulSovereign,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::SurfaceAlchemist => "Surface Alchemist",
            Self::MeridianBreaker => "Meridian Breaker",
            Self::SwordIntentCounter => "Sword-Intent Counter",
            Self::RootlessWallSlam => "Rootless Wall-Slam",
            Self::GuSwarmHost => "Gu Swarm Host",
            Self::SoulSovereign => "Soul Sovereign",
        }
    }

    pub const fn summary(self) -> &'static str {
        match self {
            Self::SurfaceAlchemist => "+35% elemental surface combo reaction damage.",
            Self::MeridianBreaker => "+30% damage & drains 3 Qi against foes with damaged meridians.",
            Self::SwordIntentCounter => "35% chance to riposte melee hits for 40% sword damage.",
            Self::RootlessWallSlam => "+50% wall/door slam damage & +1 stun turn on knockback.",
            Self::GuSwarmHost => "+4+(2x Gu Rank) venom damage on hit & +2 HP in miasma.",
            Self::SoulSovereign => "Ranged bolts ignore 25% armor & kills restore +2 Qi.",
        }
    }
}

pub fn actor_wields_sword(world: &World, actor: Entity) -> bool {
    world.get::<Body>(actor).is_some_and(|b| {
        b.equipped().any(|it| {
            world.get::<ItemKind>(it).is_some_and(|k| {
                let low = k.0.to_ascii_lowercase();
                low.contains("jian") || low.contains("sword")
            })
        })
    })
}

pub fn has_keystone(world: &World, actor: Entity, k: BuildKeystone) -> bool {
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    match k {
        BuildKeystone::SurfaceAlchemist => {
            skill_level(world, actor, SkillId::FurnaceTamer) >= 10
                || (is_player
                    && world
                        .get_resource::<crate::natal_alchemy::NatalAlchemyState>()
                        .is_some_and(|na| na.alchemical_foundation >= 6))
        }
        BuildKeystone::MeridianBreaker => {
            skill_level(world, actor, SkillId::IronFist) >= 12
                || (is_player
                    && world
                        .get_resource::<crate::dao_creation::CustomArtsRegistry>()
                        .is_some_and(|reg| {
                            reg.techniques.values().any(|t| {
                                t.payloads.contains(&crate::dao_creation::ArtPayload::MeridianTear)
                            })
                        }))
        }
        BuildKeystone::SwordIntentCounter => {
            if !actor_wields_sword(world, actor) {
                return false;
            }
            let sword_dao = world
                .get::<DaoMastery>(actor)
                .and_then(|d| d.daos.get("sword").copied())
                .unwrap_or(0);
            skill_level(world, actor, SkillId::Swordplay) >= 12 || sword_dao >= 60
        }
        BuildKeystone::RootlessWallSlam => {
            skill_level(world, actor, SkillId::HeavyImpact) >= 10
                || (is_player
                    && world
                        .get_resource::<crate::ascension_paths::AscensionPathsState>()
                        .is_some_and(|ap| ap.tixiu.realm.tier() >= 2))
        }
        BuildKeystone::GuSwarmHost => {
            is_player
                && world
                    .get_resource::<crate::natal_alchemy::NatalAlchemyState>()
                    .is_some_and(|na| na.gu_roster.len() >= 2 || na.gu_rank >= 2)
        }
        BuildKeystone::SoulSovereign => {
            world.get::<ThreePaths>(actor).is_some_and(|tp| tp.soul_stage >= 2)
                || (is_player
                    && world
                        .get_resource::<crate::ascension_paths::AscensionPathsState>()
                        .is_some_and(|ap| ap.soul.soul_tier >= 2))
        }
    }
}

pub fn active_build_keystones(world: &World, actor: Entity) -> Vec<BuildKeystone> {
    BuildKeystone::ALL
        .into_iter()
        .filter(|&k| has_keystone(world, actor, k))
        .collect()
}
