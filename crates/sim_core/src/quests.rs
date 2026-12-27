//! V3.4 Four-Stream Systemic Quest Engine (`QuestLog` / `J`) & Six Reputation Privilege Tiers.

use crate::components::*;
use crate::save::ReplayCommand;
use crate::sect_politics::SectPoliticsState;
use crate::sim::Simulation;
use crate::social::{Reputation, add_reputation};
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

fn default_star_rating() -> u8 {
    1
}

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
    MainSaga,
    CompanionArc,
}

impl QuestStream {
    pub fn label(self) -> &'static str {
        match self {
            Self::SectTaskHall => "Sect Task Hall",
            Self::TownGuildBoard => "Town Commission",
            Self::PersonalNpcVow => "Personal Vow",
            Self::WorldEventCall => "World Event Call",
            Self::SectEntranceTrial => "Sect Entrance Trial",
            Self::MainSaga => "Main Saga",
            Self::CompanionArc => "Companion Arc",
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
    EscortBiaojuCaravan,
    AdvanceMainSaga,
    AdvanceCompanionArc,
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
    #[serde(default)]
    pub target_coords: Option<(i32, i32)>,
    #[serde(default)]
    pub target_site_name: Option<String>,
    #[serde(default = "default_star_rating")]
    pub star_rating: u8,
    #[serde(default)]
    pub deadline_day: Option<u32>,
    #[serde(default)]
    pub pinned_on_atlas: bool,
    #[serde(default)]
    pub source_board: String,
    #[serde(default)]
    pub biaoju_dest_site: Option<u16>,
}

#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestLog {
    pub next_id: u32,
    #[serde(default)]
    pub quests: Vec<QuestEntry>,
    #[serde(default)]
    pub posted_keys: BTreeSet<String>,
}

impl Default for QuestLog {
    fn default() -> Self {
        Self {
            next_id: 1,
            quests: Vec::new(),
            posted_keys: BTreeSet::new(),
        }
    }
}

