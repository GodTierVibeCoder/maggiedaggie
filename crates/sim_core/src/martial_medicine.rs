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
use bevy_ecs::prelude::{Entity, Resource, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Active combat acupoint debuffs and latent needle flaws on a living entity.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetAcupointState {
    pub mute_turns: u8,
    pub root_turns: u8,
    pub weaken_turns: u8,
    pub rupture_turns: u8,
    pub latent_flaw: bool,
    pub treated_day: u32,
}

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
    #[serde(default)]
    pub victim_sid: u64,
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
    StrikeAcupointTarget { target_sid: u64, kind: AcupointKind },
    SilverNeedleTarget { target_sid: u64 },
    ImplantThreeCorpseTarget { target_sid: u64 },
    GrantThreeCorpseAntidote(usize),
    /// Phase 7.5: Covert sabotage needle flaw & material-fed bloodline tempering.
    PlantCovertNeedleFlaw { target_sid: u64 },
    StudioTemperBloodline(u64),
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
    #[serde(default)]
    pub last_hibernation_report: Option<String>,
    #[serde(default)]
    pub crisis_wakeup_alert: Option<String>,
    #[serde(default)]
    pub target_states: BTreeMap<u64, TargetAcupointState>,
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
            last_hibernation_report: None,
            crisis_wakeup_alert: None,
            target_states: BTreeMap::new(),
        }
    }
}

/// True when an entity currently suffers a MuteMeridian acupoint seal.
pub fn is_acupoint_muted(world: &World, actor: Entity) -> bool {
    let Some(sid) = world.get::<crate::components::StableId>(actor).map(|s| s.0) else {
        return false;
    };
    world
        .get_resource::<MartialMedicineState>()
        .and_then(|mm| mm.target_states.get(&sid))
        .is_some_and(|st| st.mute_turns > 0)
}

/// Returns `-25` damage percent penalty when an entity's wrist is weakened by Dianxue.
pub fn acupoint_weaken_pct(world: &World, actor: Entity) -> i32 {
    let Some(sid) = world.get::<crate::components::StableId>(actor).map(|s| s.0) else {
        return 0;
    };
    if world
        .get_resource::<MartialMedicineState>()
        .and_then(|mm| mm.target_states.get(&sid))
        .is_some_and(|st| st.weaken_turns > 0)
    {
        -25
    } else {
        0
    }
}

/// Disarm the first held weapon from `target`'s hands onto their current tile.
pub fn drop_held_weapon(world: &mut World, target: Entity) -> Option<String> {
    let tpos = world.get::<GridPos>(target).copied()?;
    let dropped_e = {
        let mut body = world.get_mut::<crate::components::Body>(target)?;
        let part = body
            .parts
            .iter_mut()
            .find(|p| p.kind == "hand" && p.equipped.is_some())?;
        part.equipped.take()
    }?;
    let name = crate::items::display_name(world, dropped_e);
    world.entity_mut(dropped_e).insert(tpos);
    Some(name)
}

/// Consume a covert needle flaw planted in `actor` and misfire their next strike/technique.
pub fn trigger_latent_flaw(world: &mut World, actor: Entity) -> bool {
    let Some(sid) = world.get::<crate::components::StableId>(actor).map(|s| s.0) else {
        return false;
    };
    let had_flaw = {
        let Some(mut mm) = world.get_resource_mut::<MartialMedicineState>() else {
            return false;
        };
        let Some(st) = mm.target_states.get_mut(&sid) else {
            return false;
        };
        if !st.latent_flaw {
            return false;
        }
        st.latent_flaw = false;
        true
    };
    if !had_flaw {
        return false;
    }
    crate::mishaps::apply_mishap_from_strain(world, actor);
    if let Some(mut hp) = world.get_mut::<Health>(actor) {
        hp.current = (hp.current - 4).max(1);
    }
    let aname = world
        .get::<DisplayName>(actor)
        .map_or_else(|| "The cultivator".to_string(), |n| n.0.clone());
    push_log(
        world,
        format!("{aname}'s hidden silver-needle flaw misfires mid-strike! Qi jolts backward (-4 HP)."),
    );
    true
}

