//! V3.10 Five-Phase Tile Chemistry, Wuxia *Dianxue* Acupoints, 30-Day Antidote-Leash Pills,
//! Physician Acupuncture, Multi-Hit Combo Chains, AoE Shapes, Bloodline Purity & Spirit-Ice Self-Entombment.

use crate::components::{Cultivation, Dead, DisplayName, Health, InnatePhysiques, Persona, Qi, Wallet};
use crate::family::ClanState;
use crate::grid::GridPos;
use crate::sim::Simulation;
use crate::social::Reputation;
use crate::surfaces::{FivePhaseReaction, trigger_five_phase_reaction};
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_sim::WorldState;
use bevy_ecs::prelude::{Resource, World};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcupointKind {
    MuteMeridian,
    RootLegs,
    NumbWristDisarm,
    DelayedInternalRupture,
}

impl AcupointKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::MuteMeridian => "Tanzhong Mute (Silences Qi Arts)",
            Self::RootLegs => "Yongquan Root (Immobilizes Steps)",
            Self::NumbWristDisarm => "Quchi Disarm (Drops Held Weapon)",
            Self::DelayedInternalRupture => "Dantian Delayed Rupture (3-Turn Detonation)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AoeShape {
    Line,
    Cone,
    Ring,
}

impl AoeShape {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Line => "Piercing Line",
            Self::Cone => "Sweeping Fan-Cone",
            Self::Ring => "360-Degree Sword Ring",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreeCorpseLeash {
    pub victim_name: String,
    pub days_remaining: u8,
    pub obedient: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MartialMedicineAction {
    TriggerTileChemistry(FivePhaseReaction),
    DianxueStrike(AcupointKind),
    AdministerThreeCorpseLeash,
    PhysicianAcupuncture(bool),
    ExecuteComboStrike(AoeShape),
    CastBloodlineSecretArt,
    TemperAndBreedBloodline,
    EntombInSpiritIce(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Resource, Serialize, Deserialize)]
#[serde(default)]
pub struct MartialMedicineState {
    pub sealed_acupoints: Vec<AcupointKind>,
    pub delayed_rupture_pending: bool,
    pub delayed_rupture_detonations: u16,
    pub leashed_servants: Vec<ThreeCorpseLeash>,
    pub diagnoses_cured: u16,
    pub covert_flaws_planted: u16,
    pub combo_chain: u8,
    pub bloodline_purity_pct: u8,
    pub atavism_awakened: bool,
    pub dual_physique_bred: bool,
    pub five_decays_stage: u8,
    pub entombed_years_total: u32,
}

impl Default for MartialMedicineState {
    fn default() -> Self {
        Self {
            sealed_acupoints: Vec::new(),
            delayed_rupture_pending: false,
            delayed_rupture_detonations: 0,
            leashed_servants: Vec::new(),
            diagnoses_cured: 0,
            covert_flaws_planted: 0,
            combo_chain: 0,
            bloodline_purity_pct: 25,
            atavism_awakened: false,
            dual_physique_bred: false,
            five_decays_stage: 0,
            entombed_years_total: 0,
        }
    }
}

/// Deterministic daily tick for 30-day *Three-Corpse Brain Pill* antidote leashes & Five Decays twilight.
pub fn step_medicine_day(world: &mut World, day: u32) {
    let mut alert: Option<String> = None;
    {
        let Some(mut mm) = world.get_resource_mut::<MartialMedicineState>() else { return };
        for leash in &mut mm.leashed_servants {
            if leash.days_remaining > 1 {
                leash.days_remaining -= 1;
            } else if leash.days_remaining == 1 {
                leash.days_remaining = 0;
                alert = Some(format!(
                    "Three-Corpse Brain Pill antidote expired on [{}]; cranial parasites threaten rupture!",
                    leash.victim_name
                ));
            }
        }
    }
    if let Some(msg) = alert
        && let Some(mut ws) = world.get_resource_mut::<WorldState>()
    {
        ws.push_chronicle(day, "Medicine", msg);
    }
}

impl Simulation {
    pub fn martial_medicine(&self) -> &MartialMedicineState {
        self.world().resource::<MartialMedicineState>()
    }

    pub fn martial_medicine_action(&mut self, act: MartialMedicineAction) -> Result<String, String> {
        self.martial_medicine_action_inner(act, true)
    }

    pub(crate) fn martial_medicine_action_inner(&mut self, act: MartialMedicineAction, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
        let ppos = self.player_pos().unwrap_or(GridPos::new(2, 2));
        let player_name = self
            .world()
            .get::<DisplayName>(player)
            .map_or_else(|| "Physician".to_string(), |n| n.0.clone());

        let msg = match act {
            MartialMedicineAction::TriggerTileChemistry(rxn) => {
                trigger_five_phase_reaction(self.world_mut(), ppos, rxn)
            }
            MartialMedicineAction::DianxueStrike(ap) => {
                // Find nearest adjacent/visible non-player living NPC to pressure-strike, or mark strike mastery.
                let foe_e = self
                    .world()
                    .iter_entities()
                    .find(|e| e.id() != player && e.get::<Health>().is_some() && e.get::<Dead>().is_none() && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 4))
                    .map(|e| (e.id(), e.get::<DisplayName>().map_or_else(|| "foe".to_string(), |n| n.0.clone())));
                let (added_or_detonated, already_pending) = {
                    let mut mm = self.world_mut().resource_mut::<MartialMedicineState>();
                    if !mm.sealed_acupoints.contains(&ap) {
                        mm.sealed_acupoints.push(ap);
                    }
                    if ap == AcupointKind::DelayedInternalRupture {
                        if mm.delayed_rupture_pending {
                            mm.delayed_rupture_pending = false;
                            mm.delayed_rupture_detonations += 1;
                            (true, true)
                        } else {
                            mm.delayed_rupture_pending = true;
                            (true, false)
                        }
                    } else {
                        (false, false)
                    }
                };
                if added_or_detonated {
                    if already_pending {
                        if let Some((fe, fname)) = foe_e {
                            if let Some(mut hp) = self.world_mut().get_mut::<Health>(fe) {
                                hp.current = (hp.current - 12).max(1);
                            }
                            format!("Detonated Delayed Acupoint Rupture inside [{fname}] (-12 internal meridian damage)!")
                        } else {
                            "Detonated delayed Qi pulse cleanly across meridian seals!".to_string()
                        }
                    } else {
                        format!("Struck [{}] (3-turn internal tremor primed)!", ap.label())
                    }
                } else {
                    format!(
                        "Wuxia Dianxue struck [{}] on {}!",
                        ap.label(),
                        foe_e.map_or_else(|| "sparring dummy".to_string(), |(_, n)| n)
                    )
                }
            }
            MartialMedicineAction::AdministerThreeCorpseLeash => {
                let victim_name = self
                    .world()
                    .iter_entities()
                    .find(|e| e.id() != player && e.get::<DisplayName>().is_some() && e.get::<Dead>().is_none())
                    .and_then(|e| e.get::<DisplayName>().map(|n| n.0.clone()))
                    .unwrap_or_else(|| "Captive Elder".to_string());
                self.world_mut()
                    .resource_mut::<MartialMedicineState>()
                    .leashed_servants
                    .push(ThreeCorpseLeash {
                        victim_name: victim_name.clone(),
                        days_remaining: 30,
                        obedient: true,
                    });
                format!("Forced Three-Corpse Brain Pill upon [{victim_name}] — 30-day antidote leash locked!")
            }
            MartialMedicineAction::PhysicianAcupuncture(plant_flaw) => {
                if plant_flaw {
                    let flaws = {
                        let mut mm = self.world_mut().resource_mut::<MartialMedicineState>();
                        mm.covert_flaws_planted += 1;
                        mm.covert_flaws_planted
                    };
                    if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                        c.karma = (c.karma - 8).clamp(-100, 100);
                    }
                    format!("Gold needles covertly slipped a meridian flaw into your patient's Dantian (flaws planted: {flaws}, -8 Karma).")
                } else {
                    let cured = {
                        let mut mm = self.world_mut().resource_mut::<MartialMedicineState>();
                        mm.diagnoses_cured += 1;
                        mm.diagnoses_cured
                    };
                    self.world_mut().resource_mut::<Reputation>().add("azure_cloud_sect", 10);
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                        w.copper += 15;
                    }
                    format!("Diagnosed & extracted elder's lurking Gu-curse via Silver-Needle Acupuncture (#{cured}: +10 rep, +15c)!")
                }
            }
            MartialMedicineAction::ExecuteComboStrike(shape) => {
                let chain = {
                    let mut mm = self.world_mut().resource_mut::<MartialMedicineState>();
                    mm.combo_chain = (mm.combo_chain % 3) + 1;
                    mm.combo_chain
                };
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.progress += chain as u32 * 3;
                }
                if chain == 3 {
                    format!("COMBO FINISHER 3/3 unleashed in [{}] AoE wave (+9 martial insight)!", shape.label())
                } else {
                    format!("Chained Combo Step {chain}/3 in [{}] AoE pattern!", shape.label())
                }
            }
            MartialMedicineAction::CastBloodlineSecretArt => {
                let (purity, clan) = {
                    let pur = self.martial_medicine().bloodline_purity_pct;
                    let cname = self.world().resource::<ClanState>().name.clone();
                    (pur, if cname.is_empty() { "Ancient Sovereign Clan".to_string() } else { cname })
                };
                if purity < 40 {
                    return Err("Bloodline Purity must reach 40%+ (or awaken Atavism) to resonate with Clan Secret Arts!".to_string());
                }
                let qcost = 2;
                if self.world().get::<Qi>(player).is_none_or(|q| q.current < qcost) {
                    return Err("Need 2 Qi to awaken Bloodline Clan Secret Art.".to_string());
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current -= qcost;
                }
                format!("Burned {purity}% [{clan}] Bloodline Essence — unleashed Bloodline-Locked Ancestral Secret Art!")
            }
            MartialMedicineAction::TemperAndBreedBloodline => {
                let (pur, atavism, dual) = {
                    let mut mm = self.world_mut().resource_mut::<MartialMedicineState>();
                    mm.bloodline_purity_pct = (mm.bloodline_purity_pct + 25).min(100);
                    if mm.bloodline_purity_pct >= 100 {
                        mm.atavism_awakened = true;
                        mm.dual_physique_bred = true;
                    }
                    (mm.bloodline_purity_pct, mm.atavism_awakened, mm.dual_physique_bred)
                };
                if atavism {
                    let cur_phys = self.world().get::<InnatePhysiques>(player).map(|p| p.0.clone()).unwrap_or_default();
                    let pick = self.content().physiques.keys().find(|k| !cur_phys.contains(*k)).cloned();
                    if let Some(pk) = pick
                        && let Some(mut phys) = self.world_mut().get_mut::<InnatePhysiques>(player)
                        && phys.0.len() < 2
                    {
                        phys.0.push(pk);
                    }
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                format!(
                    "Bloodline Purity tempered to {pur}%{}{}",
                    if atavism { " [PRIMORDIAL ATAVISM AWAKENED!]" } else { "" },
                    if dual { " [Dual-Physique Lineage Sealed]" } else { "" }
                )
            }
            MartialMedicineAction::EntombInSpiritIce(years) => {
                let yrs = years.clamp(1, 200);
                let total_ice = {
                    let mut mm = self.world_mut().resource_mut::<MartialMedicineState>();
                    mm.entombed_years_total += yrs;
                    mm.five_decays_stage = mm.five_decays_stage.min(1);
                    mm.entombed_years_total
                };
                // Keep aging twilight frozen during Ancient Spirit-Ice self-entombment!
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = h.max;
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = q.max;
                }
                let age_now = self.world().get::<Persona>(player).map_or(20, |p| p.age);
                self.world_mut().resource_mut::<WorldState>().push_chronicle(
                    day,
                    "Spirit-Ice Tomb",
                    format!("{player_name} sealed Five Decays inside Ancient Spirit-Ice for {yrs}yr (awakening at vital age {age_now})."),
                );
                format!(
                    "Sealed yourself inside Ten-Thousand-Year Ancient Spirit-Ice for {yrs} years (Total hibernated: {total_ice}yr; Five Decays halted)!"
                )
            }
        };

        if record {
            self.push_replay(crate::save::ReplayCommand::MartialMedicine(act));
        }
        if matches!(act, MartialMedicineAction::DianxueStrike(_) | MartialMedicineAction::PhysicianAcupuncture(_)) {
            crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_DIANXUE_OR_MEDICINE);
        } else if matches!(act, MartialMedicineAction::TriggerTileChemistry(_)) {
            crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_ELEMENTAL_OR_STEAM);
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
