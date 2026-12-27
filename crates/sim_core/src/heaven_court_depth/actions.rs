//! `Simulation` entry points for `HeavenCourtAction` dispatch and readiness queries.

use crate::components::*;
use crate::diyu_celestial::CelestialDiyuState;
use crate::dungeon::Dungeon;
use crate::family::ClanState;
use crate::fov::TileSet;
use crate::grid::{GridPos, Tile, TileMap};
use crate::immortal::{ImmortalState, PlaneSnapshot};
use crate::save::{EntitySave, ReplayCommand, save_entity};
use crate::sim::{ActiveBiome, Simulation, ZoneName};
use crate::surfaces::SurfaceMap;
use crate::systems::{GameTime, PlayerVision, TICKS_PER_DAY, push_log};
use crate::world_sim::{BackgroundNpc, ChronicleEntry, SiteSnapshot, WorldState};
use bevy_ecs::prelude::*;
use std::collections::BTreeSet;
use super::*;

impl Simulation {
    pub fn heaven_depth(&self) -> &HeavenCourtDepthState {
        self.world().resource::<HeavenCourtDepthState>()
    }

    /// True when an active Clan Bloodline Trial's guardian has been defeated and it can be claimed.
    pub fn is_clan_trial_ready_to_complete(&self) -> bool {
        let Some(tr) = self.heaven_depth().active_clan_trial.as_ref().filter(|t| !t.completed) else {
            return false;
        };
        match tr.guardian_sid {
            None => true,
            Some(sid) => !self
                .world()
                .iter_entities()
                .any(|e| e.get::<StableId>().is_some_and(|s| s.0 == sid) && e.get::<Dead>().is_none()),
        }
    }

    /// True when Stage 2 of the Celestial Exam's Examiner Guard has been defeated and can be claimed.
    pub fn is_exam_duel_ready_to_complete(&self) -> bool {
        let hd = self.heaven_depth();
        if hd.exam_stage != 2 {
            return false;
        }
        match hd.exam_duel_sid {
            None => true,
            Some(sid) => !self
                .world()
                .iter_entities()
                .any(|e| e.get::<StableId>().is_some_and(|s| s.0 == sid) && e.get::<Dead>().is_none()),
        }
    }

    pub fn heaven_court_action(&mut self, act: HeavenCourtAction) -> Result<String, String> {
        self.heaven_court_action_inner(act, true)
    }

    pub(crate) fn heaven_court_action_inner(
        &mut self,
        act: HeavenCourtAction,
        record: bool,
    ) -> Result<String, String> {
        let player = self.controlled_creature().ok_or("No living cultivator in control.")?;
        let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
        let cur_day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;
        let cur_world = self.immortal_state().current_world.clone();
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_HEAVEN_OR_DIYU_ACT);

