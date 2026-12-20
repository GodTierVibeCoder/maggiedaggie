//! V3.4 Four-Stream Systemic Quest Engine (`QuestLog` / `J`) & Six Reputation Privilege Tiers.

use crate::components::*;
use crate::save::ReplayCommand;
use crate::sect_politics::SectPoliticsState;
use crate::sim::Simulation;
use crate::social::{Reputation, add_reputation};
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReputationTier {
    Hated,
    Suspicious,
    Neutral,
    Respected,
    Revered,
    HonoraryElder,
}

impl ReputationTier {
    pub fn from_score(score: i32) -> Self {
        if score <= -50 {
            Self::Hated
        } else if score <= -15 {
            Self::Suspicious
        } else if score < 20 {
            Self::Neutral
        } else if score < 50 {
            Self::Respected
        } else if score < 80 {
            Self::Revered
        } else {
            Self::HonoraryElder
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hated => "Hated (Hostile)",
            Self::Suspicious => "Suspicious (+25% prices)",
            Self::Neutral => "Neutral",
            Self::Respected => "Respected (-10% prices)",
            Self::Revered => "Revered (-20% prices)",
            Self::HonoraryElder => "Honorary Elder (Council Seat)",
        }
    }

    pub fn price_multiplier_percent(self) -> i32 {
        match self {
            Self::Hated => 150,
            Self::Suspicious => 125,
            Self::Neutral => 100,
            Self::Respected => 90,
            Self::Revered => 80,
            Self::HonoraryElder => 75,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestStream {
    SectTaskHall,
    TownGuildBoard,
    PersonalNpcVow,
    WorldEventCall,
    SectEntranceTrial,
}

impl QuestStream {
    pub fn label(self) -> &'static str {
        match self {
            Self::SectTaskHall => "Sect Task Hall",
            Self::TownGuildBoard => "Town Commission",
            Self::PersonalNpcVow => "Personal Vow",
            Self::WorldEventCall => "World Event Call",
            Self::SectEntranceTrial => "Sect Entrance Trial",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestObjectiveKind {
    SlayHostiles,
    GatherHerbsOrStones,
    ExploreDistanceOrSites,
    ClearRivalThreat,
    CompleteSectTrialStage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestStatus {
    Available,
    Active,
    Completed,
    Claimed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestEntry {
    pub id: u32,
    pub stream: QuestStream,
    pub title: String,
    pub issuer_faction: String,
    pub description: String,
    pub objective: QuestObjectiveKind,
    pub target_count: u32,
    pub progress: u32,
    pub reward_copper: u64,
    pub reward_stones: u32,
    pub reward_merit: u32,
    pub reward_rep: i32,
    pub status: QuestStatus,
}

#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestLog {
    pub next_id: u32,
    #[serde(default)]
    pub quests: Vec<QuestEntry>,
}

impl Default for QuestLog {
    fn default() -> Self {
        let mut q = Self { next_id: 1, quests: Vec::new() };
        q.seed_initial_commissions("azure_cloud_sect");
        q
    }
}

impl QuestLog {
    pub fn seed_initial_commissions(&mut self, sect_faction: &str) {
        if !self.quests.is_empty() {
            return;
        }
        let seeds = [
            (
                QuestStream::SectTaskHall,
                "Patrol the Outer Mountain Gate",
                sect_faction,
                "Defeat 2 raiders or beasts threatening outer supply trails.",
                QuestObjectiveKind::SlayHostiles,
                2,
                30u64,
                2u32,
                15u32,
                10i32,
            ),
            (
                QuestStream::TownGuildBoard,
                "Emerald Caravan Guard Bounty",
                "emerald_market",
                "Thin out 3 bandits or hostile spirit beasts along post roads.",
                QuestObjectiveKind::SlayHostiles,
                3,
                60,
                3,
                8,
                14,
            ),
            (
                QuestStream::PersonalNpcVow,
                "Sworn Kin Keepsake & Herb Petition",
                "willow_ford",
                "Gather 1 wild herb/stone or purge an ambush for an Elder's kin.",
                QuestObjectiveKind::GatherHerbsOrStones,
                1,
                25,
                2,
                10,
                15,
            ),
            (
                QuestStream::WorldEventCall,
                "Survey Sundered Jianghu Anomalies",
                "jianghu",
                "Chart 2 Overworld locations or subterranean ruins amid rising qi tides.",
                QuestObjectiveKind::ExploreDistanceOrSites,
                2,
                40,
                4,
                12,
                12,
            ),
        ];
        for (stream, title, fac, desc, obj, cnt, cop, st, merit, rep) in seeds {
            let id = self.next_id;
            self.next_id += 1;
            self.quests.push(QuestEntry {
                id,
                stream,
                title: title.to_string(),
                issuer_faction: fac.to_string(),
                description: desc.to_string(),
                objective: obj,
                target_count: cnt,
                progress: 0,
                reward_copper: cop,
                reward_stones: st,
                reward_merit: merit,
                reward_rep: rep,
                status: QuestStatus::Available,
            });
        }
    }

    pub fn advance_objective(&mut self, obj: QuestObjectiveKind, delta: u32) {
        for q in &mut self.quests {
            if q.status == QuestStatus::Active && q.objective == obj {
                q.progress = (q.progress + delta).min(q.target_count);
                if q.progress >= q.target_count {
                    q.status = QuestStatus::Completed;
                }
            }
        }
    }
}

pub fn reputation_tier_for(world: &World, faction: &str) -> ReputationTier {
    let score = world.resource::<Reputation>().get(faction);
    ReputationTier::from_score(score)
}

pub fn on_kill_quest_progress(world: &mut World) {
    world.resource_mut::<QuestLog>().advance_objective(QuestObjectiveKind::SlayHostiles, 1);
}

pub fn on_explore_quest_progress(world: &mut World) {
    world.resource_mut::<QuestLog>().advance_objective(QuestObjectiveKind::ExploreDistanceOrSites, 1);
}

pub fn on_pickup_quest_progress(world: &mut World, item_id: &str) {
    if matches!(
        item_id,
        "lingzhi" | "frost_lotus" | "blood_ginseng" | "thousand_year_lotus" | "spirit_stone" | "mid_spirit_stone" | "spirit_iron_ore"
    ) {
        world.resource_mut::<QuestLog>().advance_objective(QuestObjectiveKind::GatherHerbsOrStones, 1);
    }
}

impl Simulation {
    pub fn quest_log(&self) -> &QuestLog {
        self.world().resource::<QuestLog>()
    }

    pub fn accept_quest(&mut self, quest_id: u32) -> Result<String, String> {
        self.accept_quest_inner(quest_id, true)
    }

    pub(crate) fn accept_quest_inner(&mut self, quest_id: u32, record_replay: bool) -> Result<String, String> {
        let title = {
            let mut log = self.world_mut().resource_mut::<QuestLog>();
            let q = log.quests.iter_mut().find(|q| q.id == quest_id).ok_or("Unknown commission.")?;
            if q.status != QuestStatus::Available {
                return Err(format!("Commission '{}' is already accepted or finished.", q.title));
            }
            q.status = QuestStatus::Active;
            q.title.clone()
        };
        if record_replay {
            self.push_replay(ReplayCommand::QuestAction { quest_id, claim: false });
        }
        let msg = format!("Accepted commission: {title}.");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn claim_quest_reward(&mut self, quest_id: u32) -> Result<String, String> {
        self.claim_quest_reward_inner(quest_id, true)
    }

    pub(crate) fn claim_quest_reward_inner(&mut self, quest_id: u32, record_replay: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let (title, fac, cop, stones, merit, rep) = {
            let mut log = self.world_mut().resource_mut::<QuestLog>();
            let q = log.quests.iter_mut().find(|q| q.id == quest_id).ok_or("Unknown commission.")?;
            if q.status != QuestStatus::Completed {
                return Err(format!(
                    "'{}' objectives incomplete ({}/{}).",
                    q.title, q.progress, q.target_count
                ));
            }
            q.status = QuestStatus::Claimed;
            (
                q.title.clone(),
                q.issuer_faction.clone(),
                q.reward_copper,
                q.reward_stones,
                q.reward_merit,
                q.reward_rep,
            )
        };
        if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
            if cop > 0 {
                w.receive_copper_value(cop);
            }
            if stones > 0 {
                w.add(CurrencyKind::SpiritStone, stones);
            }
        }
        self.world_mut().resource_mut::<SectPoliticsState>().merit += merit;
        add_reputation(self.world_mut(), &fac, rep);
        let tier = reputation_tier_for(self.world(), &fac);
        if record_replay {
            self.push_replay(ReplayCommand::QuestAction { quest_id, claim: true });
        }
        let _day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) + 1;
        let msg = format!(
            "Completed '{title}'! +{cop}c, +{stones} Spirit Stones, +{merit} Merit, +{rep} Rep ({}: {}).",
            fac,
            tier.label()
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