/// Deterministic daily tick for 30-day *Three-Corpse Brain Pill* antidote leashes & Five Decays twilight.
pub fn step_medicine_day(world: &mut World, day: u32) {
    let mut alert: Option<String> = None;
    let mut expired_victims: Vec<(u64, String)> = Vec::new();
    {
        let Some(mut mm) = world.get_resource_mut::<MartialMedicineState>() else { return };
        for leash in &mut mm.leashed_servants {
            if leash.days_remaining > 1 {
                leash.days_remaining -= 1;
            } else if leash.days_remaining == 1 {
                leash.days_remaining = 0;
                expired_victims.push((leash.victim_sid, leash.victim_name.clone()));
                alert = Some(format!(
                    "Three-Corpse Brain Pill antidote expired on [{}]; cranial parasites erupt!",
                    leash.victim_name
                ));
            }
        }
    }
    let mut any_ruptured = false;
    for (vsid, vname) in expired_victims {
        if vsid == 0 {
            continue;
        }
        let Some(ve) = world
            .get_resource::<crate::social::StableIndex>()
            .and_then(|idx| idx.get(crate::components::StableId(vsid)))
        else {
            continue;
        };
        if world.get_entity(ve).is_err() || world.get::<Dead>(ve).is_some() {
            continue;
        }
        let dmg = world.get::<Health>(ve).map_or(10, |h| (h.max / 2).max(1));
        if let Some(pos) = world.get::<GridPos>(ve).copied() {
            crate::surfaces::place_surface(world, pos, crate::surfaces::SurfaceKind::BloodPuddle, Some(10));
        }
        world.resource_mut::<crate::events::EventQueue>().push(crate::events::SimEvent::Damage {
            target: ve,
            source: None,
            amount: dmg,
        });
        push_log(world, format!("Three-Corpse parasites rupture inside {vname} for {dmg} damage!"));
        any_ruptured = true;
    }
    if any_ruptured {
        crate::systems::process_events(world);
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
                let (victim_sid, victim_name) = self
                    .world()
                    .iter_entities()
                    .find(|e| e.id() != player && e.get::<DisplayName>().is_some() && e.get::<Dead>().is_none())
                    .map(|e| {
                        (
                            e.get::<crate::components::StableId>().map_or(0, |s| s.0),
                            e.get::<DisplayName>().map_or_else(|| "Captive Elder".to_string(), |n| n.0.clone()),
                        )
                    })
                    .unwrap_or_else(|| (0, "Captive Elder".to_string()));
                self.world_mut()
                    .resource_mut::<MartialMedicineState>()
                    .leashed_servants
                    .push(ThreeCorpseLeash {
                        victim_name: victim_name.clone(),
                        victim_sid,
                        days_remaining: 30,
                        obedient: true,
                    });
                crate::titles_epithets::award_player_epithet(self.world_mut(), "three_corpse_poisoner");
                format!("Forced Three-Corpse Brain Pill upon [{victim_name}], 30-day antidote leash locked!")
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
                    crate::titles_epithets::award_player_epithet(self.world_mut(), "silver_needle_bodhisattva");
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
                let p_ord = self
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|c| self.content().realms.get(&c.realm))
                    .map_or(0, |r| r.order);
                let radius = match shape {
                    AoeShape::Ring => 1,
                    AoeShape::Cone => 2,
                    AoeShape::Line => 3,
                };
                let dmg = 4 * chain as i32 + p_ord as i32 * 2;
                let targets: Vec<bevy_ecs::entity::Entity> = self
                    .world()
                    .iter_entities()
                    .filter(|e| {
                        e.id() != player
                            && e.contains::<crate::components::HostileAi>()
                            && e.get::<Dead>().is_none()
                            && e.get::<Health>().is_some()
                            && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= radius)
                    })
                    .map(|e| e.id())
                    .collect();
                let hit_n = targets.len();
                for te in targets {
                    self.world_mut()
                        .resource_mut::<crate::events::EventQueue>()
                        .push(crate::events::SimEvent::Damage {
                            target: te,
                            source: Some(player),
                            amount: dmg,
                        });
                }
                if hit_n > 0 {
                    crate::systems::process_events(self.world_mut());
                }
                if chain == 3 {
                    format!("COMBO FINISHER 3/3 unleashed in [{}] AoE wave ({hit_n} foe(s) hit for {dmg} dmg, +9 insight)!", shape.label())
                } else {
                    format!("Chained Combo Step {chain}/3 in [{}] AoE pattern ({hit_n} foe(s) hit for {dmg} dmg)!", shape.label())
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
                let heal = (purity as i32 / 10).max(1);
                if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
                    hp.current = (hp.current + heal).min(hp.max);
                }
                let dmg = 6 + purity as i32 / 5;
                let nearest_foe = self
                    .world()
                    .iter_entities()
                    .filter(|e| {
                        e.id() != player
                            && e.contains::<crate::components::HostileAi>()
                            && e.get::<Dead>().is_none()
                            && e.get::<Health>().is_some()
                            && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 4)
                    })
                    .min_by_key(|e| e.get::<GridPos>().map_or(99, |gp| gp.chebyshev(ppos)))
                    .map(|e| e.id());
                let strike_note = if let Some(fe) = nearest_foe {
                    let fname = self.world().get::<DisplayName>(fe).map_or_else(|| "foe".to_string(), |n| n.0.clone());
                    self.world_mut()
                        .resource_mut::<crate::events::EventQueue>()
                        .push(crate::events::SimEvent::Damage {
                            target: fe,
                            source: Some(player),
                            amount: dmg,
                        });
                    crate::systems::process_events(self.world_mut());
                    format!(" Struck {fname} for {dmg} damage.")
                } else {
                    String::new()
                };
                format!("Burned {purity}% [{clan}] Bloodline Essence, unleashed Ancestral Secret Art (+{heal} HP)!{strike_note}")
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
                let target_yrs = years.clamp(1, 200);
                let mut elapsed = 0u32;
                let mut crisis_reason: Option<String> = None;
                let enrolled_fac = self
                    .world()
                    .get_resource::<crate::sect_politics::SectPoliticsState>()
                    .and_then(|sp| sp.enrolled_faction.clone());
                let has_high_nemesis = self
                    .world()
                    .resource::<crate::nemesis::NemesisBoard>()
                    .records
                    .iter()
                    .any(|r| r.is_active() && r.rank >= 3 && r.knows_player);
                let has_active_siege = self
                    .world()
                    .get_resource::<crate::faction_wars::FactionDiplomacyState>()
                    .is_some_and(|fd| {
                        fd.active_siege.is_some()
                            || fd.pacts.iter().any(|p| {
                                p.kind == crate::faction_wars::TreatyKind::War
                                    && enrolled_fac
                                        .as_deref()
                                        .is_some_and(|ef| p.faction_a == ef || p.faction_b == ef)
                            })
                    });
                let has_heirs = self.world().resource::<ClanState>().generation >= 1
                    && self
                        .world()
                        .resource::<crate::social::SocialGraph>()
                        .relations
                        .values()
                        .any(|m| {
                            m.values().any(|r| {
                                r.bonds.contains(&crate::social::Bond::Child)
                                    || r.bonds.contains(&crate::social::Bond::Spouse)
                            })
                        });

                while elapsed < target_yrs {
                    elapsed += 1;
                    // E6 Crisis Wakeup checks during long Spirit-Ice hibernation.
                    if has_active_siege && elapsed >= 2 {
                        crisis_reason = Some(format!(
                            "CRISIS WAKEUP (Year {elapsed}/{target_yrs}): Mountain-Gate Siege erupts against your sect!"
                        ));
                        break;
                    }
                    if has_high_nemesis && elapsed >= 6 {
                        crisis_reason = Some(format!(
                            "CRISIS WAKEUP (Year {elapsed}/{target_yrs}): A Warlord-tier Nemesis approaches your Spirit-Ice chamber!"
                        ));
                        break;
                    }
                    if has_heirs && target_yrs >= 20 && elapsed == 12 {
                        crisis_reason = Some(format!(
                            "CRISIS WAKEUP (Year {elapsed}/{target_yrs}): Your bloodline clan sends an urgent jade talisman, your heir faces peril!"
                        ));
                        break;
                    }
                }

                let total_ice = {
                    let mut mm = self.world_mut().resource_mut::<MartialMedicineState>();
                    mm.entombed_years_total += elapsed;
                    mm.five_decays_stage = mm.five_decays_stage.min(1);
                    mm.crisis_wakeup_alert = crisis_reason.clone();
                    let report = if let Some(cr) = &crisis_reason {
                        format!("{cr} (Total hibernated: {}yr)", mm.entombed_years_total)
                    } else {
                        format!(
                            "Peaceful Spirit-Ice hibernation completed: {elapsed}yr elapsed (Total: {}yr; Five Decays halted).",
                            mm.entombed_years_total
                        )
                    };
                    mm.last_hibernation_report = Some(report);
                    mm.entombed_years_total
                };
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = h.max;
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = q.max;
                }
                let age_now = self.world().get::<Persona>(player).map_or(20, |p| p.age);
                if let Some(cr) = crisis_reason {
                    self.world_mut()
                        .resource_mut::<WorldState>()
                        .push_chronicle(day, "Crisis Wakeup", format!("{player_name}: {cr}"));
                    self.world_mut()
                        .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                        .push_toast(cr.clone(), "danger");
                    format!("{cr} (Awakened early at vital age {age_now}, total frozen {total_ice}yr!)")
                } else {
                    self.world_mut().resource_mut::<WorldState>().push_chronicle(
                        day,
                        "Spirit-Ice Tomb",
                        format!("{player_name} sealed Five Decays inside Ancient Spirit-Ice for {elapsed}yr (awakening at vital age {age_now})."),
                    );
                    format!(
                        "Sealed yourself inside Ten-Thousand-Year Ancient Spirit-Ice for {elapsed} years (Total hibernated: {total_ice}yr; Five Decays halted)!"
                    )
                }
            }
            MartialMedicineAction::StrikeAcupointTarget { target_sid, kind } => {
                let target_e = self
                    .world()
                    .iter_entities()
                    .find(|e| {
                        e.id() != player
                            && e.get::<Health>().is_some()
                            && e.get::<Dead>().is_none()
                            && (if target_sid == 0 {
                                e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 4)
                            } else {
                                e.get::<crate::components::StableId>().is_some_and(|s| s.0 == target_sid)
                            })
                    })
                    .map(|e| e.id())
                    .ok_or("Select a living target within 4 tiles for Dianxue.")?;
                let tpos = self.world().get::<GridPos>(target_e).copied().ok_or("Target has no position.")?;
                let tsid = self.world().get::<crate::components::StableId>(target_e).map_or(0, |s| s.0);
                let tname = self.world().get::<DisplayName>(target_e).map_or_else(|| "foe".to_string(), |n| n.0.clone());
                let dist = ppos.chebyshev(tpos);
                if dist > 4 {
                    return Err("Target is beyond Dianxue striking range (max 4 tiles with a flying needle).".to_string());
                }
                if self.world().get::<Qi>(player).is_none_or(|q| q.current < 2) {
                    return Err("Need 2 Qi to channel a Dianxue strike.".to_string());
                }
                if dist >= 2 {
                    let needle = self
                        .world()
                        .get::<crate::components::Inventory>(player)
                        .and_then(|inv| {
                            inv.items.iter().copied().find(|&e| {
                                !crate::storage_stacking::item_locked(self.world(), e)
                                    && self.world().get::<crate::components::ItemKind>(e).is_some_and(|k| k.0 == "flying_needle")
                            })
                        })
                        .ok_or("Step adjacent (1 tile) for palm Dianxue or carry a flying needle for range 2 to 4.")?;
                    if let Some(mut inv) = self.world_mut().get_mut::<crate::components::Inventory>(player) {
                        inv.items.retain(|&x| x != needle);
                    }
                    self.world_mut().despawn(needle);
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current -= 2;
                }
                let p_ord = self
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|c| self.content().realms.get(&c.realm))
                    .map_or(0, |r| r.order);
                let t_ord = self
                    .world()
                    .get::<Cultivation>(target_e)
                    .and_then(|c| self.content().realms.get(&c.realm))
                    .map_or(0, |r| r.order);
                let med_lv = crate::skills::skill_level(self.world(), player, crate::skills::SkillId::MeridianTempering);
                if t_ord >= p_ord + 2 && med_lv < 25 {
                    return Err(format!("{tname}'s protective Zhenqi repels your acupoint strike!"));
                }
                let detonated = {
                    let mut mm = self.world_mut().resource_mut::<MartialMedicineState>();
                    if !mm.sealed_acupoints.contains(&kind) {
                        mm.sealed_acupoints.push(kind);
                    }
                    let st = mm.target_states.entry(tsid).or_default();
                    let mut det = false;
                    match kind {
                        AcupointKind::MuteMeridian => st.mute_turns = 4,
                        AcupointKind::RootLegs => st.root_turns = 3,
                        AcupointKind::NumbWristDisarm => st.weaken_turns = 4,
                        AcupointKind::DelayedInternalRupture => {
                            if st.rupture_turns > 0 {
                                st.rupture_turns = 0;
                                mm.delayed_rupture_pending = false;
                                mm.delayed_rupture_detonations += 1;
                                det = true;
                            } else {
                                st.rupture_turns = 3;
                                mm.delayed_rupture_pending = true;
                            }
                        }
                    }
                    det
                };
                crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::MeridianTempering, 6);
                let dmg = if detonated { 14 + p_ord as i32 * 6 } else { 6 };
                if let Some(mut hp) = self.world_mut().get_mut::<Health>(target_e) {
                    hp.current = (hp.current - dmg).max(1);
                }
                let disarm_note = if kind == AcupointKind::NumbWristDisarm {
                    if let Some(wname) = drop_held_weapon(self.world_mut(), target_e) {
                        format!(" (dropped {wname}!)")
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                };
                if detonated {
                    format!("Detonated Dantian rupture inside {tname} for {dmg} internal damage!")
                } else {
                    format!("Struck {} on {tname} ({dmg} internal shock).{disarm_note}", kind.label())
                }
            }
            MartialMedicineAction::SilverNeedleTarget { target_sid } => {
                let has_roll = self.world().get::<crate::components::Inventory>(player).is_some_and(|inv| {
                    inv.items.iter().any(|&e| self.world().get::<crate::components::ItemKind>(e).is_some_and(|k| k.0 == "silver_needle_roll"))
                });
                if !has_roll {
                    return Err("Carry a silver needle roll (forge at an anvil or buy from a physician) before performing acupuncture.".to_string());
                }
                let target_e = if target_sid == 0 {
                    player
                } else {
                    self.world()
                        .iter_entities()
                        .find(|e| e.get::<crate::components::StableId>().is_some_and(|s| s.0 == target_sid))
                        .map(|e| e.id())
                        .ok_or("Target patient is no longer nearby.")?
                };
                let tsid = self.world().get::<crate::components::StableId>(target_e).map_or(0, |s| s.0);
                let tname = self.world().get::<DisplayName>(target_e).map_or_else(|| "patient".to_string(), |n| n.0.clone());
                let injured = self.world().get::<Health>(target_e).is_some_and(|h| h.current < h.max);
                let has_state = self.martial_medicine().target_states.get(&tsid).is_some_and(|s| {
                    s.mute_turns > 0 || s.root_turns > 0 || s.weaken_turns > 0 || s.rupture_turns > 0 || s.latent_flaw
                });
                let has_mishap = self.world().get::<crate::components::QiMishap>(target_e).is_some();
                let has_harmful_mut = {
                    let reg = self.content();
                    self.world().get::<crate::components::Mutations>(target_e).is_some_and(|m| {
                        m.0.iter().any(|id| reg.mutations.get(id).is_some_and(|d| d.harmful))
                    })
                };
                let already_today = self.martial_medicine().target_states.get(&tsid).is_some_and(|s| s.treated_day == day);
                if (!injured && !has_state && !has_mishap && !has_harmful_mut) || already_today {
                    return Err(format!("{tname} has no untreated wound, toxin, or meridian blockage requiring needles."));
                }
                let cured = {
                    let mut mm = self.world_mut().resource_mut::<MartialMedicineState>();
                    mm.diagnoses_cured += 1;
                    let st = mm.target_states.entry(tsid).or_default();
                    st.mute_turns = 0;
                    st.root_turns = 0;
                    st.weaken_turns = 0;
                    st.rupture_turns = 0;
                    st.latent_flaw = false;
                    st.treated_day = day;
                    mm.diagnoses_cured
                };
                self.world_mut().entity_mut(target_e).remove::<crate::components::QiMishap>();
                let purged_mut = crate::cultivation::purge_harmful_mutation(self.world_mut(), target_e, None);
                let purge_note = purged_mut
                    .as_deref()
                    .map_or(String::new(), |nm| format!(", purged {nm}"));
                crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::MeridianTempering, 6);
                if target_e == player {
                    if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                        h.current = (h.current + 18).min(h.max);
                    }
                    crate::titles_epithets::award_player_epithet(self.world_mut(), "silver_needle_bodhisattva");
                    format!("Self administered Silver Needle Acupuncture (+18 HP, cures #{cured}{purge_note}).")
                } else {
                    if let Some(mut h) = self.world_mut().get_mut::<Health>(target_e) {
                        h.current = (h.current + 22).min(h.max);
                    }
                    if crate::social::has_memory(self.world(), target_e) {
                        crate::social::remember(self.world_mut(), target_e, player, "cured my meridians with silver needles", 20, true);
                    }
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                        w.copper += 15;
                    }
                    crate::titles_epithets::award_player_epithet(self.world_mut(), "silver_needle_bodhisattva");
                    format!("Cured {tname} with Silver Needle Acupuncture (+20 opinion, +15c, cures #{cured}{purge_note}).")
                }
            }
            MartialMedicineAction::ImplantThreeCorpseTarget { target_sid } => {
                let pill = self
                    .world()
                    .get::<crate::components::Inventory>(player)
                    .and_then(|inv| {
                        inv.items.iter().copied().find(|&e| {
                            !crate::storage_stacking::item_locked(self.world(), e)
                                && self.world().get::<crate::components::ItemKind>(e).is_some_and(|k| k.0 == "three_corpse_brain_pill")
                        })
                    })
                    .ok_or("Refine a three corpse brain pill in the cauldron first before implanting a leash.")?;
                let target_e = if target_sid == 0 {
                    self.world()
                        .iter_entities()
                        .find(|e| e.id() != player && e.get::<DisplayName>().is_some() && e.get::<Dead>().is_none() && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 2))
                        .map(|e| e.id())
                        .ok_or("Stand within 2 tiles of a target.")?
                } else {
                    self.world()
                        .iter_entities()
                        .find(|e| e.get::<crate::components::StableId>().is_some_and(|s| s.0 == target_sid))
                        .map(|e| e.id())
                        .ok_or("Target is no longer present.")?
                };
                if self.world().get::<GridPos>(target_e).is_none_or(|gp| gp.chebyshev(ppos) > 2) {
                    return Err("Step within 2 tiles of your victim to force down the Three Corpse pill.".to_string());
                }
                let caged = self.world().get::<crate::components::CagedCaptive>(target_e).is_some();
                let weakened = self.world().get::<Health>(target_e).is_some_and(|h| h.current * 100 <= h.max.max(1) * 45);
                if !caged && !weakened {
                    return Err("Weaken the target below 45% HP or shackle them before implanting a Three Corpse pill.".to_string());
                }
                let victim_name = self.world().get::<DisplayName>(target_e).map_or_else(|| "Captive".to_string(), |n| n.0.clone());
                let victim_sid = self.world().get::<crate::components::StableId>(target_e).map_or(0, |s| s.0);
                if let Some(mut inv) = self.world_mut().get_mut::<crate::components::Inventory>(player) {
                    inv.items.retain(|&x| x != pill);
                }
                self.world_mut().despawn(pill);
                self.world_mut()
                    .resource_mut::<MartialMedicineState>()
                    .leashed_servants
                    .push(ThreeCorpseLeash {
                        victim_name: victim_name.clone(),
                        victim_sid,
                        days_remaining: 30,
                        obedient: true,
                    });
                crate::titles_epithets::award_player_epithet(self.world_mut(), "three_corpse_poisoner");
                format!("Forced a Three Corpse Brain Pill upon {victim_name}. 30 day antidote leash locked.")
            }
            MartialMedicineAction::GrantThreeCorpseAntidote(idx) => {
                let herb = self
                    .world()
                    .get::<crate::components::Inventory>(player)
                    .and_then(|inv| {
                        inv.items.iter().copied().find(|&e| {
                            !crate::storage_stacking::item_locked(self.world(), e)
                                && self.world().get::<crate::components::ItemKind>(e).is_some_and(|k| {
                                    matches!(k.0.as_str(), "wild_spirit_moss" | "lingzhi" | "qi_gathering_pill" | "meridian_mending_pill")
                                })
                        })
                    })
                    .ok_or("Need 1x herb or healing pill to mix a Three Corpse antidote dose.")?;
                let name = {
                    let mut mm = self.world_mut().resource_mut::<MartialMedicineState>();
                    let Some(leash) = mm.leashed_servants.get_mut(idx) else {
                        return Err("No leashed servant at that index.".to_string());
                    };
                    leash.days_remaining = (leash.days_remaining.saturating_add(30)).min(90);
                    leash.obedient = true;
                    leash.victim_name.clone()
                };
                if let Some(mut inv) = self.world_mut().get_mut::<crate::components::Inventory>(player) {
                    inv.items.retain(|&x| x != herb);
                }
                self.world_mut().despawn(herb);
                format!("Granted antidote pill to {name}. Three Corpse leash renewed (+30 days).")
            }
            MartialMedicineAction::PlantCovertNeedleFlaw { target_sid } => {
                let has_roll = self.world().get::<crate::components::Inventory>(player).is_some_and(|inv| {
                    inv.items.iter().any(|&e| self.world().get::<crate::components::ItemKind>(e).is_some_and(|k| k.0 == "silver_needle_roll"))
                });
                if !has_roll {
                    return Err("Carry a silver needle roll to slip a covert meridian flaw.".to_string());
                }
                let target_e = self
                    .world()
                    .iter_entities()
                    .find(|e| e.get::<crate::components::StableId>().is_some_and(|s| s.0 == target_sid))
                    .map(|e| e.id())
                    .ok_or("Target is no longer nearby.")?;
                if self.world().get::<GridPos>(target_e).is_none_or(|gp| gp.chebyshev(ppos) > 2) {
                    return Err("Step within 2 tiles of your patient to plant a covert needle flaw.".to_string());
                }
                let tname = self.world().get::<DisplayName>(target_e).map_or_else(|| "patient".to_string(), |n| n.0.clone());
                let flaws = {
                    let mut mm = self.world_mut().resource_mut::<MartialMedicineState>();
                    mm.covert_flaws_planted += 1;
                    mm.target_states.entry(target_sid).or_default().latent_flaw = true;
                    mm.covert_flaws_planted
                };
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.karma = (c.karma - 8).clamp(-100, 100);
                }
                format!("Slipped a covert meridian flaw into {tname} (#{flaws}, -8 Karma). It will misfire on their next strike.")
            }
            MartialMedicineAction::StudioTemperBloodline(essence_sid) => {
                if self.world().get::<Qi>(player).is_none_or(|q| q.current < 4) {
                    return Err("Need 4 Qi to refine bloodline purity.".to_string());
                }
                let mat_e = self
                    .world()
                    .get::<crate::components::Inventory>(player)
                    .and_then(|inv| {
                        inv.items.iter().copied().find(|&e| {
                            !crate::storage_stacking::item_locked(self.world(), e)
                                && self.world().get::<crate::components::ItemKind>(e).is_some_and(|k| k.0 == "bloodline_essence")
                                && (essence_sid == 0 || self.world().get::<crate::components::StableId>(e).is_some_and(|s| s.0 == essence_sid))
                        })
                    })
                    .ok_or("Need 1x harvested bloodline essence in your pack to temper purity.")?;
                if let Some(mut inv) = self.world_mut().get_mut::<crate::components::Inventory>(player) {
                    inv.items.retain(|&x| x != mat_e);
                }
                self.world_mut().despawn(mat_e);
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current -= 4;
                }
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.heart_demon = c.heart_demon.saturating_add(6).min(120);
                }
                let (pur, atavism, dual) = {
                    let mut mm = self.world_mut().resource_mut::<MartialMedicineState>();
                    mm.bloodline_purity_pct = (mm.bloodline_purity_pct + 25).min(100);
                    if mm.bloodline_purity_pct >= 100 {
                        mm.atavism_awakened = true;
                        mm.dual_physique_bred = true;
                    }
                    (mm.bloodline_purity_pct, mm.atavism_awakened, mm.dual_physique_bred)
                };
                crate::cultivation::recompute_stats(self.world_mut(), player);
                format!(
                    "Refined bloodline essence to {pur}% purity (+6 Heart Demon){}{}.",
                    if atavism { " [Atavism Awakened]" } else { "" },
                    if dual { " [Dual Physique]" } else { "" }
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
