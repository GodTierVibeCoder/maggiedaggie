//! V3.4 Living Sect Membership, 6 Competing Peaks/Halls, Council of Elders Votes,
//! Law-Enforcement Hall Justice & Framing, 5-Floor Scripture Pavilions,
//! 7-Year Recruitment Trials, Patriarch Succession Coups, and Defection / Breakaways.

use crate::components::*;
use crate::grid::GridPos;
use crate::rng::SimRng;
use crate::save::ReplayCommand;
use crate::sect::{SectRank, SectState};
use crate::sim::Simulation;
use crate::social::{Reputation, add_reputation};
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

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
pub enum SectTrialStyle {
    StandardGate,
    SweeperTribute,
    ConcealEvilHeart,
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
    EmbraceMadMonkAsura,
    /// Phase 7 (`E5`): 7-Year Grand Sect Tournament 1v1 Lei-Tai Bracket.
    StartGrandTournament,
    FightTournamentBout,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentBout {
    pub round: u8,
    pub round_label: String,
    pub opponent_name: String,
    pub opponent_peak: SectPeak,
    pub defeated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SectTournamentState {
    pub active: bool,
    pub current_round: u8,
    pub bouts: Vec<TournamentBout>,
    pub active_opponent_sid: Option<u64>,
    pub championships_won: u32,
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
    #[serde(default)]
    pub precepts_active: bool,
    #[serde(default)]
    pub precept_violations: u8,
    #[serde(default)]
    pub mad_monk_asura: bool,
    #[serde(default)]
    pub beggar_knots: u8,
    #[serde(default)]
    pub infiltrated_evil_heart: bool,
    #[serde(default)]
    pub active_trial: Option<crate::sect_trials::ActiveSectTrial>,
    #[serde(default = "default_trial_peak")]
    pub preferred_trial_peak: SectPeak,
    #[serde(default)]
    pub examiner_factions: BTreeMap<u64, String>,
    #[serde(default)]
    pub recruiter_leads: BTreeMap<u64, crate::sect_trials::TownRecruiterLead>,
    #[serde(default)]
    pub tournament: SectTournamentState,
    #[serde(default)]
    pub pavilion_floor_cooldown_day: BTreeMap<u8, u32>,
}

fn default_trial_peak() -> SectPeak {
    SectPeak::SwordPeak
}

pub fn is_monastic_precept_active(world: &World) -> bool {
    world
        .get_resource::<SectPoliticsState>()
        .is_some_and(|p| p.precepts_active && !p.mad_monk_asura)
}

pub fn is_mad_monk_asura(world: &World) -> bool {
    world
        .get_resource::<SectPoliticsState>()
        .is_some_and(|p| p.mad_monk_asura)
}

/// Record a violation of Golden Bell Monastery precepts (meat, wine, marriage, or innocent murder).
/// At 3 violations the monk breaks free into the *Po Jie* Fallen / Mad Asura Monk state.
pub fn record_monastic_precept_breach(world: &mut World, actor: Entity, reason: &str) {
    let triggered = {
        let Some(mut pol) = world.get_resource_mut::<SectPoliticsState>() else { return };
        if !pol.precepts_active || pol.mad_monk_asura {
            return;
        }
        pol.precept_violations = pol.precept_violations.saturating_add(1);
        pol.merit = pol.merit.saturating_sub(10);
        if pol.precept_violations >= 3 {
            pol.precepts_active = false;
            pol.mad_monk_asura = true;
            let note = format!(
                "PO JIE! Shattered 3 monastic precepts ({reason}), cast out from Arhat calm into the ferocious Mad Asura Monk path (+35% melee & 0-Qi Fist dmg)!"
            );
            pol.politics_log.push(note.clone());
            Some((true, note))
        } else {
            let v = pol.precept_violations;
            let note = format!(
                "Monastic Precept Breach ({v}/3: {reason})! (-10 Merit, +8 Heart Demon)"
            );
            pol.politics_log.push(note.clone());
            Some((false, note))
        }
    };
    if let Some((became_asura, note)) = triggered {
        if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
            cult.heart_demon = cult.heart_demon.saturating_add(if became_asura { 14 } else { 8 }).min(120);
        }
        push_log(world, note);
    }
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
            precepts_active: false,
            precept_violations: 0,
            mad_monk_asura: false,
            beggar_knots: 0,
            infiltrated_evil_heart: false,
            active_trial: None,
            preferred_trial_peak: SectPeak::SwordPeak,
            examiner_factions: BTreeMap::new(),
            recruiter_leads: BTreeMap::new(),
            tournament: SectTournamentState::default(),
            pavilion_floor_cooldown_day: BTreeMap::new(),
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

    /// Earned Sect Entrance Trial (or Sweeper Tribute), requires standing at the sect's site
    /// or beside an NPC of that faction. Grants starter robes/token and queues a Sect Induction popup.
    pub fn attempt_sect_entrance_trial(
        &mut self,
        faction_id: &str,
        peak: SectPeak,
        sweeper_tribute: bool,
    ) -> Result<String, String> {
        let style = if sweeper_tribute {
            SectTrialStyle::SweeperTribute
        } else {
            SectTrialStyle::StandardGate
        };
        self.attempt_sect_entrance_trial_styled_inner(faction_id, peak, style, true)
    }

    pub fn attempt_sect_entrance_trial_styled(
        &mut self,
        faction_id: &str,
        peak: SectPeak,
        style: SectTrialStyle,
    ) -> Result<String, String> {
        self.attempt_sect_entrance_trial_styled_inner(faction_id, peak, style, true)
    }

    pub(crate) fn attempt_sect_entrance_trial_inner(
        &mut self,
        faction_id: &str,
        peak: SectPeak,
        sweeper_tribute: bool,
        record_replay: bool,
    ) -> Result<String, String> {
        let style = if sweeper_tribute {
            SectTrialStyle::SweeperTribute
        } else {
            SectTrialStyle::StandardGate
        };
        self.attempt_sect_entrance_trial_styled_inner(faction_id, peak, style, record_replay)
    }

    pub(crate) fn attempt_sect_entrance_trial_styled_inner(
        &mut self,
        faction_id: &str,
        peak: SectPeak,
        style: SectTrialStyle,
        record_replay: bool,
    ) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Enter the sect's mountain gate parcel first to take the Entrance Trial.".to_string());
        }
        let player = self.player().ok_or("No active cultivator.")?;
        let ppos = self.player_pos().ok_or("No position.")?;
        let sname = self
            .content()
            .factions
            .get(faction_id)
            .map(|f| f.name.clone())
            .ok_or_else(|| format!("Unknown sect faction '{faction_id}'."))?;
        if self.world().resource::<SectPoliticsState>().expelled_from.contains(faction_id) {
            return Err(format!("The Law-Enforcement Hall bars you from re-entering {sname}!"));
        }
        if self.world().resource::<SectPoliticsState>().enrolled_faction.is_some() {
            return Err("You already belong to a sect. Leave or defect before swearing a new gate oath.".to_string());
        }
        let ws = self.world_state();
        let at_sect_site = ws
            .sites
            .get(ws.current_site as usize)
            .is_some_and(|s| s.faction == faction_id);
        let near_faction_npc = {
            let w = self.world();
            w.iter_entities().any(|e| {
                e.id() != player
                    && e.get::<Dead>().is_none()
                    && e.get::<Faction>().is_some_and(|f| f.0 == faction_id)
                    && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 6)
            })
        };
        if !at_sect_site && !near_faction_npc {
            return Err(format!(
                "Travel to {sname}'s mountain gate or speak with one of their elders/recruiters in person to take the Entrance Trial."
            ));
        }

        let is_monastic = faction_id == "golden_bell_monastery";
        let is_beggar = faction_id == "beggars_sect";
        let is_demonic = faction_id.contains("bandit")
            || faction_id.contains("crimson")
            || faction_id.contains("blood")
            || faction_id.contains("demonic");
        let is_orthodox = !is_demonic && !is_monastic && !is_beggar;
        let sweeper_tribute = style == SectTrialStyle::SweeperTribute;
        let mut concealed_ok = false;
        let mut extra_merit = 0u32;
        let mut extra_favor = 0i32;

        let (rank, trial_note, extra_rules) = if sweeper_tribute {
            let paid = self
                .world_mut()
                .get_mut::<Wallet>(player)
                .is_some_and(|mut w| w.pay_copper_value(35));
            if !paid {
                return Err("Need 35c tribute to enter as a Sweeper servant disciple.".to_string());
            }
            self.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY / 2;
            (
                SectRank::Sweeper,
                "Paid 35c gate tribute and swore to sweep the outer stone steps until promoted.".to_string(),
                "Rule I: Complete chores to earn outer robe standing.".to_string(),
            )
        } else if is_monastic {
            let (hp_cur, hp_max) = self.world().get::<Health>(player).map_or((10, 10), |h| (h.current, h.max.max(1)));
            let burn = (hp_max * 15 / 100).max(1).min(hp_cur.saturating_sub(1));
            if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                h.current = (h.current - burn).max(1);
            }
            if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                c.heart_demon = c.heart_demon.saturating_sub(25);
            }
            crate::persona_stats::grow_persona_stat(
                self.world_mut(),
                player,
                crate::persona_stats::PersonaAttr::Willpower,
                1,
                "enduring the Nine Incense Ring-Scar Ordination",
            );
            self.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY;
            (
                SectRank::OuterDisciple,
                format!("Endured the Nine Incense Ring-Scar Ordination (-{burn} HP, -25 Heart Demon, +1 Willpower)."),
                "Monastic Vows: Keep meat, wine, marriage & murder precepts for +25% Arhat Armor & -50% Heart-Demon gain (3 breaches -> Mad Asura Monk!).".to_string(),
            )
        } else if is_beggar {
            self.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY / 2;
            crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::SilverTongue, 3);
            (
                SectRank::OuterDisciple,
                "Passed the Broken-Bowl Humility & Street-Wit Trial (received 1-Knot Hemp Pouch).".to_string(),
                "Gaibang Brotherhood: Beg for alms & Eavesdrop on crowds to uncover hidden NPC secrets and secret-realm leads!".to_string(),
            )
        } else if is_demonic {
            let (hp_cur, hp_max) = self.world().get::<Health>(player).map_or((10, 10), |h| (h.current, h.max.max(1)));
            if hp_cur * 100 / hp_max < 45 {
                return Err("Recover past 45% HP before entering the Blood-Pit Survival Brawl.".to_string());
            }
            let pit_cost = (hp_max * 30 / 100).max(1);
            if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                h.current = (h.current - pit_cost).max(1);
            }
            let karma = self.world().get::<Cultivation>(player).map_or(0, |c| c.karma);
            if karma < 0 {
                extra_merit = 10;
                extra_favor = 8;
            }
            self.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY;
            (
                SectRank::OuterDisciple,
                format!("Survived the ruthless Blood-Pit Brawl (-{pit_cost} HP{}).", if karma < 0 { ", ruthless bonus +10 Merit" } else { "" }),
                "Stronghold Law: Strength rules all, plunder, extortion, and dark karma earn Elder favor.".to_string(),
            )
        } else {
            let karma = self.world().get::<Cultivation>(player).map_or(0, |c| c.karma);
            let demon = self.world().get::<Cultivation>(player).map_or(0, |c| c.heart_demon);
            let evil_heart = karma < -15 || demon >= 45;
            if evil_heart && style != SectTrialStyle::ConcealEvilHeart {
                return Err(format!(
                    "The Jasper Heart-Mirror trembles before your dark Dao heart (Karma {karma}, Heart Demon {demon})! Choose 'Conceal Evil Dao-Heart' (hard check using Concealed Aura, Mask, Stealth, HeartCalm & Wit) or seek an unorthodox stronghold."
                ));
            }
            let mut conceal_note = String::new();
            if evil_heart && style == SectTrialStyle::ConcealEvilHeart {
                let stance_b = if crate::weiya::aura_stance_of(self.world(), player) == AuraStance::Concealed { 28 } else { 0 };
                let mask_b = if self.world().resource::<crate::tianji_scrolls::TianjiState>().mask_active { 26 } else { 0 };
                let stealth = crate::skills::skill_level(self.world(), player, crate::skills::SkillId::BreathStealth) as i32 * 3;
                let calm = crate::skills::skill_level(self.world(), player, crate::skills::SkillId::HeartCalm) as i32 * 3;
                let tongue = crate::skills::skill_level(self.world(), player, crate::skills::SkillId::SilverTongue) as i32 * 2;
                let mental = self
                    .world()
                    .get::<crate::persona_stats::PersonaStats>(player)
                    .map_or(30, |p| (p.wit as i32 + p.willpower as i32) / 3);
                let d30 = self.world_mut().resource_mut::<SimRng>().range_inclusive(1, 30);
                let score = stance_b + mask_b + stealth + calm + tongue + mental + d30;
                let dc = 72 + (-karma).max(0) * 3 / 4 + demon as i32 / 2;
                if score < dc {
                    let hp_max = self.world().get::<Health>(player).map_or(20, |h| h.max.max(1));
                    let strike = (hp_max * 30 / 100).max(1);
                    if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                        h.current = (h.current - strike).max(1);
                    }
                    add_reputation(self.world_mut(), faction_id, -20);
                    self.world_mut().resource_mut::<SectPoliticsState>().mole_suspicion =
                        self.world().resource::<SectPoliticsState>().mole_suspicion.saturating_add(18);
                    return Err(format!(
                        "EXPOSED! The Jasper Heart-Mirror flashes crimson ({score} vs DC {dc})! The proctor palm-strikes you out the gate (-{strike} HP, -20 rep)."
                    ));
                }
                concealed_ok = true;
                crate::persona_stats::grow_persona_stat(self.world_mut(), player, crate::persona_stats::PersonaAttr::Wit, 2, "deceiving the Orthodox Heart-Mirror");
                crate::persona_stats::grow_persona_stat(self.world_mut(), player, crate::persona_stats::PersonaAttr::Presence, 1, "smiling past Orthodox examiners");
                conceal_note = format!(" [Fooled the Heart-Mirror! {score} vs DC {dc}, Covert Infiltrator]");
            }
            let (hp_cur, hp_max) = self
                .world()
                .get::<Health>(player)
                .map_or((10, 10), |h| (h.current, h.max.max(1)));
            if hp_cur * 100 / hp_max < 50 {
                return Err("Recover past 50% HP before stepping into the gate Entrance Trial ring.".to_string());
            }
            let spar_cost = (hp_max * 25 / 100).max(1);
            if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                h.current = (h.current - spar_cost).max(1);
            }
            self.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY;
            (
                SectRank::OuterDisciple,
                format!("Cleared 3-Gate Trial: Heart-Mirror, Elemental Pillar & 3-exchange Proctor spar (-{spar_cost} HP, 1 day passed).{conceal_note}"),
                "Rule I: Obey Law-Enforcement Hall summons and uphold peak standing.".to_string(),
            )
        };
        let _ = is_orthodox;

        {
            let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
            pol.enrolled_faction = Some(faction_id.to_string());
            pol.enrolled_name = sname.clone();
            pol.rank = rank;
            pol.peak = peak;
            if is_monastic && !sweeper_tribute {
                pol.precepts_active = true;
                pol.precept_violations = 0;
                pol.mad_monk_asura = false;
            }
            if is_beggar && !sweeper_tribute {
                pol.beggar_knots = pol.beggar_knots.max(1);
            }
            if concealed_ok {
                pol.infiltrated_evil_heart = true;
            }
            if !sweeper_tribute {
                pol.trial_passed = true;
                pol.merit += 15 + extra_merit;
            }
            if let Some(ps) = pol.peaks.iter_mut().find(|p| p.peak == peak) {
                ps.player_favor += if sweeper_tribute { 6 } else { 15 + extra_favor };
            }
            pol.politics_log.push(format!(
                "Inducted into {sname} as {} under {}. {trial_note}",
                rank.label(),
                peak.label()
            ));
        }
        add_reputation(self.world_mut(), faction_id, if sweeper_tribute { 8 } else { 15 });

        let mut starter_gifts = Vec::new();
        let has_item = |sim: &Simulation, item_id: &str| {
            sim.world()
                .get::<Inventory>(player)
                .is_some_and(|inv| {
                    inv.items
                        .iter()
                        .any(|e| sim.world().get::<ItemKind>(*e).is_some_and(|k| k.0 == item_id))
                })
        };
        let gifts: [&str; 2] = if is_monastic {
            ["bodhi_prayer_beads", "padded_robe"]
        } else if is_beggar {
            ["knotted_beggar_gourd", "blank_jade_slip"]
        } else {
            ["padded_robe", "blank_jade_slip"]
        };
        for gift_id in gifts {
            if !has_item(self, gift_id)
                && self.content().items.contains_key(gift_id)
                && let Ok(item_e) = self.spawn_item(gift_id, ppos)
            {
                self.world_mut().entity_mut(item_e).remove::<GridPos>();
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(item_e);
                }
                let gname = self
                    .content()
                    .items
                    .get(gift_id)
                    .map_or_else(|| gift_id.to_string(), |d| d.name.clone());
                starter_gifts.push(gname);
            }
        }
        let gift_line = if starter_gifts.is_empty() {
            "Starter vestments already held in pack.".to_string()
        } else {
            format!("Granted: {}", starter_gifts.join(", "))
        };
        let mut badges = vec![rank.label().to_string(), peak.label().to_string()];
        if concealed_ok {
            badges.push("Covert Infiltrator".to_string());
        } else if is_monastic && !sweeper_tribute {
            badges.push("Monastic Precepts".to_string());
        } else if is_beggar && !sweeper_tribute {
            badges.push("1-Knot Pouch".to_string());
        }
        self.world_mut()
            .resource_mut::<crate::scene_popups::ScenePopupQueue>()
            .push_scene(crate::scene_popups::ScenePopupData {
                kind: "sect_induction".to_string(),
                icon: "sect".to_string(),
                title: format!("Inducted into {sname}"),
                subtitle: format!("{} · {}", rank.label(), peak.label()),
                flavor: if is_monastic {
                    "Bronze temple bells echo nine times across the courtyard as incense scars sear your vow into memory.".to_string()
                } else if is_beggar {
                    "Laughter rings over cracked earthenware bowls as a seasoned elder ties a single knot upon your hemp pouch.".to_string()
                } else {
                    "Incense curls beneath the mountain gate bell as your name is brushed into the outer ledger.".to_string()
                },
                lines: vec![
                    trial_note.clone(),
                    format!("Assigned Peak: {} ({} focus)", peak.label(), peak.dao_focus()),
                    extra_rules,
                    "Rule II: Earn Merit through trials, commissions, and Scripture Pavilion study.".to_string(),
                    gift_line,
                ],
                badges,
            });
        if record_replay {
            self.push_replay(ReplayCommand::SectEntranceTrialStyled {
                faction: faction_id.to_string(),
                peak,
                style,
            });
        }
        let clean_note = trial_note.trim_end_matches('.');
        let msg = format!("Inducted into {sname} as {} under {}! ({clean_note})", rank.label(), peak.label());
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_SECT_TRIAL);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Entrance trials available at the player's current physical location (matching biome or recruiter within 8 tiles).
    pub fn available_sect_trials_here(&self) -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
        let biome = self.world().resource::<crate::sim::ActiveBiome>().0.clone();
        let site_fac = {
            let ws = self.world_state();
            ws.sites.get(ws.current_site as usize).map(|s| s.faction.clone()).unwrap_or_default()
        };
        let ppos = self
            .world()
            .iter_entities()
            .find(|e| e.contains::<DirectPlayerControl>() && e.get::<Dead>().is_none())
            .and_then(|e| e.get::<GridPos>().copied());
        let has_npc = |fac: &str, kinds: &[&str]| -> bool {
            ppos.is_some_and(|pp| {
                self.world().iter_entities().any(|e| {
                    e.get::<Dead>().is_none()
                        && e.get::<HostileAi>().is_none()
                        && e.get::<GridPos>().is_some_and(|p| p.chebyshev(pp) <= 8)
                        && (e.get::<Faction>().is_some_and(|f| f.0 == fac)
                            || e.get::<CreatureKind>().is_some_and(|k| kinds.contains(&k.0.as_str())))
                })
            })
        };
        let mut out = Vec::new();
        if biome == "azure_cloud_sect" || site_fac == "azure_cloud_sect" || has_npc("azure_cloud_sect", &["sect_elder", "sect_disciple"]) {
            out.push((
                "azure_cloud_sect",
                "Azure Cloud Sect",
                "Azure Cloud Sect, 3-Gate Orthodox Trial (Heart-Mirror + Spar)",
                "Azure Cloud Sect, Sweeper Tribute (35c)",
            ));
        }
        if biome == "black_wind_stronghold" || site_fac == "black_wind_bandits" || has_npc("black_wind_bandits", &["bandit_chief"]) {
            out.push((
                "black_wind_bandits",
                "Black Wind Stronghold",
                "Black Wind Stronghold, Blood-Pit Survival Trial",
                "Black Wind Stronghold, Initiate Tribute (35c)",
            ));
        }
        if site_fac == "golden_bell_monastery" || has_npc("golden_bell_monastery", &["monastic_abbot"]) {
            out.push((
                "golden_bell_monastery",
                "Golden Bell Monastery",
                "Golden Bell Monastery, Ring-Scar Ordination & Precept Vow",
                "Golden Bell Monastery, Temple Sweeper Tribute (35c)",
            ));
        }
        if site_fac == "beggars_sect" || has_npc("beggars_sect", &["vagrant_beggar_elder"]) {
            out.push((
                "beggars_sect",
                "Nine-Knot Beggars' Sect",
                "Nine-Knot Beggars' Sect, Broken-Bowl Street-Wit Trial",
                "Nine-Knot Beggars' Sect, Donate Alms-Bowl Fee (35c)",
            ));
        }
        out
    }

    /// Beggars' Sect / street-begging alms action with chance of a Disguised Old Monster fortuitous gift.
    pub fn beg_for_alms(&mut self) -> Result<String, String> {
        self.beg_for_alms_inner(true)
    }

    pub(crate) fn beg_for_alms_inner(&mut self, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active cultivator.")?;
        let knots = self.world().resource::<SectPoliticsState>().beggar_knots;
        let fortune = self.world().get::<crate::persona_stats::PersonaStats>(player).map_or(50, |p| p.fortune as u32);
        let roll = self.world_mut().resource_mut::<SimRng>().range_inclusive(1, 100) as u32;
        let mut copper = 4 + knots as u64 * 5 + self.world_mut().resource_mut::<SimRng>().range_inclusive(0, 12) as u64;
        if crate::ecology_phenomena::active_hexagram(self.world()) == Some(6) {
            copper *= 2;
        }
        if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
            w.receive_copper_value(copper);
        }
        crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::SilverTongue, 2);
        self.world_mut().resource_mut::<GameTime>().ticks += 25;
        let bonus = if roll <= (14 + fortune / 5 + knots as u32 * 2).min(45) {
            crate::skills::grant_inspiration(self.world_mut(), player, 200);
            if self.content().items.contains_key("minor_healing_pill")
                && let Some(pe) = crate::items::spawn_standard_item(self.world_mut(), "minor_healing_pill")
                && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
            {
                inv.items.push(pe);
            }
            " A ragged 'Old Monster' chuckles, tossing you a healing pill & +200 Skill Inspiration!"
        } else {
            ""
        };
        if record {
            self.push_replay(ReplayCommand::BegForAlms);
        }
        let trial_note = crate::sect_trials::on_trial_beg_alms(self.world_mut(), player);
        let msg = format!("You rattle your alms-bowl and gather {copper}c from passersby.{bonus}{trial_note}");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Beggars' Sect signature action: actively eavesdrop on local crowds to uncover hidden NPC
    /// secrets (`KNOW_INNER_HEART`, motives, skills, bonds), rumors, and undiscovered Secret Realms!
    pub fn eavesdrop_crowd_secrets(&mut self) -> Result<String, String> {
        self.eavesdrop_crowd_secrets_inner(true)
    }

    pub(crate) fn eavesdrop_crowd_secrets_inner(&mut self, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to listen.")?;
        let knots = self.world().resource::<SectPoliticsState>().beggar_knots;
        let in_beggars = self.world().resource::<SectPoliticsState>().enrolled_faction.as_deref() == Some("beggars_sect");
        let stealth_lv = crate::skills::skill_level(self.world(), player, crate::skills::SkillId::BreathStealth);
        if !in_beggars && knots == 0 && stealth_lv < 3 && !crate::sect_trials::is_beggars_eavesdrop_trial(self.world()) {
            return Err("Join the Nine-Knot Beggars' Sect (or reach Breath-Veiling Shadow Lv.3) to run crowd eavesdropping networks.".to_string());
        }
        let radius = 8 + knots as i32 * 2 + stealth_lv as i32 / 2;
        let targets: Vec<(Entity, String)> = self
            .world()
            .iter_entities()
            .filter(|e| {
                e.id() != player
                    && e.get::<Dead>().is_none()
                    && e.get::<CreatureKind>().is_some()
                    && e.get::<GridPos>().is_some_and(|p| p.chebyshev(ppos) <= radius)
            })
            .map(|e| (e.id(), crate::systems::label(self.world(), e.id()).0))
            .collect();
        let bits = crate::knowledge::KNOW_INNER_HEART
            | crate::knowledge::KNOW_SKILLS_ARTS
            | crate::knowledge::KNOW_RELATIONS
            | crate::knowledge::KNOW_ROOT_PHYSIQUE;
        let mut revealed_names = Vec::new();
        for (ent, name) in &targets {
            crate::knowledge::reveal_to_player(self.world_mut(), *ent, bits);
            revealed_names.push(name.clone());
        }
        let realm_lead = if knots >= 2 || in_beggars {
            let mut ws = self.world_mut().resource_mut::<crate::world_sim::WorldState>();
            ws.sites
                .iter_mut()
                .find(|s| !s.discovered && s.kind == crate::world_sim::SiteKind::SecretRealm)
                .map(|s| {
                    s.discovered = true;
                    format!(" Overheard secret realm lead: {} [{},{}] ({}★)!", s.name, s.x, s.y, s.danger)
                })
        } else {
            None
        };
        if let Some(first_name) = revealed_names.first() {
            let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
            let text = format!("Gaibang ears caught whispered secrets about {first_name}'s inner motives & bonds.");
            self.world_mut()
                .resource_mut::<crate::world_sim::WorldState>()
                .rumors
                .push(crate::duels::RumorEntry {
                    day,
                    distortion: 0,
                    base_deed: format!("Secret of {first_name}"),
                    rendered: text,
                });
        }
        crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::BreathStealth, 3);
        crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::SilverTongue, 2);
        crate::skills::grant_inspiration(self.world_mut(), player, 90);
        self.world_mut().resource_mut::<GameTime>().ticks += 30;
        if record {
            self.push_replay(ReplayCommand::EavesdropCrowd);
        }
        let trial_note = crate::sect_trials::on_trial_eavesdrop(self.world_mut());
        let lead_txt = realm_lead.unwrap_or_default();
        let msg = if revealed_names.is_empty() {
            format!("You blend into the alley shadows, no NPC secrets within {radius} tiles.{lead_txt}{trial_note}")
        } else {
            format!(
                "Eavesdropping uncovers hidden motives, arts & bonds for {} NPC(s) ({}).{lead_txt}{trial_note}",
                revealed_names.len(),
                revealed_names.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
            )
        };
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_TIANJI_MASK_OR_RUMOR);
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
                "Council motion '{}' defeated ({rep}/45 Elder support, gain Peak Favor or bribe Spirit Stones).",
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
        if let CouncilMotion::ShiftDoctrine(d) = motion
            && let Some(mut sc) = self.world_mut().get_resource_mut::<crate::sect_commander::SectCommanderState>()
        {
            sc.doctrine = match d {
                SectDoctrine::OrthodoxRighteous => crate::sect_commander::SectLawDoctrine::Righteous,
                SectDoctrine::SecludedScholarly | SectDoctrine::ExpansionistHegemon => {
                    crate::sect_commander::SectLawDoctrine::Pragmatic
                }
                SectDoctrine::RuthlessDemonic => crate::sect_commander::SectLawDoctrine::Demonic,
            };
        }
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
                if pol.enrolled_faction.as_deref() == Some("beggars_sect") {
                    pol.beggar_knots = (pol.beggar_knots + 1).min(9);
                }
                let knot_note = if pol.enrolled_faction.as_deref() == Some("beggars_sect") {
                    format!(" ({}-Knot Hemp Pouch)", pol.beggar_knots)
                } else {
                    String::new()
                };
                let msg = format!(
                    "Promoted to {}{knot_note}! (Scripture Pavilion clearance: Floor {}).",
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
                record_monastic_precept_breach(self.world_mut(), player, "political marriage");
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
                // Enforce the same (and traitor-stricter) progression gates BEFORE mutating state.
                if self.in_overworld_map() {
                    return Err("Step onto an unclaimed local parcel before breaking away to erect a rogue sect.".to_string());
                }
                let realm_order = self
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|c| self.content().realms.get(&c.realm))
                    .map_or(0, |r| r.order);
                let paths = self.ascension_paths();
                if realm_order < 3 && paths.tixiu.realm.tier() < 2 && paths.soul.soul_tier < 2 {
                    return Err("Defecting to found a Breakaway Sect requires Foundation Establishment (or Body/Soul Tier 2+).".to_string());
                }
                let (cur_fac, cur_rank, cur_merit) = {
                    let pol = self.world().resource::<SectPoliticsState>();
                    let fac = pol.enrolled_faction.clone().ok_or("Not currently in a sect.")?;
                    (fac, pol.rank, pol.merit)
                };
                if cur_rank < SectRank::InnerDisciple && cur_merit < 45 {
                    return Err(format!(
                        "Need Inner Disciple rank or 45+ Merit to rally defectors (currently {}, {} Merit).",
                        cur_rank.label(),
                        cur_merit
                    ));
                }
                let (ox, oy) = self.world_state().player_overworld_pos();
                let in_major_hq = self.world_state().sites.iter().any(|s| {
                    s.x == ox
                        && s.y == oy
                        && matches!(
                            s.kind,
                            crate::world_sim::SiteKind::Sect | crate::world_sim::SiteKind::ImperialCapital
                        )
                });
                if in_major_hq {
                    return Err("Cannot raise a Breakaway Sect banner inside an existing Sect HQ or Imperial Capital.".to_string());
                }
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(150));
                if !paid {
                    return Err("Need 150c silver treasury to bribe defectors and erect a Breakaway Sect.".to_string());
                }
                {
                    let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
                    pol.enrolled_faction = None;
                    pol.expelled_from.insert(cur_fac.clone());
                    pol.enrolled_name = "Breakaway Independent Sect".to_string();
                    pol.rank = SectRank::Patriarch;
                    pol.covert_handler_faction = None;
                }
                add_reputation(self.world_mut(), &cur_fac, -65);
                if !self.sect_founded() {
                    let _ = self.found_sect_inner(Some("Breakaway Independent Sect".to_string()), false);
                }
                {
                    let mut ws = self.world_mut().resource_mut::<crate::world_sim::WorldState>();
                    if let Some(f) = ws.factions.get_mut(&cur_fac) {
                        *f.grudges.entry("player_sect".to_string()).or_insert(0) += 75;
                    }
                    if let Some(pf) = ws.factions.get_mut("player_sect") {
                        *pf.grudges.entry(cur_fac.clone()).or_insert(0) += 75;
                    }
                }
                self.world_mut()
                    .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                    .push_scene(crate::scene_popups::ScenePopupData {
                        kind: "sect_induction".to_string(),
                        icon: "sect".to_string(),
                        title: "Rogue Lineage Founded!".to_string(),
                        subtitle: "Breakaway Independent Sect · Patriarch".to_string(),
                        flavor: "You snap your jade sect token in half before stunned disciples and raise a defiant banner over unclaimed ground."
                            .to_string(),
                        lines: vec![
                            format!("Expelled & hunted by {cur_fac} (-65 Reputation)."),
                            "Treasury committed: 150c spent to secure mountain-gate wards.".to_string(),
                            "You now stand as Patriarch, guard your gate against righteous retribution.".to_string(),
                        ],
                        badges: vec!["Patriarch".to_string(), "Rogue Lineage".to_string()],
                    });
                format!("Tore your sect token in half and broke away from {cur_fac} (-65 Rep, -150c) to establish a rogue lineage!")
            }
            SectPoliticsAction::EmbraceMadMonkAsura => {
                let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
                if !pol.precepts_active {
                    return Err("Only an ordained Golden Bell monk can shatter their precepts into the Mad Asura path.".to_string());
                }
                pol.precepts_active = false;
                pol.mad_monk_asura = true;
                pol.precept_violations = 3;
                let note = "You broke your temple vows and got thrown out as a Mad Asura Monk (Kuang Seng, +35% melee & 0-Qi Fist damage).".to_string();
                pol.politics_log.push(note.clone());
                note
            }
            SectPoliticsAction::StudyScriptureFloor(floor) => {
                let f = floor.clamp(1, 5);
                let cur_day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
                let merit_cost = (f as u32 - 1) * 8;
                let (clear, dao, merit_have, ready_day) = {
                    let pol = self.world().resource::<SectPoliticsState>();
                    (
                        pol.rank.pavilion_clearance(),
                        pol.peak.dao_focus().to_string(),
                        pol.merit,
                        pol.pavilion_floor_cooldown_day.get(&f).copied().unwrap_or(0),
                    )
                };
                if f > clear {
                    return Err(format!("Scripture Pavilion Floor {f} requires higher sect rank (clearance {clear}/5)."));
                }
                if cur_day < ready_day {
                    return Err(format!("Pavilion Floor {f} is still settling in your mind ({} day(s) cooldown).", ready_day - cur_day));
                }
                if merit_have < merit_cost {
                    return Err(format!("Pavilion Floor {f} requires {merit_cost} Sect Merit (you have {merit_have})."));
                }
                {
                    let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
                    pol.merit = pol.merit.saturating_sub(merit_cost);
                    pol.pavilion_floor_cooldown_day.insert(f, cur_day + 7);
                }
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.progress += 14 + (f as u32) * 8;
                }
                crate::skills::awaken_or_boost(self.world_mut(), player, crate::skills::SkillRef::Core(crate::skills::SkillId::HeartCalm), 2);
                let sid = self.seed() ^ (f as u64).wrapping_mul(0x5E07_0001);
                let skill_id = self.world_mut().resource_mut::<crate::skills::SkillRegistry>().insert_generated(sid, format!("Pavilion Floor {f}"), Some(&dao));
                crate::skills::awaken_or_boost(self.world_mut(), player, crate::skills::SkillRef::Unique(skill_id), 1);
                format!("Studied Scripture Pavilion Floor {f} (-{merit_cost} Merit, 7d cooldown): comprehended {dao} passages.")
            }
            SectPoliticsAction::StartGrandTournament => {
                let (fac, sname) = {
                    let pol = self.world().resource::<SectPoliticsState>();
                    (
                        pol.enrolled_faction.clone().unwrap_or_else(|| "azure_cloud_sect".to_string()),
                        if pol.enrolled_faction.is_some() {
                            pol.enrolled_name.clone()
                        } else {
                            "Six-Peaks Invitational".to_string()
                        },
                    )
                };
                let bouts = vec![
                    TournamentBout {
                        round: 1,
                        round_label: "Quarterfinal".to_string(),
                        opponent_name: "Senior Brother Zhou Yan (Pill Cauldron)".to_string(),
                        opponent_peak: SectPeak::PillCauldronHall,
                        defeated: false,
                    },
                    TournamentBout {
                        round: 2,
                        round_label: "Semifinal".to_string(),
                        opponent_name: "Peak Prodigy Lin Shuang (Formation Peak)".to_string(),
                        opponent_peak: SectPeak::FormationPeak,
                        defeated: false,
                    },
                    TournamentBout {
                        round: 3,
                        round_label: "Grand Final".to_string(),
                        opponent_name: "Chief Disciple Gu Tianjian (Sword Peak)".to_string(),
                        opponent_peak: SectPeak::SwordPeak,
                        defeated: false,
                    },
                ];
                let first_name = bouts[0].opponent_name.clone();
                let opp_sid = if !self.in_overworld_map() {
                    let ppos = self.player_pos().unwrap_or_default();
                    crate::duels::spawn_honor_opponent(self.world_mut(), ppos, &fac, 1, Some(1), &first_name)
                        .and_then(|e| self.world().get::<StableId>(e).map(|s| s.0))
                } else {
                    None
                };
                {
                    let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
                    pol.tournament.active = true;
                    pol.tournament.current_round = 1;
                    pol.tournament.bouts = bouts;
                    pol.tournament.active_opponent_sid = opp_sid;
                    pol.politics_log.push(format!("Opened 7-Year Grand Sect Tournament at {sname}, Quarterfinal vs {first_name}!"));
                }
                if let Some(sid) = opp_sid {
                    self.world_mut().resource_mut::<crate::world_sim::WorldState>().active_duel =
                        Some(crate::duels::ActiveHonorDuel {
                            opponent_id: sid,
                            sect_faction: fac,
                            rung: 1,
                            tournament_round: Some(1),
                            foul_committed: false,
                            duel_pact_idx: None,
                        });
                }
                format!("7-Year Grand Sect Tournament begun! Quarterfinal challenger [{first_name}] stepped onto the lei-tai!")
            }
            SectPoliticsAction::FightTournamentBout => {
                let (active, cur_round, opp_name, fac) = {
                    let pol = self.world().resource::<SectPoliticsState>();
                    if !pol.tournament.active {
                        return Err("Start the 7-Year Grand Sect Tournament first.".to_string());
                    }
                    let r = pol.tournament.current_round.clamp(1, 3);
                    let bout = pol.tournament.bouts.get((r - 1) as usize);
                    (
                        pol.tournament.active,
                        r,
                        bout.map_or_else(|| "Peak Prodigy".to_string(), |b| b.opponent_name.clone()),
                        pol.enrolled_faction.clone().unwrap_or_else(|| "azure_cloud_sect".to_string()),
                    )
                };
                let _ = active;
                // Require challenger to be defeated/yielded on the lei-tai before advancing.
                let opp_sid_opt = self.world().resource::<SectPoliticsState>().tournament.active_opponent_sid;
                if let Some(osid) = opp_sid_opt {
                    let still_hostile = self
                        .world()
                        .iter_entities()
                        .any(|e| {
                            e.get::<StableId>().is_some_and(|s| s.0 == osid)
                                && e.get::<Dead>().is_none()
                                && (e.contains::<HostileAi>() || e.contains::<HonorDuelist>())
                        });
                    if still_hostile {
                        return Err("Defeat your tournament challenger on the lei-tai arena first!".to_string());
                    }
                }
                self.world_mut().resource_mut::<crate::world_sim::WorldState>().active_duel = None;
                let mut champion = false;
                let mut next_name = String::new();
                {
                    let mut pol = self.world_mut().resource_mut::<SectPoliticsState>();
                    if let Some(b) = pol.tournament.bouts.get_mut((cur_round - 1) as usize) {
                        b.defeated = true;
                    }
                    if cur_round >= 3 {
                        pol.tournament.active = false;
                        pol.tournament.active_opponent_sid = None;
                        pol.tournament.championships_won += 1;
                        pol.merit += 60;
                        let my_peak = pol.peak;
                        if let Some(pk) = pol.peaks.iter_mut().find(|p| p.peak == my_peak) {
                            pk.spirit_vein_share = (pk.spirit_vein_share + 10).min(60);
                            pk.player_favor += 20;
                        }
                        pol.politics_log.push(format!("CHAMPION! Defeated [{opp_name}] to win the 7-Year Grand Sect Tournament (+60 Merit, +3 Spirit Stones, +10% Vein Share)!"));
                        champion = true;
                    } else {
                        pol.tournament.current_round = cur_round + 1;
                        if let Some(nb) = pol.tournament.bouts.get(cur_round as usize) {
                            next_name = nb.opponent_name.clone();
                        }
                    }
                }
                if champion {
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                        w.low_stones += 3;
                    }
                    crate::titles_epithets::award_player_epithet(self.world_mut(), "six_peaks_grand_champion");
                    self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>().push_scene(
                        crate::scene_popups::ScenePopupData {
                            kind: "tournament_victory".to_string(),
                            icon: "sword".to_string(),
                            title: "Six-Peaks Grand Champion!".to_string(),
                            subtitle: "Won the 7-Year Grand Sect Lei-Tai".to_string(),
                            flavor: "Thousands of disciples cup their fists as your blade echoes across the six jade peaks.".to_string(),
                            lines: vec![
                                "Sect Merit: +60".to_string(),
                                "Reward: +3 Low Spirit Stones".to_string(),
                                "Peak Vein Allocation: +10%".to_string(),
                            ],
                            badges: vec!["Grand Champion".to_string(), "3-0 Bracket".to_string()],
                        },
                    );
                    format!("Grand Final victory over [{opp_name}]! Crowned Six-Peaks Grand Champion (+60 Merit, +3 Spirit Stones, +10% Vein Share)!")
                } else {
                    let next_round = cur_round + 1;
                    let next_sid = if !self.in_overworld_map() {
                        let ppos = self.player_pos().unwrap_or_default();
                        crate::duels::spawn_honor_opponent(self.world_mut(), ppos, &fac, next_round, Some(next_round), &next_name)
                            .and_then(|e| self.world().get::<StableId>(e).map(|s| s.0))
                    } else {
                        None
                    };
                    self.world_mut().resource_mut::<SectPoliticsState>().tournament.active_opponent_sid = next_sid;
                    if let Some(sid) = next_sid {
                        self.world_mut().resource_mut::<crate::world_sim::WorldState>().active_duel =
                            Some(crate::duels::ActiveHonorDuel {
                                opponent_id: sid,
                                sect_faction: fac,
                                rung: next_round,
                                tournament_round: Some(next_round),
                                foul_committed: false,
                                duel_pact_idx: None,
                            });
                    }
                    format!("Won Round {cur_round}/3 against [{opp_name}]! Advancing to Round {next_round}/3 vs [{next_name}]!")
                }
            }
        };
        if record_replay {
            self.push_replay(ReplayCommand::SectPolitics(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
