//! V3.4 Living Sect Membership, 6 Competing Peaks/Halls, Council of Elders Votes,
//! Law-Enforcement Hall Justice & Framing, 5-Floor Scripture Pavilions,
//! 7-Year Recruitment Trials, Patriarch Succession Coups, and Defection / Breakaways.

use crate::components::*;
use crate::save::ReplayCommand;
use crate::sect::{SectRank, SectState};
use crate::sim::Simulation;
use crate::social::{Reputation, add_reputation};
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectPeak {
    SwordPeak,
    PillCauldronHall,
    FormationPeak,
    BeastValley,
    LawEnforcementHall,
    ShadowIntelligenceHall,
}

impl SectPeak {
    pub const ALL: [Self; 6] = [
        Self::SwordPeak,
        Self::PillCauldronHall,
        Self::FormationPeak,
        Self::BeastValley,
        Self::LawEnforcementHall,
        Self::ShadowIntelligenceHall,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::SwordPeak => "Sword Peak",
            Self::PillCauldronHall => "Pill Cauldron Hall",
            Self::FormationPeak => "Formation Peak",
            Self::BeastValley => "Beast Valley",
            Self::LawEnforcementHall => "Law-Enforcement Hall",
            Self::ShadowIntelligenceHall => "Shadow Intelligence Hall",
        }
    }

    pub fn dao_focus(self) -> &'static str {
        match self {
            Self::SwordPeak => "sword",
            Self::PillCauldronHall => "alchemy",
            Self::FormationPeak => "seal",
            Self::BeastValley => "flame",
            Self::LawEnforcementHall => "lightning",
            Self::ShadowIntelligenceHall => "soul",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectDoctrine {
    #[default]
    OrthodoxRighteous,
    SecludedScholarly,
    ExpansionistHegemon,
    RuthlessDemonic,
}

impl SectDoctrine {
    pub fn label(self) -> &'static str {
        match self {
            Self::OrthodoxRighteous => "Orthodox Righteous",
            Self::SecludedScholarly => "Secluded Scholarly",
            Self::ExpansionistHegemon => "Expansionist Hegemon",
            Self::RuthlessDemonic => "Ruthless Demonic",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeakStanding {
    pub peak: SectPeak,
    pub master_name: String,
    pub spirit_vein_share: u8,
    pub influence: i32,
    pub player_favor: i32,
    pub budget_siphoned: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CouncilMotion {
    ShiftDoctrine(SectDoctrine),
    AllocateVeinBudget(SectPeak),
    DeclareRivalCrusade,
    ConfirmHeirSuccession,
}

impl CouncilMotion {
    pub fn label(self) -> String {
        match self {
            Self::ShiftDoctrine(d) => format!("Adopt {} Doctrine", d.label()),
            Self::AllocateVeinBudget(p) => format!("Boost {} Vein Share (+10%)", p.label()),
            Self::DeclareRivalCrusade => "Launch Crusading War on Rival Sect".to_string(),
            Self::ConfirmHeirSuccession => "Confirm Player as Young Sect Master".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectPoliticsAction {
    TakeRecruitmentTrial,
    PromoteRank,
    PayExtortion,
    DefyBully,
    FrameRivalElder(u8),
    PoliticalMarriage,
    LaunchSuccessionCoup,
    DefectBreakaway,
    StudyScriptureFloor(u8),
}

#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectPoliticsState {
    pub enrolled_faction: Option<String>,
    pub enrolled_name: String,
    pub rank: SectRank,
    pub peak: SectPeak,
    pub merit: u32,
    pub doctrine: SectDoctrine,
    pub peaks: Vec<PeakStanding>,
    pub patriarch_name: String,
    pub patriarch_weakened: bool,
    #[serde(default)]
    pub covert_handler_faction: Option<String>,
    #[serde(default)]
    pub mole_suspicion: u8,
    #[serde(default)]
    pub ruined_origin_sect: Option<String>,
    #[serde(default)]
    pub bully_name: Option<String>,
    #[serde(default)]
    pub political_spouse_faction: Option<String>,
    #[serde(default)]
    pub punishment_sentence_days: u32,
    #[serde(default)]
    pub trial_passed: bool,
    #[serde(default)]
    pub rival_elders: Vec<String>,
    #[serde(default)]
    pub expelled_from: BTreeSet<String>,
    #[serde(default)]
    pub politics_log: Vec<String>,
}

impl Default for SectPoliticsState {
    fn default() -> Self {
        let peaks = [
            (SectPeak::SwordPeak, "Elder Lin Xuanji", 28, 85),
            (SectPeak::PillCauldronHall, "Elder Su Qinghe", 20, 68),
            (SectPeak::FormationPeak, "Elder Bai Wuyin", 18, 62),
            (SectPeak::BeastValley, "Elder Tie Kuang", 14, 54),
            (SectPeak::LawEnforcementHall, "Inquisitor Shen Leng", 12, 74),
            (SectPeak::ShadowIntelligenceHall, "Whispering Elder Mo", 8, 50),
        ]
        .into_iter()
        .map(|(peak, master, share, inf)| PeakStanding {
            peak,
            master_name: master.to_string(),
            spirit_vein_share: share,
            influence: inf,
            player_favor: 5,
            budget_siphoned: 0,
        })
        .collect();

        Self {
            enrolled_faction: None,
            enrolled_name: "Unaligned".to_string(),
            rank: SectRank::OuterDisciple,
            peak: SectPeak::SwordPeak,
            merit: 0,
            doctrine: SectDoctrine::OrthodoxRighteous,
            peaks,
            patriarch_name: "Grand Patriarch Yun Cang".to_string(),
            patriarch_weakened: false,
            covert_handler_faction: None,
            mole_suspicion: 0,
            ruined_origin_sect: None,
            bully_name: None,
            political_spouse_faction: None,
            punishment_sentence_days: 0,
            trial_passed: false,
            rival_elders: vec![
                "Senior Brother Zhao Lie".to_string(),
                "Peak Mistress Cui Yu".to_string(),
                "Enforcer Han Tie".to_string(),
            ],
            expelled_from: BTreeSet::new(),
            politics_log: Vec::new(),
        }
    }
}

impl Simulation {
    pub fn sect_politics(&self) -> &SectPoliticsState {
        self.world().resource::<SectPoliticsState>()
    }

    pub fn enroll_in_sect(&mut self, faction_id: &str, rank: SectRank, peak: SectPeak) -> Result<String, String> {
        self.enroll_in_sect_inner(faction_id, rank, peak, true)
    }

    pub(crate) fn enroll_in_sect_inner(
        &mut self,
        faction_id: &str,
        rank: SectRank,
        peak: SectPeak,
        record_replay: bool,
    ) -> Result<String, String> {
        let sname = self
            .content()
            .factions
            .get(faction_id)
            .map(|f| f.name.clone())
            .ok_or_else(|| format!("Unknown sect faction '{faction_id}'."))?;
        {
            let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
            if pol.expelled_from.contains(faction_id) {
                return Err(format!("The Law-Enforcement Hall bars you from re-entering {sname}!"));
            }
            pol.enrolled_faction = Some(faction_id.to_string());
            pol.enrolled_name = sname.clone();
            pol.rank = rank;
            pol.peak = peak;
            pol.merit = pol.merit.max(match rank {
                SectRank::Sweeper => 0,
                SectRank::OuterDisciple => 12,
                SectRank::InnerDisciple => 28,
                SectRank::CoreDisciple => 55,
                SectRank::Elder => 95,
                SectRank::YoungSectMaster => 155,
                SectRank::Patriarch => 260,
            });
            if let Some(ps) = pol.peaks.iter_mut().find(|p| p.peak == peak) {
                ps.player_favor += 12;
            }
            pol.politics_log.push(format!("Entered {sname} as {} under {}.", rank.label(), peak.label()));
        }
        add_reputation(self.world_mut(), faction_id, 15);
        if record_replay {
            self.push_replay(ReplayCommand::EnrollSect {
                faction: faction_id.to_string(),
                rank,
                peak,
            });
        }
        let msg = format!("Enrolled in {sname} ({}, {}).", rank.label(), peak.label());
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Pass the 7-Year Sect Recruitment Trial (or 7-year inner gate ordeal) to earn Inner status & merit.
    pub fn take_recruitment_trial(&mut self, peak: SectPeak) -> Result<String, String> {
        self.take_recruitment_trial_inner(peak, true)
    }

    pub(crate) fn take_recruitment_trial_inner(&mut self, peak: SectPeak, record_replay: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active cultivator.")?;
        let fac = self
            .world()
            .resource::<SectPoliticsState>()
            .enrolled_faction
            .clone()
            .unwrap_or_else(|| "azure_cloud_sect".to_string());
        if self.world().resource::<SectPoliticsState>().enrolled_faction.is_none() {
            self.enroll_in_sect_inner(&fac, SectRank::OuterDisciple, peak, false)?;
        }
        let hp_pct = self.world().get::<Health>(player).map_or(100, |h| (h.current * 100) / h.max.max(1));
        if hp_pct < 35 {
            return Err("Recover past 35% HP before entering the 7-Year Sect Trial grounds.".to_string());
        }
        self.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY * 30;
        let msg = {
            let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
            pol.trial_passed = true;
            pol.peak = peak;
            pol.merit += 20;
            if pol.rank < SectRank::OuterDisciple {
                pol.rank = SectRank::OuterDisciple;
            }
            if let Some(ps) = pol.peaks.iter_mut().find(|p| p.peak == peak) {
                ps.player_favor += 18;
                ps.influence += 6;
            }
            let note = format!("Cleared the 7-Year Sect Trial atop {} (+20 Merit).", peak.label());
            pol.politics_log.push(note.clone());
            note
        };
        if record_replay {
            self.push_replay(ReplayCommand::SectPolitics(SectPoliticsAction::TakeRecruitmentTrial));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn contest_peak_budget(&mut self, peak: SectPeak) -> Result<String, String> {
        self.contest_peak_budget_inner(peak, true)
    }

    pub(crate) fn contest_peak_budget_inner(&mut self, peak: SectPeak, record_replay: bool) -> Result<String, String> {
        let msg = {
            let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
            if pol.enrolled_faction.is_none() {
                return Err("Join a sect before contesting Peak Spirit-Vein shares.".to_string());
            }
            let mut took = 0u8;
            if let Some(donor) = pol.peaks.iter_mut().filter(|p| p.peak != peak && p.spirit_vein_share > 6).max_by_key(|p| p.spirit_vein_share) {
                donor.spirit_vein_share -= 4;
                donor.player_favor -= 8;
                took = 4;
            }
            if took == 0 {
                return Err("All rival Peaks are already at minimum Spirit-Vein rations.".to_string());
            }
            if let Some(target) = pol.peaks.iter_mut().find(|p| p.peak == peak) {
                target.spirit_vein_share += took;
                target.influence += 8;
                target.player_favor += 10;
                target.budget_siphoned += 1;
            }
            pol.merit += 10;
            let msg = format!("Won +{took}% Spirit-Vein budget allocation for {} (+10 Merit).", peak.label());
            pol.politics_log.push(msg.clone());
            msg
        };
        if record_replay {
            self.push_replay(ReplayCommand::ContestPeakBudget(peak));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn council_vote(&mut self, motion: CouncilMotion, bribe_stones: u32) -> Result<String, String> {
        self.council_vote_inner(motion, bribe_stones, true)
    }

    pub(crate) fn council_vote_inner(
        &mut self,
        motion: CouncilMotion,
        bribe_stones: u32,
        record_replay: bool,
    ) -> Result<String, String> {
        let player = self.player().ok_or("No active cultivator.")?;
        if self.world().resource::<SectPoliticsState>().enrolled_faction.is_none() {
            return Err("Must belong to a sect to call a Council of Elders vote.".to_string());
        }
        if bribe_stones > 0 {
            let paid = self
                .world_mut()
                .get_mut::<Wallet>(player)
                .is_some_and(|mut w| w.spend(CurrencyKind::SpiritStone, bribe_stones));
            if !paid {
                return Err(format!("Insufficient Spirit Stones to bribe {bribe_stones} elders."));
            }
        }
        let rep = {
            let pol = self.world().resource::<SectPoliticsState>();
            let fac = pol.enrolled_faction.clone().unwrap_or_default();
            let base = self.world().resource::<Reputation>().get(&fac);
            let favor_sum: i32 = pol.peaks.iter().filter(|p| p.player_favor >= 10).count() as i32;
            (pol.rank as i32) * 15 + favor_sum * 12 + (bribe_stones as i32 * 8) + base / 2
        };
        if rep < 45 {
            return Err(format!(
                "Council motion '{}' defeated ({rep}/45 Elder support — gain Peak Favor or bribe Spirit Stones).",
                motion.label()
            ));
        }
        let msg = {
            let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
            match motion {
                CouncilMotion::ShiftDoctrine(d) => {
                    pol.doctrine = d;
                    format!("Council of Elders passed: sect Doctrine shifted to {}.", d.label())
                }
                CouncilMotion::AllocateVeinBudget(peak) => {
                    if let Some(p) = pol.peaks.iter_mut().find(|x| x.peak == peak) {
                        p.spirit_vein_share += 10;
                        p.player_favor += 12;
                    }
                    format!("Council of Elders granted {} +10% Spirit-Vein share.", peak.label())
                }
                CouncilMotion::DeclareRivalCrusade => {
                    pol.patriarch_weakened = true;
                    pol.merit += 20;
                    "Council authorized a Sect Crusade! Rival skirmishes drain the Patriarch's strength (+20 Merit).".to_string()
                }
                CouncilMotion::ConfirmHeirSuccession => {
                    if pol.rank < SectRank::YoungSectMaster {
                        pol.rank = SectRank::YoungSectMaster;
                    }
                    format!("Council Elders sealed the jade decree: you are confirmed {}!", pol.rank.label())
                }
            }
        };
        self.world_mut().resource_mut::<SectPoliticsState>().politics_log.push(msg.clone());
        if record_replay {
            self.push_replay(ReplayCommand::CouncilVote { motion, bribe_stones });
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn sect_politics_act(&mut self, act: SectPoliticsAction) -> Result<String, String> {
        self.sect_politics_act_inner(act, true)
    }

    pub(crate) fn sect_politics_act_inner(&mut self, act: SectPoliticsAction, record_replay: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active cultivator.")?;
        let cur_peak = self.world().resource::<SectPoliticsState>().peak;
        let msg = match act {
            SectPoliticsAction::TakeRecruitmentTrial => {
                return self.take_recruitment_trial_inner(cur_peak, record_replay);
            }
            SectPoliticsAction::PromoteRank => {
                let (next_rank, merit_cost, need_realm_idx) = self
                    .world()
                    .resource::<SectPoliticsState>()
                    .rank
                    .merit_cost()
                    .ok_or("You already hold the highest rank of Sect Patriarch!")?;
                let realm_idx = self
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|c| self.content().realms.get(&c.realm))
                    .map_or(0, |r| r.order as usize);
                if realm_idx < need_realm_idx {
                    return Err(format!("Promotion to {} requires deeper cultivation realm.", next_rank.label()));
                }
                let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
                if pol.enrolled_faction.is_none() {
                    return Err("You must join a sect before claiming promotion.".to_string());
                }
                if pol.merit < merit_cost {
                    return Err(format!("Need {merit_cost} Sect Merit for {} (have {}).", next_rank.label(), pol.merit));
                }
                pol.merit -= merit_cost;
                pol.rank = next_rank;
                let msg = format!(
                    "Promoted to {}! (Scripture Pavilion clearance: Floor {}).",
                    next_rank.label(),
                    next_rank.pavilion_clearance()
                );
                pol.politics_log.push(msg.clone());
                msg
            }
            SectPoliticsAction::PayExtortion => {
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(15));
                if !paid {
                    return Err("Need 15 copper to appease your extortionist senior.".to_string());
                }
                let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
                let b = pol.bully_name.take().unwrap_or_else(|| "Senior Extortionist".to_string());
                pol.merit += 3;
                format!("Swallowed your pride and paid off {b} for temporary peace (+3 Merit).")
            }
            SectPoliticsAction::DefyBully => {
                let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
                let b = pol.bully_name.take().unwrap_or_else(|| "Outer Senior Bully".to_string());
                pol.merit += 12;
                if let Some(ps) = pol.peaks.iter_mut().find(|p| p.peak == cur_peak) {
                    ps.player_favor += 8;
                }
                format!("Humiliated {b} before the courtyard crowd! Peak disciples respect your spine (+12 Merit).")
            }
            SectPoliticsAction::FrameRivalElder(idx) => {
                let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
                if pol.enrolled_faction.is_none() {
                    return Err("Join a sect before submitting charges to Law-Enforcement.".to_string());
                }
                let i = (idx as usize).min(pol.rival_elders.len().saturating_sub(1));
                if pol.rival_elders.is_empty() {
                    return Err("No active internal rivals left to frame.".to_string());
                }
                let rival = pol.rival_elders.remove(i);
                pol.merit += 15;
                pol.mole_suspicion = pol.mole_suspicion.saturating_add(12);
                if let Some(law) = pol.peaks.iter_mut().find(|p| p.peak == SectPeak::LawEnforcementHall) {
                    law.influence += 6;
                }
                let note = format!(
                    "Law-Enforcement Hall Verdict: {rival} stripped of merit & banished to Punishment Cliff (+15 Merit)!"
                );
                pol.politics_log.push(note.clone());
                note
            }
            SectPoliticsAction::PoliticalMarriage => {
                let partner = {
                    let pol = self.world().resource::<SectPoliticsState>();
                    let cur = pol.enrolled_faction.as_deref().unwrap_or("");
                    if cur == "azure_cloud_sect" { "emerald_market" } else { "azure_cloud_sect" }.to_string()
                };
                add_reputation(self.world_mut(), &partner, 35);
                let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
                pol.political_spouse_faction = Some(partner.clone());
                pol.merit += 18;
                format!("Sealed an inter-sect Political Marriage with {partner} (+35 standing, +18 Merit).")
            }
            SectPoliticsAction::LaunchSuccessionCoup => {
                let (fac_opt, old_patriarch, sname, can_win) = {
                    let pol = self.world().resource::<SectPoliticsState>();
                    let support = (pol.rank as i32) * 20
                        + pol.peaks.iter().filter(|p| p.player_favor >= 10).count() as i32 * 18
                        + if pol.patriarch_weakened { 35 } else { 0 };
                    (pol.enrolled_faction.clone(), pol.patriarch_name.clone(), pol.enrolled_name.clone(), support >= 65)
                };
                let Some(fac) = fac_opt else {
                    return Err("Must belong to a sect to launch a Patriarch Succession Coup.".to_string());
                };
                if !can_win {
                    let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
                    pol.punishment_sentence_days += 7;
                    return Err(format!(
                        "Your coup against {old_patriarch} lacked Elder support (need Young Sect Master / weakened Patriarch / Peak favor) -> 7d Punishment Cliff!"
                    ));
                }
                let pname = crate::systems::label(self.world(), player).0;
                let psid = self.world().get::<StableId>(player).map(|s| s.0);
                {
                    let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
                    pol.rank = SectRank::Patriarch;
                    pol.patriarch_name = pname;
                    pol.patriarch_weakened = false;
                    pol.politics_log.push(format!("Coup succeeded! Seized Patriarch seat of {sname} from {old_patriarch}."));
                }
                {
                    let mut st = self.world_mut().resource_mut::<SectState>();
                    st.founded = true;
                    st.name = sname.clone();
                    st.faction = fac;
                    st.prestige += 40;
                    st.patriarch_id = psid;
                }
                format!("Blood & jade decree! You overthrew {old_patriarch} and ascended as Patriarch of {sname}!")
            }
            SectPoliticsAction::DefectBreakaway => {
                let prev_fac = {
                    let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
                    let prev = pol.enrolled_faction.take().ok_or("Not currently in a sect.")?;
                    pol.expelled_from.insert(prev.clone());
                    pol.enrolled_name = "Breakaway Independent Sect".to_string();
                    pol.rank = SectRank::Patriarch;
                    pol.covert_handler_faction = None;
                    prev
                };
                add_reputation(self.world_mut(), &prev_fac, -45);
                let _ = self.found_sect(None);
                format!("Tore your sect token in half and broke away from {prev_fac} to establish a rogue lineage!")
            }
            SectPoliticsAction::StudyScriptureFloor(floor) => {
                let f = floor.clamp(1, 5);
                let (clear, dao) = {
                    let pol = self.world().resource::<SectPoliticsState>();
                    (pol.rank.pavilion_clearance(), pol.peak.dao_focus().to_string())
                };
                if f > clear {
                    return Err(format!("Scripture Pavilion Floor {f} requires higher sect rank (clearance {clear}/5)."));
                }
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.progress += 14 + (f as u32) * 8;
                }
                crate::skills::awaken_or_boost(self.world_mut(), player, crate::skills::SkillRef::Core(crate::skills::SkillId::HeartCalm), 2);
                let sid = self.seed() ^ (f as u64).wrapping_mul(0x5E07_0001);
                let skill_id = self.world_mut().resource_mut::<crate::skills::SkillRegistry>().insert_generated(sid, format!("Pavilion Floor {f}"), Some(&dao));
                crate::skills::awaken_or_boost(self.world_mut(), player, crate::skills::SkillRef::Unique(skill_id), 1);
                format!("Studied Scripture Pavilion Floor {f}: comprehended profound {dao} passages (+Progress & Signature Skill)!")
            }
        };
        if record_replay {
            self.push_replay(ReplayCommand::SectPolitics(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