        let msg = match &act {
            HeavenCourtAction::PayFeishengJadeQuota => {
                let paid_item = self.world_mut().get_mut::<Wallet>(player).is_some_and(|mut w| {
                    w.spend(CurrencyKind::ImmortalSpiritJade, 1)
                        || w.spend(CurrencyKind::SpiritStone, 5)
                });
                if !paid_item {
                    if self.immortal_state().merit < 20 {
                        return Err("Need 1 Immortal Jade, 5 Spirit Stones, or 20 Court Merit to pay the Feisheng Quota.".to_string());
                    }
                    self.world_mut().resource_mut::<ImmortalState>().merit -= 20;
                }
                let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                hd.planar_quota_paid += 1;
                hd.planar_quota_due_day = cur_day + 30;
                hd.quota_enforcer_heat = hd.quota_enforcer_heat.saturating_sub(25);
                "Paid the Feisheng Immigrant Jade Quota (next due in 30 days, -25 Quota Heat).".to_string()
            }
            HeavenCourtAction::DefyFeishengQuota => {
                let spot = self.nearest_walkable_offset(ppos, 3);
                let _ = self.spawn_creature("tianbing_guard", spot, false);
                let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                hd.planar_quota_defied += 1;
                hd.quota_enforcer_heat = (hd.quota_enforcer_heat + 35).min(100);
                "Defied the Feisheng Jade tax! A Tianbing Guard descends to collect by force!".to_string()
            }
            HeavenCourtAction::SpawnAscensionPoolArrivals => {
                let mut arrivals = Vec::new();
                let kin = self.immortal_state().ascended_kin.clone();
                if let Some(k) = kin.first() {
                    arrivals.push(PoolArrivalEntry {
                        id: 90_001 + cur_day as u64,
                        name: k.name.clone(),
                        relation: k.relation.clone(),
                        is_nemesis: false,
                        resolved: false,
                    });
                } else {
                    arrivals.push(PoolArrivalEntry {
                        id: 90_001 + cur_day as u64,
                        name: "Lin Qinghe".to_string(),
                        relation: "Mortal Lineage Junior".to_string(),
                        is_nemesis: false,
                        resolved: false,
                    });
                }
                arrivals.push(PoolArrivalEntry {
                    id: 90_101 + cur_day as u64,
                    name: "Blood-Saber Rival".to_string(),
                    relation: "Ascended Jianghu Enemy".to_string(),
                    is_nemesis: true,
                    resolved: false,
                });
                let cnt = arrivals.len();
                self.world_mut().resource_mut::<HeavenCourtDepthState>().pool_arrivals = arrivals;
                self.world_mut().resource_mut::<CelestialDiyuState>().ascension_pool_spawns += cnt as u32;
                format!("The Ascension Pool shimmers! {cnt} fresh mortal ascendants surface in golden mist.")
            }
            HeavenCourtAction::RecruitPoolKin(id) => {
                let name = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    let entry = hd
                        .pool_arrivals
                        .iter_mut()
                        .find(|a| a.id == *id && !a.resolved && !a.is_nemesis)
                        .ok_or("No unresolved mortal kin arrival with that ID.")?;
                    entry.resolved = true;
                    entry.name.clone()
                };
                let spot = self.nearest_walkable_offset(ppos, 2);
                if let Ok(ce) = self.spawn_creature("sect_disciple", spot, false) {
                    if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(ce) {
                        dn.0 = name.clone();
                    }
                    if let Some(mut fac) = self.world_mut().get_mut::<Faction>(ce) {
                        fac.0 = "jianghu".to_string();
                    }
                    let leader = self.world().get::<StableId>(player).map_or(1, |s| s.0);
                    self.world_mut().entity_mut(ce).insert(Companion {
                        leader,
                    });
                }
                format!("Welcomed {name} from the Ascension Pool into your immortal retinue!")
            }
            HeavenCourtAction::ConfrontPoolNemesis(id) => {
                let name = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    let entry = hd
                        .pool_arrivals
                        .iter_mut()
                        .find(|a| a.id == *id && !a.resolved && a.is_nemesis)
                        .ok_or("No unresolved rival arrival with that ID.")?;
                    entry.resolved = true;
                    entry.name.clone()
                };
                let spot = self.nearest_walkable_offset(ppos, 3);
                if let Ok(fe) = self.spawn_creature("censorate_inquisitor", spot, false)
                    && let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(fe)
                {
                    dn.0 = name.clone();
                }
                format!("Confronted {name} beside the Ascension Pool! Steel flashes!")
            }
            HeavenCourtAction::SpawnPlanarApexBoss => {
                let boss_id = apex_boss_id_for_world(&cur_world);
                let spot = self.nearest_walkable_2x2_offset(ppos, 4);
                let be = self.spawn_creature(boss_id, spot, false).map_err(|e| format!("{e}"))?;
                self.world_mut()
                    .entity_mut(be)
                    .insert(MultiTileFootprint::TWO_BY_TWO);
                let bname = self
                    .content()
                    .creatures
                    .get(boss_id)
                    .map_or(boss_id, |c| c.name.as_str());
                format!("The sky splits! 2x2 Apex Boss [{bname}] descends onto the battlefield!")
            }
            HeavenCourtAction::ClaimClanHeritage(clan_id) => {
                let tpl = immortal_clan_template(clan_id)
                    .ok_or_else(|| format!("Unknown immortal clan `{clan_id}`."))?;
                let trial_done = self
                    .world()
                    .resource::<HeavenCourtDepthState>()
                    .completed_clan_trials
                    .iter()
                    .any(|c| c == clan_id);
                let standing = self
                    .world()
                    .get_resource::<crate::social::Reputation>()
                    .map_or(0, |r| r.get(clan_id));
                if !trial_done && standing < 40 {
                    return Err(format!(
                        "Pass {}'s Bloodline Trial or reach +40 standing (current {standing}) before claiming {}.",
                        tpl.name, tpl.heritage_name
                    ));
                }
                let added = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    if hd.claimed_heritages.iter().any(|h| h == tpl.heritage_id) {
                        false
                    } else {
                        hd.claimed_heritages.push(tpl.heritage_id.to_string());
                        if tpl.heritage_id == "phoenix_nirvana_flame" {
                            hd.phoenix_nirvana_ready = true;
                        }
                        true
                    }
                };
                if !added {
                    return Err(format!("Already mastered {}.", tpl.heritage_name));
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                format!("Mastered {} heritage: {} ({})", tpl.name, tpl.heritage_name, tpl.heritage_desc)
            }
            HeavenCourtAction::StartClanBloodlineTrial(clan_id) => {
                let tpl = immortal_clan_template(clan_id)
                    .ok_or_else(|| format!("Unknown immortal clan `{clan_id}`."))?;
                let guardian_id = match tpl.plane_id {
                    "star_iron_battlefield" => "imm_star_titan",
                    "eternal_night_nether_heaven" => "imm_nether_ghost_lord",
                    "empyrean_court_capital" => "imm_astral_sentinel",
                    _ => "imm_phoenix_guard",
                };
                let spot = self.nearest_walkable_offset(ppos, 3);
                let ge = self.spawn_creature(guardian_id, spot, false).map_err(|e| format!("{e}"))?;
                self.world_mut().entity_mut(ge).remove::<NeutralAi>();
                self.world_mut().entity_mut(ge).insert(HostileAi);
                let gsid = self.world().get::<StableId>(ge).map(|s| s.0);
                self.world_mut().resource_mut::<HeavenCourtDepthState>().active_clan_trial =
                    Some(ClanTrialState {
                        clan_id: tpl.id.to_string(),
                        guardian_sid: gsid,
                        started_day: cur_day,
                        completed: false,
                    });
                format!(
                    "Bloodline Trial begun for {}: defeat the summoned {} ({guardian_id}) to claim {}!",
                    tpl.name, tpl.hq_name, tpl.heritage_name
                )
            }
            HeavenCourtAction::CompleteClanBloodlineTrial => {
                let (clan_id, gsid) = {
                    let hd = self.world().resource::<HeavenCourtDepthState>();
                    let tr = hd
                        .active_clan_trial
                        .as_ref()
                        .filter(|t| !t.completed)
                        .ok_or("No active clan bloodline trial to complete.")?;
                    (tr.clan_id.clone(), tr.guardian_sid)
                };
                let tpl = immortal_clan_template(&clan_id)
                    .ok_or_else(|| format!("Unknown immortal clan `{clan_id}`."))?;
                if let Some(sid) = gsid {
                    let still_alive = self
                        .world()
                        .iter_entities()
                        .any(|e| e.get::<StableId>().is_some_and(|s| s.0 == sid) && e.get::<Dead>().is_none());
                    if still_alive {
                        return Err("Defeat the Bloodline Trial Guardian on the map first!".to_string());
                    }
                }
                {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    if let Some(ref mut tr) = hd.active_clan_trial {
                        tr.completed = true;
                    }
                    if !hd.completed_clan_trials.iter().any(|c| c == &clan_id) {
                        hd.completed_clan_trials.push(clan_id.clone());
                    }
                    if !hd.claimed_heritages.iter().any(|h| h == tpl.heritage_id) {
                        hd.claimed_heritages.push(tpl.heritage_id.to_string());
                        if tpl.heritage_id == "phoenix_nirvana_flame" {
                            hd.phoenix_nirvana_ready = true;
                        }
                    }
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.add(CurrencyKind::ImmortalSpiritJade, 1);
                }
                self.world_mut().resource_mut::<ImmortalState>().merit += 30;
                crate::cultivation::recompute_stats(self.world_mut(), player);
                format!(
                    "Passed {} Bloodline Trial! Earned {}, +1 Immortal Spirit Jade, and +30 Merit!",
                    tpl.name, tpl.heritage_name
                )
            }
            HeavenCourtAction::BuyClanTreasuryItem { clan_id, item_idx } => {
                let _ = immortal_clan_template(clan_id)
                    .ok_or_else(|| format!("Unknown immortal clan `{clan_id}`."))?;
                let catalog = clan_treasury_catalog(clan_id);
                let &(item_id, label, cost) = catalog
                    .get(*item_idx as usize)
                    .ok_or("Invalid clan treasury item index.")?;
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.spend(CurrencyKind::ImmortalSpiritJade, cost as u32));
                if !paid {
                    return Err(format!("Need {cost} Immortal Spirit Jade to purchase {label}."));
                }
                let ent = self.spawn_item(item_id, ppos).map_err(|e| format!("{e}"))?;
                self.world_mut().entity_mut(ent).remove::<GridPos>();
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(ent);
                }
                format!("Acquired {label} from clan treasury for {cost} Immortal Spirit Jade!")
            }
            HeavenCourtAction::StartTwoStageCelestialExam => {
                let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                hd.exam_stage = 1;
                hd.exam_question_idx = 0;
                hd.exam_score = 0;
                hd.exam_duel_sid = None;
                "Stage 1 Celestial Exam begun: Answer the 3 Cosmic Dao Disputations!".to_string()
            }
            HeavenCourtAction::AnswerCelestialDisputation(choice) => {
                let zen_glare = *choice == 9
                    && self
                        .world()
                        .get::<crate::destiny::DestinyFate>(player)
                        .is_some_and(|f| f.has_flaw("mute_vow"));
                if zen_glare {
                    crate::titles_epithets::award_player_epithet(self.world_mut(), "zen_glare_laureate");
                }
                let (q_idx, correct, stage_now, score) = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    if hd.exam_stage != 1 {
                        return Err("Start the 2-Stage Celestial Exam first.".to_string());
                    }
                    let qi = hd.exam_question_idx as usize % CELESTIAL_DISPUTATIONS.len();
                    let ok = zen_glare || CELESTIAL_DISPUTATIONS[qi].2 == *choice;
                    if ok {
                        hd.exam_score += 1;
                    }
                    hd.exam_question_idx += 1;
                    if hd.exam_question_idx as usize >= CELESTIAL_DISPUTATIONS.len() {
                        hd.exam_stage = 2;
                    }
                    (qi, ok, hd.exam_stage, hd.exam_score)
                };
                if stage_now == 2 {
                    let spot = self.nearest_walkable_offset(ppos, 3);
                    let de = self.spawn_creature("tianbing_guard", spot, false).map_err(|e| format!("{e}"))?;
                    let dsid = self.world().get::<StableId>(de).map(|s| s.0);
                    self.world_mut().resource_mut::<HeavenCourtDepthState>().exam_duel_sid = dsid;
                    if zen_glare {
                        format!("Your silent unbroken Zen glare leaves the Celestial Examiners weeping in enlightenment! Score {score}/3! Stage 2 Duel summoned.")
                    } else {
                        format!(
                            "Disputation #{} {}: Score {score}/3! Stage 2 Duel summoned: defeat the Examiner Guard!",
                            q_idx + 1,
                            if correct { "CORRECT" } else { "flawed" }
                        )
                    }
                } else if zen_glare {
                    format!("Your silent unbroken Zen glare leaves the Celestial Examiners weeping in enlightenment! Score {score}/3.")
                } else {
                    format!(
                        "Disputation #{} {}: Score {score}/3. Proceed to next question.",
                        q_idx + 1,
                        if correct { "CORRECT" } else { "flawed" }
                    )
                }
            }
            HeavenCourtAction::CompleteExamDuel => {
                let (score, duelist) = {
                    let hd = self.world().resource::<HeavenCourtDepthState>();
                    if hd.exam_stage != 2 {
                        return Err("Reach Stage 2 of the Celestial Exam first.".to_string());
                    }
                    (hd.exam_score, hd.exam_duel_sid)
                };
                if let Some(sid) = duelist {
                    let still_alive = self
                        .world()
                        .iter_entities()
                        .any(|e| e.get::<StableId>().is_some_and(|s| s.0 == sid) && e.get::<Dead>().is_none());
                    if still_alive {
                        return Err("Defeat the Celestial Examiner Guard in combat first!".to_string());
                    }
                }
                let merit = 40 + score as i32 * 20;
                self.world_mut().resource_mut::<ImmortalState>().merit += merit;
                let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                hd.exam_stage = 3;
                hd.exam_duel_sid = None;
                format!("2-Stage Celestial Exam PASSED! ({score}/3 Dao thesis + Duel Victory, +{merit} Merit!)")
            }
            HeavenCourtAction::MinistryExtinctionThunder(target_name) => {
                if self.immortal_state().merit < 30 && self.immortal_state().office.is_none() {
                    return Err("Hold a Court Office or 30 Merit to call down Extinction Thunder.".to_string());
                }
                let day = cur_day + 1;
                if let Some(mortal) = self
                    .world_mut()
                    .resource_mut::<ImmortalState>()
                    .stored_planes
                    .get_mut("mortal_jianghu")
                {
                    mortal.world_state.chronicles.push(ChronicleEntry {
                        day,
                        category: "Thunder".to_string(),
                        text: format!("Ministry of Thunder struck {target_name} with Extinction Lightning!"),
                    });
                }
                self.world_mut().resource_mut::<ImmortalState>().corruption_evidence =
                    (self.world().resource::<ImmortalState>().corruption_evidence + 12).min(100);
                {
                    let mut wd = self.world_mut().resource_mut::<crate::world_depth::WorldDepthState>();
                    wd.weather_override = Some(crate::world_depth::WeatherKind::Thunderstorm);
                    wd.weather_override_until_day = day.saturating_add(3);
                }
                self.world_mut()
                    .resource_mut::<crate::wacky_mini::WackyMiniState>()
                    .umbrella_cartel_active_until_day = day.saturating_add(3);
                format!("Ministry Extinction Thunder scorches {target_name} in the Lower World (+12 Evidence, 3-day storm surges rain gear to 300%).")
            }
            HeavenCourtAction::MinistryAlterMortalVein { province_idx, bless } => {
                let mut hd_merit = self.immortal_state().merit;
                if hd_merit < 15 && self.immortal_state().office.is_none() {
                    return Err("Hold a Court Office or 15 Merit to alter a mortal province's spirit vein.".to_string());
                }
                if self.immortal_state().office.is_none() {
                    hd_merit -= 15;
                    self.world_mut().resource_mut::<ImmortalState>().merit = hd_merit;
                }
                let prov_name = match province_idx % 6 {
                    0 => "Central Jade Plains",
                    1 => "Northern Frozen Peaks",
                    2 => "Eastern Misty Coast",
                    3 => "Western Sands Basin",
                    4 => "Southern Hundred Mountains",
                    _ => "Cloud-Border Frontier",
                };
                if let Some(mortal) = self
                    .world_mut()
                    .resource_mut::<ImmortalState>()
                    .stored_planes
                    .get_mut("mortal_jianghu")
                {
                    for s in &mut mortal.world_state.sites {
                        if *bless {
                            s.prosperity = (s.prosperity + 4).min(200);
                        } else {
                            s.prosperity = (s.prosperity - 4).max(10);
                        }
                    }
                }
                if *bless {
                    format!("Blessed {prov_name}'s earth-veins with Immortal Rain (+prosperity).")
                } else {
                    format!("Withered {prov_name}'s spirit-veins under dry celestial seal (-prosperity).")
                }
            }
            HeavenCourtAction::MinistrySummonTianbing => {
                let spot = self.nearest_walkable_offset(ppos, 2);
                if let Ok(ge) = self.spawn_creature("tianbing_guard", spot, false) {
                    let leader = self.world().get::<StableId>(player).map_or(1, |s| s.0);
                    let mut em = self.world_mut().entity_mut(ge);
                    em.remove::<HostileAi>();
                    em.insert((
                        NeutralAi,
                        Faction("jianghu".to_string()),
                        Companion {
                            leader,
                        },
                    ));
                }
                "Summoned a gilded Tianbing Celestial Halberdier to escort you!".to_string()
            }
            HeavenCourtAction::CensorInspectDossier(idx) => {
                let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                if hd.lord_dossiers.is_empty() {
                    return Err("No Censorate dossiers available.".to_string());
                }
                let len = hd.lord_dossiers.len();
                let d = &mut hd.lord_dossiers[(*idx as usize) % len];
                d.inspected = true;
                format!("Dossier unsealed on {}: {}", d.lord_name, d.scandal)
            }
            HeavenCourtAction::CensorExtortLord(idx) => {
                let (name, already) = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    if hd.lord_dossiers.is_empty() {
                        return Err("No Censorate dossiers available.".to_string());
                    }
                    let len = hd.lord_dossiers.len();
                    let d = &mut hd.lord_dossiers[(*idx as usize) % len];
                    if !d.inspected {
                        return Err("Inspect this lord's dossier first.".to_string());
                    }
                    let was = d.extorted;
                    d.extorted = true;
                    (d.lord_name.clone(), was)
                };
                if already {
                    return Err(format!("Already extorted {name}."));
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.add(CurrencyKind::ImmortalSpiritJade, 2);
                }
                self.world_mut().resource_mut::<ImmortalState>().merit += 25;
                format!("Extorted {name} for silence money (+2 Immortal Spirit Jade, +25 Merit).")
            }
            HeavenCourtAction::CensorImpeachAndSeizeOffice(idx) => {
                let (name, office_id) = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    if hd.lord_dossiers.is_empty() {
                        return Err("No Censorate dossiers available.".to_string());
                    }
                    let len = hd.lord_dossiers.len();
                    let d = &mut hd.lord_dossiers[(*idx as usize) % len];
                    if !d.inspected {
                        return Err("Inspect this lord's dossier before filing impeachment.".to_string());
                    }
                    d.impeached = true;
                    (d.lord_name.clone(), d.office_id.clone())
                };
                let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                imm.office = Some(office_id.clone());
                imm.merit += 45;
                imm.purge_heat = imm.purge_heat.saturating_sub(20);
                format!("Impeached {name}! Seized office [{office_id}] (+45 Merit, -20 Heat).")
            }
            HeavenCourtAction::StartCensorateFieldRaid(idx) => {
                let (d_idx, lord_name) = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    if hd.lord_dossiers.is_empty() {
                        return Err("No Censorate dossiers available.".to_string());
                    }
                    let len = hd.lord_dossiers.len();
                    let di = (*idx as usize) % len;
                    let d = &mut hd.lord_dossiers[di];
                    d.inspected = true;
                    let ln = d.lord_name.clone();
                    if !hd.field_ledger_raids_done.contains(&(di as u8)) {
                        hd.field_ledger_raids_done.push(di as u8);
                    }
                    (di, ln)
                };
                let spot_ret = self.nearest_walkable_offset(ppos, 3);
                let retainer_id = if d_idx % 2 == 0 { "imm_baihu_marshal" } else { "heavenly_enforcer" };
                if let Ok(re) = self.spawn_creature(retainer_id, spot_ret, false) {
                    self.world_mut().entity_mut(re).remove::<NeutralAi>();
                    self.world_mut().entity_mut(re).insert(HostileAi);
                }
                let spot_ledger = self.nearest_walkable_offset(ppos, 2);
                if self.content().furniture.contains_key("censorate_field_ledger") {
                    let _ = crate::furniture::spawn_furniture(
                        self.world_mut(),
                        "censorate_field_ledger",
                        Some("spirit_jade"),
                        spot_ledger,
                        None,
                        false,
                        None,
                    );
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.add(CurrencyKind::ImmortalSpiritJade, 2);
                }
                let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                imm.corruption_evidence = (imm.corruption_evidence + 25).min(100);
                format!(
                    "Field Ledger Raid struck {lord_name}'s vault! Retainer ambushes you; ledger unsealed (+25 Evidence, +2 Immortal Spirit Jade)!"
                )
            }
            HeavenCourtAction::AppointFengshenKin { office_id, kin_idx } => {
                let kin = self.immortal_state().ascended_kin.clone();
                let (app_name, rel) = kin
                    .get(*kin_idx)
                    .map(|k| (k.name.clone(), k.relation.clone()))
                    .unwrap_or_else(|| (format!("Clan Heir #{}", kin_idx + 1), "Trusted Mortal Kin".to_string()));
                let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                hd.fengshen_appointments.retain(|a| a.office_id != *office_id);
                hd.fengshen_appointments.push(FengshenAppointment {
                    office_id: office_id.clone(),
                    appointee_name: app_name.clone(),
                    relation: rel,
                    daily_merit_bonus: 5,
                });
                if !hd.lord_dossiers.iter().any(|d| d.lord_name == app_name) {
                    hd.lord_dossiers.push(CourtLordDossier {
                        lord_name: app_name.clone(),
                        office_id: office_id.clone(),
                        ministry: "Family Appointee".to_string(),
                        scandal: "Sold counterfeit tribulation shields to mortal demons while waving your Fengshen seal!".to_string(),
                        inspected: false,
                        extorted: false,
                        impeached: false,
                    });
                }
                format!("Fengshen Investiture sealed: appointed {app_name} to [{office_id}] (+5 Merit/day, Censorate dossier opened!)")
            }
            HeavenCourtAction::ConsecrateMortalSiteShrine(site_id) => {
                let site_name = self
                    .world()
                    .resource::<WorldState>()
                    .sites
                    .iter()
                    .find(|s| s.id == *site_id)
                    .map_or_else(|| format!("Mortal Town #{}", site_id + 1), |s| s.name.clone());
                let count = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    if !hd.faith_shrines.iter().any(|s| s.site_id == *site_id) {
                        hd.faith_shrines.push(MortalFaithShrine {
                            site_id: *site_id,
                            site_name: site_name.clone(),
                            devotees: 120,
                            crisis: None,
                            consecrated_day: cur_day,
                        });
                    }
                    hd.faith_shrines.len() as u32
                };
                let mut cd = self.world_mut().resource_mut::<CelestialDiyuState>();
                cd.faith_fiefdoms = count;
                cd.incense_power += 20;
                format!("Consecrated Xianghuo Faith Shrine in {site_name} (+120 devotees, +20 Incense)!")
            }
            HeavenCourtAction::CastShrineMiracle { site_id, kind } => {
                let cost = 10;
                if self.world().resource::<CelestialDiyuState>().incense_power < cost {
                    return Err("Need 10 Incense Power (Xianghuo) to cast a Shrine Miracle.".to_string());
                }
                let sname = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    let shrine = hd
                        .faith_shrines
                        .iter_mut()
                        .find(|s| s.site_id == *site_id)
                        .ok_or("No consecrated shrine at that site ID.")?;
                    shrine.crisis = None;
                    shrine.devotees += if *kind == 0 { 60 } else { 40 };
                    shrine.site_name.clone()
                };
                self.world_mut().resource_mut::<CelestialDiyuState>().incense_power -= cost;
                format!("Miracle descended upon {sname}! Crisis cleared and worshippers surged.")
            }
            HeavenCourtAction::SpendXianghuoPower(kind) => {
                let cost = 20;
                if self.world().resource::<CelestialDiyuState>().incense_power < cost {
                    return Err("Need 20 Incense Power (Xianghuo).".to_string());
                }
                self.world_mut().resource_mut::<CelestialDiyuState>().incense_power -= cost;
                match kind {
                    0 => {
                        let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                        hd.faith_shield_max = 180;
                        hd.faith_shield_hp = 180;
                        "Condensed Faith Golden-Body Shield (180 damage absorbed)!".to_string()
                    }
                    1 => {
                        if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                            cult.breakthrough_aid = (cult.breakthrough_aid + 25).min(100);
                        }
                        "Channeled Xianghuo incense into breakthrough clarity (+25% Breakthrough Aid)!".to_string()
                    }
                    _ => {
                        self.world_mut().resource_mut::<ClanState>().reputation += 35;
                        "Showered mortal bloodline shrines with Xianghuo light (+35 Clan Reputation)!".to_string()
                    }
                }
            }
            HeavenCourtAction::IssueCrossWorldFaithDecree(kind) => {
                let cost = 30;
                let shrine_count = self.world().resource::<HeavenCourtDepthState>().faith_shrines.len();
                if shrine_count == 0 {
                    return Err("Consecrate at least one Mortal Faith Shrine before issuing a Cross-World Faith Decree.".to_string());
                }
                if self.world().resource::<CelestialDiyuState>().incense_power < cost {
                    return Err("Need 30 Incense Power (Xianghuo) to issue a Cross-World Faith Decree.".to_string());
                }
                self.world_mut().resource_mut::<CelestialDiyuState>().incense_power -= cost;
                let k = (*kind).min(3);
                let (title, summary) = match k {
                    0 => {
                        {
                            let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                            for sh in &mut hd.faith_shrines {
                                sh.crisis = None;
                                sh.devotees += 50;
                            }
                        }
                        self.world_mut().resource_mut::<ClanState>().reputation += 30;
                        (
                            "Golden Harvest Rain".to_string(),
                            "All shrine crises cleared, +50 devotees per shrine, +30 Clan Rep.".to_string(),
                        )
                    }
                    1 => {
                        {
                            let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                            for sh in &mut hd.faith_shrines {
                                sh.devotees += 35;
                            }
                        }
                        if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                            cult.progress += 25;
                            cult.breakthrough_aid = (cult.breakthrough_aid + 15).min(100);
                        }
                        (
                            "Spirit-Tide Revival".to_string(),
                            "+35 devotees per shrine, +25 cultivation progress, +15% Breakthrough Aid.".to_string(),
                        )
                    }
                    2 => {
                        crate::jianghu_code::add_public_renown(self.world_mut(), 15);
                        self.world_mut().resource_mut::<ImmortalState>().merit += 20;
                        (
                            "Righteous Crusade Mandate".to_string(),
                            "+15 Public Renown and +20 Immortal Court Merit across both realms.".to_string(),
                        )
                    }
                    _ => {
                        let copper_gain = 120u64 * shrine_count as u64;
                        if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                            w.receive_copper_value(copper_gain);
                        }
                        if shrine_count >= 2 {
                            self.world_mut().resource_mut::<ImmortalState>().merit += 10;
                        }
                        {
                            let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                            for sh in &mut hd.faith_shrines {
                                sh.devotees = sh.devotees.saturating_sub(10).max(20);
                            }
                        }
                        if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                            cult.karma -= 5;
                        }
                        (
                            "Heavenly Incense Tithe".to_string(),
                            format!("Collected +{copper_gain}c tithe across {shrine_count} shrine(s) (-5 Karma)."),
                        )
                    }
                };
                {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    hd.faith_decrees_issued = hd.faith_decrees_issued.saturating_add(1);
                    hd.active_faith_decree = Some(CrossWorldFaithDecree {
                        kind: k,
                        title: title.clone(),
                        summary: summary.clone(),
                        issued_day: cur_day,
                        expires_day: cur_day + 30,
                    });
                }
                self.world_mut().resource_mut::<WorldState>().push_chronicle(
                    cur_day,
                    "Faith Decree",
                    format!("Issued Cross-World Faith Decree [{title}]: {summary}"),
                );
                format!("Issued Cross-World Faith Decree [{title}]! {summary}")
            }
            HeavenCourtAction::DescendToMortalJianghu { as_avatar } => {
                if !self.immortal_state().ascended {
                    return Err("Ascend to the Immortal Realm before descending to the Mortal Jianghu.".to_string());
                }
                if cur_world == "mortal_jianghu" {
                    return Err("You are already in the Mortal Jianghu.".to_string());
                }
                let saved = {
                    let c = self.world().get::<Cultivation>(player).ok_or("No cultivation root.")?;
                    (c.realm.clone(), c.stage, c.method.clone())
                };
                self.switch_plane("mortal_jianghu")?;
                if *as_avatar {
                    if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                        c.realm = "tribulation_transcendence".to_string();
                        c.stage = 0;
                    }
                    crate::cultivation::recompute_stats(self.world_mut(), player);
                    self.world_mut().resource_mut::<HeavenCourtDepthState>().descent_mode =
                        MortalDescentMode::LowerRealmAvatar {
                            saved_realm: saved.0,
                            saved_stage: saved.1,
                            saved_method: saved.2,
                        };
                    "Descended as a suppressed Lower-Realm Avatar (capped at Tribulation Transcendence, safe from Rejection Lightning).".to_string()
                } else {
                    self.world_mut().resource_mut::<HeavenCourtDepthState>().descent_mode =
                        MortalDescentMode::TrueBodyUnsuppressed;
                    self.world_mut().resource_mut::<HeavenCourtDepthState>().rejection_lightning_day = cur_day;
                    "Descended in your UNSUPPRESSED True Body! Full Immortal power, but Planar Rejection Lightning gathers above!".to_string()
                }
            }
            HeavenCourtAction::AscendBackFromMortalVisit => {
                if !self.immortal_state().ascended {
                    return Err("Ascend to the Immortal Realm first.".to_string());
                }
                self.switch_plane("jade_cloud_heaven")?;
                "Ascended back through the Astral Gate to Jade Cloud Lower Heaven!".to_string()
            }
            HeavenCourtAction::EnterYaochiBaguaHeistMap => {
                self.enter_celestial_raid_map(CelestialRaidKind::YaochiBaguaHeist)?
            }
            HeavenCourtAction::LootCelestialVaultFixture => {
                {
                    let hd = self.world().resource::<HeavenCourtDepthState>();
                    let Some(r) = hd.active_raid.as_ref() else {
                        return Err("Enter the Yaochi Peach Orchard & Bagua Vault heist map first.".to_string());
                    };
                    if r.kind != CelestialRaidKind::YaochiBaguaHeist {
                        return Err("No Yaochi/Bagua vault fixtures inside this gauntlet.".to_string());
                    }
                    if r.loot_taken >= 4 {
                        return Err("The Yaochi & Bagua vaults have already been plundered clean during this raid!".to_string());
                    }
                }
                let (peach, elixir) = (
                    self.spawn_item("yaochi_peach_9k", ppos).ok(),
                    self.spawn_item("nine_turn_celestial_elixir", ppos).ok(),
                );
                for opt in [peach, elixir].into_iter().flatten() {
                    self.world_mut().entity_mut(opt).remove::<GridPos>();
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(opt);
                    }
                }
                let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                hd.yaochi_heists_won += 1;
                if let Some(ref mut r) = hd.active_raid {
                    r.loot_taken += 2;
                }
                self.world_mut().resource_mut::<ImmortalState>().purge_heat = 100;
                self.world_mut().resource_mut::<ImmortalState>().celestial_war_active = true;
                "Plundered Nine-Millennium Yaochi Peach & Nine-Turn Celestial Elixir! Heavenly Alarm raised (Heat 100%)!".to_string()
            }
            HeavenCourtAction::EnterLingxiaoThroneGauntlet => {
                self.enter_celestial_raid_map(CelestialRaidKind::LingxiaoThroneGauntlet)?
            }
            HeavenCourtAction::ExitCelestialRaidMap => {
                self.exit_celestial_raid_map()?
            }
            HeavenCourtAction::FoundImmortalBranchSect { name } => {
                if cur_world == "mortal_jianghu" {
                    return Err("Ascend to an Immortal plane to establish an Immortal Branch Sect.".to_string());
                }
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.spend(CurrencyKind::ImmortalSpiritJade, 2));
                if !paid {
                    return Err("Need 2 Immortal Spirit Jade to found an Immortal Branch Sect.".to_string());
                }
                let sect_name = if !self.sect_founded() {
                    let _ = self.found_sect_inner(name.clone(), false)?;
                    self.world().resource::<crate::sect::SectState>().name.clone()
                } else {
                    if let Some(n) = name.clone()
                        && !n.trim().is_empty()
                    {
                        self.world_mut().resource_mut::<crate::sect::SectState>().name = n;
                    }
                    self.world().resource::<crate::sect::SectState>().name.clone()
                };
                self.world_mut()
                    .resource_mut::<HeavenCourtDepthState>()
                    .immortal_branch_sect_plane = Some(cur_world.clone());
                let altar_spot = self.nearest_walkable_offset(ppos, 2);
                if self.content().furniture.contains_key("ascension_relay_altar") {
                    let _ = crate::furniture::spawn_furniture(
                        self.world_mut(),
                        "ascension_relay_altar",
                        Some("spirit_jade"),
                        altar_spot,
                        None,
                        false,
                        None,
                    );
                }
                format!("Immortal Branch Sect [{sect_name}] established in {cur_world} with Ascension Relay Altar!")
            }
            HeavenCourtAction::PullMortalRosterUpward => {
                if cur_world == "mortal_jianghu" {
                    return Err("Ascend to an Immortal plane to operate the Ascension Relay Altar.".to_string());
                }
                if !self.sect_founded() {
                    return Err("Found an Immortal Branch Sect first before relaying mortal disciples upward.".to_string());
                }
                let candidates: Vec<(String, String, Option<u64>)> = {
                    let already = &self
                        .world()
                        .resource::<HeavenCourtDepthState>()
                        .relayed_mortal_roster;
                    let mut out: Vec<(String, String, Option<u64>)> = Vec::new();
                    // 1. Roaming adult heirs from LivingBondsState.
                    for h in &self.world().resource::<crate::living_bonds::LivingBondsState>().roaming_heirs {
                        if !already.iter().any(|n| n == &h.name) && out.iter().all(|(n, _, _)| n != &h.name) {
                            out.push((h.name.clone(), "Roaming Heir".to_string(), Some(h.npc_id)));
                        }
                    }
                    // 2. Ascended kin already registered with the Court.
                    for k in &self.immortal_state().ascended_kin {
                        if !already.iter().any(|n| n == &k.name) && out.iter().all(|(n, _, _)| n != &k.name) {
                            out.push((k.name.clone(), k.relation.clone(), None));
                        }
                    }
                    // 3. Top living mortal disciples/NPCs stored in `mortal_jianghu`.
                    if let Some(mortal) = self.immortal_state().stored_planes.get("mortal_jianghu") {
                        let mut top: Vec<&BackgroundNpc> = mortal.world_state.npcs.iter().filter(|n| n.alive).collect();
                        top.sort_by_key(|n| std::cmp::Reverse(n.realm_idx));
                        for npc in top.into_iter().take(6) {
                            if !already.iter().any(|n| n == &npc.name) && out.iter().all(|(n, _, _)| n != &npc.name) {
                                out.push((npc.name.clone(), "Mortal Disciple".to_string(), None));
                            }
                        }
                    }
                    out.truncate(3);
                    out
                };
                if candidates.is_empty() {
                    return Err("No eligible mortal disciples, spouses, or heirs remain to pull upward.".to_string());
                }
                let mut pulled_names = Vec::new();
                for (i, (cname, _rel, heir_npc_id)) in candidates.into_iter().enumerate() {
                    let spot = self.nearest_walkable_offset(ppos, 2 + (i as i32));
                    let heir_snapshot = heir_npc_id.and_then(|hnid| {
                        self.world()
                            .resource::<crate::living_bonds::LivingBondsState>()
                            .roaming_heirs
                            .iter()
                            .find(|r| r.npc_id == hnid)
                            .map(|r| (r.skills.clone(), r.equipped_def_ids.clone()))
                    });
                    if let Ok(de) = self.spawn_creature("imm_fresh_ascendant", spot, false) {
                        {
                            let mut em = self.world_mut().entity_mut(de);
                            em.remove::<HostileAi>();
                            em.insert((
                                DisplayName(cname.clone()),
                                ProperName,
                                NeutralAi,
                                Faction("player_sect".to_string()),
                                crate::sect::ColonistAi {
                                    job: crate::sect::SectJob::Cultivate,
                                    rank: crate::sect::SectRank::InnerDisciple,
                                    loyalty: 90,
                                },
                            ));
                        }
                        if let Some((saved_skills, saved_gear)) = heir_snapshot {
                            for (sk_name, lv) in saved_skills {
                                if let Some(sid) = crate::skills::SkillId::ALL
                                    .iter()
                                    .copied()
                                    .find(|s| s.name() == sk_name)
                                {
                                    crate::skills::awaken_or_boost(
                                        self.world_mut(),
                                        de,
                                        crate::skills::SkillRef::Core(sid),
                                        lv,
                                    );
                                }
                            }
                            for item_id in saved_gear {
                                if self.content().items.contains_key(&item_id)
                                    && let Ok(ie) = self.spawn_item(&item_id, spot)
                                {
                                    self.world_mut().entity_mut(ie).remove::<GridPos>();
                                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(de) {
                                        inv.items.push(ie);
                                    }
                                }
                            }
                        }
                    }
                    if let Some(hnid) = heir_npc_id {
                        let mut lb = self.world_mut().resource_mut::<crate::living_bonds::LivingBondsState>();
                        if let Some(rec) = lb.roaming_heirs.iter_mut().find(|r| r.npc_id == hnid) {
                            rec.ascended_to_heaven = true;
                        }
                    }
                    self.world_mut()
                        .resource_mut::<HeavenCourtDepthState>()
                        .relayed_mortal_roster
                        .push(cname.clone());
                    pulled_names.push(cname);
                }
                format!(
                    "Ascension Relay Altar pulled {} mortal disciple(s)/kin upward: {}!",
                    pulled_names.len(),
                    pulled_names.join(", ")
                )
            }
        };

        if record {
            self.push_replay(ReplayCommand::HeavenCourtAct(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub(super) fn nearest_walkable_offset(&self, origin: GridPos, radius: i32) -> GridPos {
        let map = self.tile_map();
        for r in 1..=radius.max(2) {
            for dx in -r..=r {
                for dy in -r..=r {
                    if dx.abs().max(dy.abs()) != r {
                        continue;
                    }
                    let p = GridPos::new(origin.x + dx, origin.y + dy);
                    if map.in_bounds(p) && map.is_walkable(p) {
                        return p;
                    }
                }
            }
        }
        origin
    }

    fn nearest_walkable_2x2_offset(&self, origin: GridPos, radius: i32) -> GridPos {
        let map = self.tile_map();
        for r in 2..=radius.max(4) {
            for dx in -r..=r {
                for dy in -r..=r {
                    if dx.abs().max(dy.abs()) != r {
                        continue;
                    }
                    let p = GridPos::new(origin.x + dx, origin.y + dy);
                    let mut ok = true;
                    for oy in 0..=1 {
                        for ox in 0..=1 {
                            let c = GridPos::new(p.x + ox, p.y + oy);
                            if c == origin || !map.in_bounds(c) || !map.is_walkable(c) {
                                ok = false;
                            }
                        }
                    }
                    if ok {
                        return p;
                    }
                }
            }
        }
        self.nearest_walkable_offset(origin, radius)
    }

    pub(super) fn enter_celestial_raid_map(&mut self, kind: CelestialRaidKind) -> Result<String, String> {
        let player = self.controlled_creature().ok_or("No embodied entity.")?;
        if self.world().resource::<HeavenCourtDepthState>().active_raid.is_some() {
            return Err("Already inside a Celestial Raid map; exit first.".to_string());
        }
        let return_world = self.immortal_state().current_world.clone();
        let return_pos = self.world().get::<GridPos>(player).copied();
        let companions: Vec<Entity> = {
            let leader_id = self.world().get::<StableId>(player).map(|s| s.0);
            self.world()
                .iter_entities()
                .filter(|e| !e.contains::<Dead>() && e.get::<Companion>().is_some_and(|c| Some(c.leader) == leader_id))
                .map(|e| e.id())
                .collect()
        };
        let mut travellers = BTreeSet::from([player]);
        for m in std::iter::once(player).chain(companions.iter().copied()) {
            if let Some(inv) = self.world().get::<Inventory>(m) {
                travellers.extend(inv.items.iter().copied());
            }
            if let Some(body) = self.world().get::<Body>(m) {
                travellers.extend(body.equipped());
            }
        }
        let w = self.world_mut();
        let mut staying: Vec<(u64, Entity)> = w
            .query::<(Entity, &StableId)>()
            .iter(w)
            .filter(|(e, _)| !travellers.contains(e))
            .map(|(e, s)| (s.0, e))
            .collect();
        staying.sort();
        let active_entities: Vec<EntitySave> = staying.iter().map(|(id, e)| save_entity(w, *id, *e)).collect();
        for (_, e) in &staying {
            w.despawn(*e);
        }
        let old_map = w.resource::<TileMap>().clone();
        let explored = crate::dungeon::tileset_rows(&w.resource::<PlayerVision>().explored, &old_map);
        let snap = PlaneSnapshot {
            world_state: w.resource::<WorldState>().clone(),
            active_site: SiteSnapshot {
                biome: w.resource::<ActiveBiome>().0.clone(),
                zone_name: w.resource::<ZoneName>().0.clone(),
                dungeon: w.resource::<Dungeon>().clone(),
                active_map: old_map.to_ascii(),
                active_explored: explored,
                active_entities,
                active_surfaces: std::mem::take(&mut *w.resource_mut::<SurfaceMap>()),
            },
        };
        {
            let mut hd = w.resource_mut::<HeavenCourtDepthState>();
            hd.raid_return_snap = Some(snap);
            hd.active_raid = Some(CelestialRaidState {
                kind,
                stage: 1,
                loot_taken: 0,
                return_world,
                return_pos,
            });
        }

        let (mw, mh) = (36, 22);
        let mut map = TileMap::new(mw, mh, Tile::Wall);
        for y in 2..mh - 2 {
            for x in 2..mw - 2 {
                map.set(GridPos::new(x, y), Tile::Floor);
            }
        }
        let start = GridPos::new(5, mh / 2);
        map.set(start, Tile::StairsUp);
        let title = match kind {
            CelestialRaidKind::YaochiBaguaHeist => "Yaochi Peach Orchard & Bagua Vault",
            CelestialRaidKind::LingxiaoThroneGauntlet => "Lingxiao Throne Usurpation Gauntlet",
            CelestialRaidKind::MillennialPeachBanquet => "Millennial Peach Banquet Hall",
        };
        {
            let w = self.world_mut();
            w.insert_resource(ZoneName(title.to_string()));
            w.insert_resource(map.clone());
            w.insert_resource(SurfaceMap::default());
            w.resource_mut::<PlayerVision>().explored = TileSet::for_map(&map);
            for &te in &travellers {
                if (w.get::<DirectPlayerControl>(te).is_some() || w.get::<Companion>(te).is_some())
                    && let Some(mut gp) = w.get_mut::<GridPos>(te)
                {
                    *gp = start;
                }
            }
        }

        match kind {
            CelestialRaidKind::YaochiBaguaHeist => {
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "yaochi_peach_tree",
                    Some("spirit_jade"),
                    GridPos::new(14, 7),
                    Some("orthodox_court"),
                    false,
                    None,
                );
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "yaochi_peach_tree",
                    Some("spirit_jade"),
                    GridPos::new(14, 14),
                    Some("orthodox_court"),
                    false,
                    None,
                );
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "bagua_pill_furnace",
                    Some("bronze"),
                    GridPos::new(26, mh / 2),
                    Some("orthodox_court"),
                    false,
                    None,
                );
                let _ = self.spawn_creature("tianbing_guard", GridPos::new(18, 9), false);
                let _ = self.spawn_creature("tianbing_guard", GridPos::new(18, 12), false);
            }
            CelestialRaidKind::LingxiaoThroneGauntlet => {
                // Stage 1: Nantianmen Guards; Stage 2: Four Marshals; Stage 3: Jade Sovereign Haotian.
                let _ = self.spawn_creature("tianbing_guard", GridPos::new(11, 8), false);
                let _ = self.spawn_creature("tianbing_guard", GridPos::new(11, 13), false);
                let _ = self.spawn_creature("heavenly_marshal_warden", GridPos::new(20, 7), false);
                let _ = self.spawn_creature("heavenly_marshal_warden", GridPos::new(20, 14), false);
                let _ = self.spawn_creature("jade_sovereign_haotian", GridPos::new(29, mh / 2), false);
            }
            CelestialRaidKind::MillennialPeachBanquet => {
                {
                    let mut m = self.world_mut().resource_mut::<TileMap>();
                    for y in 6..16 {
                        for x in 10..26 {
                            m.set(GridPos::new(x, y), Tile::JadeFloor);
                        }
                    }
                }
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "yaochi_peach_tree",
                    Some("spirit_jade"),
                    GridPos::new(14, 7),
                    Some("orthodox_court"),
                    false,
                    None,
                );
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "yaochi_peach_tree",
                    Some("spirit_jade"),
                    GridPos::new(22, 14),
                    Some("orthodox_court"),
                    false,
                    None,
                );
                let guests = [
                    (GridPos::new(13, 10), 0usize),
                    (GridPos::new(18, 8), 4usize),
                    (GridPos::new(18, 13), 8usize),
                    (GridPos::new(24, 10), 12usize),
                ];
                for (gp, ci) in guests {
                    let tpl = &IMMORTAL_CLANS[ci % IMMORTAL_CLANS.len()];
                    if let Ok(ge) = self.spawn_creature("sect_elder", gp, false) {
                        if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(ge) {
                            dn.0 = format!("Patriarch of {}", tpl.name);
                        }
                        self.world_mut()
                            .entity_mut(ge)
                            .remove::<HostileAi>()
                            .insert((NeutralAi, ProperName, Faction(tpl.id.to_string())));
                    }
                }
                let rank = self
                    .immortal_state()
                    .office
                    .as_ref()
                    .and_then(|id| self.content().offices.get(id).map(|o| o.rank))
                    .unwrap_or(0);
                let (gift_id, seat_msg) = if rank == 0 {
                    ("dried_spirit_herb", "Assigned to the pillar behind the pillar with sour crabapples.")
                } else if rank <= 5 {
                    ("yaochi_peach_3k", "Seated at the Jade Terrace side table with a 3,000-year peach.")
                } else {
                    ("yaochi_peach_9k", "Seated at the sovereign head dais with a 9,000-year peach!")
                };
                if let Ok(gi) = self.spawn_item(gift_id, start) {
                    self.world_mut().entity_mut(gi).remove::<GridPos>();
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(gi);
                    }
                }
                self.world_mut().resource_mut::<CelestialDiyuState>().peach_banquets_attended += 1;
                push_log(self.world_mut(), seat_msg);
            }
        }
        self.refresh_vision();
        Ok(format!("Entered [{title}]!"))
    }
}