impl QuestLog {
    pub fn seed_initial_commissions(&mut self, sect_faction: &str) {
        if self.quests.iter().any(|q| !matches!(q.stream, QuestStream::MainSaga | QuestStream::CompanionArc)) {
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
                target_coords: None,
                target_site_name: None,
                star_rating: 1,
                deadline_day: None,
                pinned_on_atlas: false,
                source_board: "legacy".to_string(),
                biaoju_dest_site: None,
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
        let (title, coords, is_biaoju) = {
            let mut log = self.world_mut().resource_mut::<QuestLog>();
            let q = log.quests.iter_mut().find(|q| q.id == quest_id).ok_or("Unknown commission.")?;
            if q.status != QuestStatus::Available {
                return Err(format!("Commission '{}' is already accepted or finished.", q.title));
            }
            q.status = QuestStatus::Active;
            q.pinned_on_atlas = q.target_coords.is_some();
            (
                q.title.clone(),
                q.target_coords,
                q.objective == QuestObjectiveKind::EscortBiaojuCaravan,
            )
        };
        if let Some((tx, ty)) = coords {
            self.set_charted_atlas_route(Some(crate::grid::GridPos::new(tx, ty)));
        }
        let extra = if is_biaoju {
            match crate::biaoju_caravan::start_biaoju_escort(self, quest_id) {
                Ok(m) => format!(" {m}"),
                Err(e) => format!(" ({e})"),
            }
        } else {
            String::new()
        };
        if record_replay {
            self.push_replay(ReplayCommand::QuestAction { quest_id, claim: false });
        }
        let msg = format!("Accepted commission: {title}.{extra}");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn claim_quest_reward(&mut self, quest_id: u32) -> Result<String, String> {
        self.claim_quest_reward_inner(quest_id, true)
    }

    pub(crate) fn claim_quest_reward_inner(&mut self, quest_id: u32, record_replay: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let (title, fac, cop, mut stones, merit, rep, is_biaoju, star, is_heavenly) = {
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
                q.objective == QuestObjectiveKind::EscortBiaojuCaravan,
                q.star_rating,
                q.source_board == "heavenly_board",
            )
        };
        let mut biaoju_note = String::new();
        if is_biaoju {
            let pristine = self
                .world()
                .resource::<crate::biaoju_caravan::BiaojuState>()
                .active_escort
                .as_ref()
                .is_some_and(|e| e.quest_id == quest_id && e.pristine_bonus);
            let mut bj = self.world_mut().resource_mut::<crate::biaoju_caravan::BiaojuState>();
            let gain = 15 + (star as u32) * 5 + if pristine { 15 } else { 0 };
            bj.tally_merit += gain;
            bj.escorts_completed += 1;
            if bj.active_escort.as_ref().is_some_and(|e| e.quest_id == quest_id) {
                bj.active_escort = None;
            }
            if pristine {
                stones += (stones / 2).max(1);
                biaoju_note = format!(" [Pristine Cargo +50% Stones, +{gain} Biaoju Tally -> {}]", bj.rank().label());
            } else {
                biaoju_note = format!(" [+{gain} Biaoju Tally -> {}]", bj.rank().label());
            }
        }
        if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
            if cop > 0 {
                w.receive_copper_value(cop);
            }
            if stones > 0 {
                w.add(CurrencyKind::SpiritStone, stones);
            }
            if is_heavenly {
                w.add(CurrencyKind::ImmortalSpiritJade, if star >= 7 { 2 } else { 1 });
            }
        }
        if is_heavenly {
            self.world_mut().resource_mut::<crate::immortal::ImmortalState>().merit += 20;
            biaoju_note.push_str(if star >= 7 {
                " [+2 Immortal Spirit Jade, +20 Court Merit]"
            } else {
                " [+1 Immortal Spirit Jade, +20 Court Merit]"
            });
        }
        self.world_mut().resource_mut::<SectPoliticsState>().merit += merit;
        add_reputation(self.world_mut(), &fac, rep);
        // Scale quest cultivation & Dao insight rewards to current realm stage so quests stay meaningful past Core!
        let (cult_gain, dao_gain) = {
            let stage_req = self
                .world()
                .get::<Cultivation>(player)
                .and_then(|c| self.content().realms.get(&c.realm))
                .map_or(80, |r| r.progress_per_stage);
            let pct = (8 + (star as u32) * 2).clamp(8, 18);
            ((stage_req * pct / 100).max(12), (3 + star as u32).clamp(3, 8))
        };
        if crate::cultivation::can_progress(self.world(), player) {
            crate::cultivation::add_progress(self.world_mut(), player, cult_gain);
        }
        crate::skills::add_dao_points_for_skill(self.world_mut(), player, "sword", dao_gain);
        let tier = reputation_tier_for(self.world(), &fac);
        if record_replay {
            self.push_replay(ReplayCommand::QuestAction { quest_id, claim: true });
        }
        let _day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) + 1;
        let msg = format!(
            "Completed '{title}'! +{cop}c, +{stones} Spirit Stones, +{merit} Merit, +{rep} Rep, +{cult_gain} Progress, +{dao_gain} Dao ({}: {}){biaoju_note}.",
            fac,
            tier.label()
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Deterministically populate 2–3 coordinate-pinned contracts from an in-world board or desk.
    pub fn discover_board_contracts(&mut self, board_kind: &str) -> usize {
        let cur_day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
        let week = (cur_day.saturating_sub(1)) / 7;
        let cur_site = self.world_state().current_site;
        let key = format!("{cur_site}:{week}:{board_kind}");
        if self.world().resource::<QuestLog>().posted_keys.contains(&key) {
            return 0;
        }
        let ws = self.world_state();
        let (px, py) = ws.player_overworld_pos();
        let mut sites: Vec<&crate::world_sim::OverworldSite> = ws
            .sites
            .iter()
            .filter(|s| s.id != cur_site)
            .collect();
        sites.sort_by_key(|s| (px - s.x).abs() + (py - s.y).abs() + (s.id as i32));
        let pick_site = |prefer_peaceful: bool, offset: usize| -> Option<crate::world_sim::OverworldSite> {
            let matches_pref = |s: &crate::world_sim::OverworldSite| -> bool {
                if prefer_peaceful {
                    matches!(
                        s.kind,
                        crate::world_sim::SiteKind::MarketTown
                            | crate::world_sim::SiteKind::Village
                            | crate::world_sim::SiteKind::Sect
                            | crate::world_sim::SiteKind::ImperialCapital
                    )
                } else {
                    matches!(
                        s.kind,
                        crate::world_sim::SiteKind::BanditFortress
                            | crate::world_sim::SiteKind::SecretRealm
                            | crate::world_sim::SiteKind::Wilds
                    )
                }
            };
            let pref_count = sites.iter().filter(|s| matches_pref(s)).count();
            if pref_count > 0 {
                sites.iter().filter(|s| matches_pref(s)).nth(offset % pref_count).map(|s| (*s).clone())
            } else if !sites.is_empty() {
                sites.get(offset % sites.len()).map(|s| (*s).clone())
            } else {
                None
            }
        };

        let is_heaven_world = self.immortal_state().current_world != "mortal_jianghu";
        let effective_board = if is_heaven_world && board_kind == "town_board" {
            "heavenly_board"
        } else {
            board_kind
        };
        let mut added = Vec::new();
        match effective_board {
            "heavenly_board" => {
                if let Some(s) = pick_site(false, 0) {
                    let st = s.danger.max(6).clamp(1, 9);
                    added.push((
                        QuestStream::WorldEventCall,
                        format!("Void Rift Sealing: {}", s.name),
                        "orthodox_court".to_string(),
                        format!("Seal void stalkers tearing into {} [{},{}]. Pays Immortal Spirit Jade.", s.name, s.x, s.y),
                        QuestObjectiveKind::SlayHostiles,
                        2,
                        180 + (st as u64) * 30,
                        4 + st as u32 / 2,
                        28 + st as u32 * 4,
                        18,
                        Some((s.x, s.y)),
                        Some(s.name),
                        st,
                        Some(cur_day + 21),
                        None,
                    ));
                }
                if let Some(s) = pick_site(true, 0) {
                    let st = s.danger.max(5).clamp(1, 9);
                    added.push((
                        QuestStream::WorldEventCall,
                        format!("Celestial Tribute Escort: {}", s.name),
                        "orthodox_court".to_string(),
                        format!("Escort Feisheng jade tribute across cloud highways to {} [{},{}].", s.name, s.x, s.y),
                        QuestObjectiveKind::EscortBiaojuCaravan,
                        1,
                        200 + (st as u64) * 32,
                        5 + st as u32 / 2,
                        25 + st as u32 * 3,
                        20,
                        Some((s.x, s.y)),
                        Some(s.name),
                        st,
                        Some(cur_day + 24),
                        Some(s.id),
                    ));
                }
                if let Some(s) = pick_site(false, 1) {
                    let st = s.danger.max(6).clamp(1, 9);
                    added.push((
                        QuestStream::WorldEventCall,
                        format!("Censorate Ledger Seizure: {}", s.name),
                        "censorate_clique".to_string(),
                        format!("Inspect corrupt jade records and recover star-ore near {} [{},{}].", s.name, s.x, s.y),
                        QuestObjectiveKind::GatherHerbsOrStones,
                        1,
                        160 + (st as u64) * 28,
                        4,
                        30,
                        16,
                        Some((s.x, s.y)),
                        Some(s.name),
                        st,
                        Some(cur_day + 18),
                        None,
                    ));
                }
            }
            "sect_stele" => {
                if let Some(s) = pick_site(false, 0) {
                    let st = s.danger.clamp(1, 9);
                    added.push((
                        QuestStream::SectTaskHall,
                        format!("Purge Raiders Near {}", s.name),
                        "azure_cloud_sect".to_string(),
                        format!("Thin out {} raiders or beasts threatening {} [{},{}].", 2 + (st >= 4) as u32, s.name, s.x, s.y),
                        QuestObjectiveKind::SlayHostiles,
                        2 + (st >= 4) as u32,
                        40 + (st as u64) * 20,
                        2 + st as u32,
                        18 + st as u32 * 4,
                        14,
                        Some((s.x, s.y)),
                        Some(s.name),
                        st,
                        Some(cur_day + 14 + st as u32 * 2),
                        None,
                    ));
                }
                if let Some(s) = pick_site(false, 1) {
                    let st = s.danger.clamp(1, 9);
                    added.push((
                        QuestStream::SectTaskHall,
                        format!("Survey Qi-Tide Anomaly at {}", s.name),
                        "azure_cloud_sect".to_string(),
                        format!("Chart {} [{},{}] and verify spiritual vein stability.", s.name, s.x, s.y),
                        QuestObjectiveKind::ExploreDistanceOrSites,
                        1,
                        35 + (st as u64) * 15,
                        3 + st as u32 / 2,
                        15 + st as u32 * 3,
                        12,
                        Some((s.x, s.y)),
                        Some(s.name),
                        st,
                        Some(cur_day + 18 + st as u32 * 2),
                        None,
                    ));
                }
            }
            "biaoju_desk" => {
                for off in 0..2 {
                    if let Some(s) = pick_site(true, off) {
                        let st = (s.danger.max(1) + off as u8).clamp(1, 9);
                        added.push((
                            QuestStream::TownGuildBoard,
                            format!("Biaoju Escort: {}", s.name),
                            "emerald_market".to_string(),
                            format!(
                                "Guard a Spirit-Ox Caravan Cart along the post road to {} [{},{}]. Repel bandit waves to earn Tally Merit!",
                                s.name, s.x, s.y
                            ),
                            QuestObjectiveKind::EscortBiaojuCaravan,
                            1,
                            85 + (st as u64) * 30,
                            3 + st as u32,
                            12 + st as u32 * 3,
                            16,
                            Some((s.x, s.y)),
                            Some(s.name),
                            st,
                            Some(cur_day + 20 + st as u32 * 2),
                            Some(s.id),
                        ));
                    }
                }
            }
            "teahouse_rumor" => {
                if let Some(s) = pick_site(false, 2) {
                    let st = s.danger.clamp(1, 9);
                    added.push((
                        QuestStream::WorldEventCall,
                        format!("Rumor Lead: Relics of {}", s.name),
                        "jianghu".to_string(),
                        format!("Teahouse whispers point to {} [{},{}]. Explore and recover rare herbs or ore.", s.name, s.x, s.y),
                        QuestObjectiveKind::GatherHerbsOrStones,
                        1,
                        50 + (st as u64) * 20,
                        2 + st as u32 / 2,
                        10,
                        12,
                        Some((s.x, s.y)),
                        Some(s.name),
                        st,
                        Some(cur_day + 21),
                        None,
                    ));
                }
            }
            _ => {
                if let Some(s) = pick_site(false, 0) {
                    let st = s.danger.clamp(1, 9);
                    added.push((
                        QuestStream::TownGuildBoard,
                        format!("Bounty Notice: Clear {} Outskirts", s.name),
                        "emerald_market".to_string(),
                        format!("Eliminate 2 bandits or wild beasts harrying travelers near {} [{},{}].", s.name, s.x, s.y),
                        QuestObjectiveKind::SlayHostiles,
                        2,
                        60 + (st as u64) * 22,
                        2 + st as u32,
                        10 + st as u32 * 2,
                        14,
                        Some((s.x, s.y)),
                        Some(s.name),
                        st,
                        Some(cur_day + 16 + st as u32 * 2),
                        None,
                    ));
                }
                if let Some(s) = pick_site(false, 1) {
                    let st = s.danger.clamp(1, 9);
                    added.push((
                        QuestStream::TownGuildBoard,
                        format!("Apothecary Herb Commission ({})", s.name),
                        "emerald_market".to_string(),
                        format!("Deliver 1 wild spirit herb or iron ore gathered around {} [{},{}].", s.name, s.x, s.y),
                        QuestObjectiveKind::GatherHerbsOrStones,
                        1,
                        40 + (st as u64) * 15,
                        2,
                        8,
                        12,
                        Some((s.x, s.y)),
                        Some(s.name),
                        st,
                        Some(cur_day + 14),
                        None,
                    ));
                }
                if let Some(s) = pick_site(true, 0) {
                    let st = s.danger.clamp(1, 9);
                    added.push((
                        QuestStream::TownGuildBoard,
                        format!("Biaoju Escort: {}", s.name),
                        "emerald_market".to_string(),
                        format!(
                            "Guard a Spirit-Ox Caravan Cart bound for {} [{},{}]. Keep Cart HP >75% for the pristine bonus.",
                            s.name, s.x, s.y
                        ),
                        QuestObjectiveKind::EscortBiaojuCaravan,
                        1,
                        80 + (st as u64) * 28,
                        3 + st as u32,
                        12,
                        15,
                        Some((s.x, s.y)),
                        Some(s.name),
                        st,
                        Some(cur_day + 20),
                        Some(s.id),
                    ));
                }
            }
        }

        let count = {
            let mut ql = self.world_mut().resource_mut::<QuestLog>();
            ql.posted_keys.insert(key);
            let count = added.len();
            for (stream, title, fac, desc, obj, cnt, cop, st, merit, rep, coords, sname, star, dl, bdest) in added {
                let id = ql.next_id;
                ql.next_id += 1;
                ql.quests.push(QuestEntry {
                    id,
                    stream,
                    title,
                    issuer_faction: fac,
                    description: desc,
                    objective: obj,
                    target_count: cnt,
                    progress: 0,
                    reward_copper: cop,
                    reward_stones: st,
                    reward_merit: merit,
                    reward_rep: rep,
                    status: QuestStatus::Available,
                    target_coords: coords,
                    target_site_name: sname,
                    star_rating: star,
                    deadline_day: dl,
                    pinned_on_atlas: false,
                    source_board: effective_board.to_string(),
                    biaoju_dest_site: bdest,
                });
            }
            count
        };
        if matches!(effective_board, "teahouse_rumor" | "town_board" | "heavenly_board") {
            let src = match effective_board {
                "teahouse_rumor" => "Teahouse Rumor Table",
                "heavenly_board" => "Heavenly Decree Bulletin Board",
                _ => "Town Bulletin Board",
            };
            let _ = self.seed_local_atlas_rumors(src);
        }
        count
    }

    /// Post a single idempotent `PersonalNpcVow` trouble contract from NPC dialogue.
    pub fn post_npc_trouble_commission(&mut self, npc_sid: u64, npc_name: &str, faction: &str) -> Result<String, String> {
        let key = format!("npc_trouble:{npc_sid}");
        if self.world().resource::<QuestLog>().posted_keys.contains(&key) {
            return Ok(format!("\"{npc_name} sighs: You already took note of my plea, check Quests (J).\""));
        }
        let cur_day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
        let ws = self.world_state();
        let (px, py) = ws.player_overworld_pos();
        let site = ws
            .sites
            .iter()
            .filter(|s| s.id != ws.current_site)
            .min_by_key(|s| (px - s.x).abs() + (py - s.y).abs())
            .cloned();
        let (coords, sname, star) = site
            .map(|s| (Some((s.x, s.y)), Some(s.name), s.danger.clamp(1, 9)))
            .unwrap_or((Some((px, py)), Some("Nearby Wilds".to_string()), 1));
        let desc = format!(
            "{npc_name} asks for 1 wild spirit herb or ore from around {} [{},{}].",
            sname.as_deref().unwrap_or("the road"),
            coords.map_or(px, |c| c.0),
            coords.map_or(py, |c| c.1)
        );
        {
            let mut ql = self.world_mut().resource_mut::<QuestLog>();
            ql.posted_keys.insert(key);
            let id = ql.next_id;
            ql.next_id += 1;
            ql.quests.push(QuestEntry {
                id,
                stream: QuestStream::PersonalNpcVow,
                title: format!("{npc_name}'s Petition"),
                issuer_faction: faction.to_string(),
                description: desc.clone(),
                objective: QuestObjectiveKind::GatherHerbsOrStones,
                target_count: 1,
                progress: 0,
                reward_copper: 45 + (star as u64) * 15,
                reward_stones: 2,
                reward_merit: 10,
                reward_rep: 16,
                status: QuestStatus::Available,
                target_coords: coords,
                target_site_name: sname,
                star_rating: star,
                deadline_day: Some(cur_day + 14),
                pinned_on_atlas: true,
                source_board: "npc_dialogue".to_string(),
                biaoju_dest_site: None,
            });
        }
        self.world_mut()
            .resource_mut::<crate::scene_popups::ScenePopupQueue>()
            .push_toast("New Personal Commission posted to Quests (J)!".to_string(), "gold");
        Ok(format!("\"{desc}\" (Posted to Quests [J]!)"))
    }

    /// Unified replayable action endpoint for the split-pane Bulletin & *Biaoju* Studio.
    pub fn quest_board_action(&mut self, act: &str, quest_id: u32, board_kind: &str) -> Result<String, String> {
        self.quest_board_action_inner(act, quest_id, board_kind, true)
    }

    pub(crate) fn quest_board_action_inner(
        &mut self,
        act: &str,
        quest_id: u32,
        board_kind: &str,
        record_replay: bool,
    ) -> Result<String, String> {
        let msg = match act {
            "discover" => {
                let n = self.discover_board_contracts(board_kind);
                if n > 0 {
                    format!("Examined board, {n} new contract(s) posted.")
                } else {
                    "All current notices on this board are already logged.".to_string()
                }
            }
            "accept" => self.accept_quest_inner(quest_id, false)?,
            "claim" => self.claim_quest_reward_inner(quest_id, false)?,
            "toggle_pin" => {
                let (pinned, coords, title) = {
                    let mut ql = self.world_mut().resource_mut::<QuestLog>();
                    let q = ql.quests.iter_mut().find(|q| q.id == quest_id).ok_or("Unknown contract.")?;
                    q.pinned_on_atlas = !q.pinned_on_atlas;
                    (q.pinned_on_atlas, q.target_coords, q.title.clone())
                };
                if pinned && let Some((tx, ty)) = coords {
                    self.set_charted_atlas_route(Some(crate::grid::GridPos::new(tx, ty)));
                    format!("Pinned '{title}' [{tx},{ty}] on World Atlas.")
                } else {
                    format!("Unpinned '{title}' from World Atlas.")
                }
            }
            "abandon" => {
                let (title, is_biaoju) = {
                    let mut ql = self.world_mut().resource_mut::<QuestLog>();
                    let idx = ql.quests.iter().position(|q| q.id == quest_id).ok_or("Unknown contract.")?;
                    if ql.quests[idx].stream == QuestStream::SectEntranceTrial {
                        return Err("Abandon Sect Entrance Trials with the Gate Examiner.".to_string());
                    }
                    let title = ql.quests[idx].title.clone();
                    let is_biaoju = ql.quests[idx].objective == QuestObjectiveKind::EscortBiaojuCaravan;
                    ql.quests.remove(idx);
                    (title, is_biaoju)
                };
                if is_biaoju {
                    let mut bj = self.world_mut().resource_mut::<crate::biaoju_caravan::BiaojuState>();
                    if bj.active_escort.as_ref().is_some_and(|e| e.quest_id == quest_id) {
                        bj.active_escort = None;
                    }
                }
                format!("Abandoned contract: {title}.")
            }
            _ => return Err(format!("Unknown board action '{act}'.")),
        };
        if record_replay {
            self.push_replay(ReplayCommand::QuestBoardAction {
                act: act.to_string(),
                quest_id,
                board_kind: board_kind.to_string(),
            });
        }
        Ok(msg)
    }
}
