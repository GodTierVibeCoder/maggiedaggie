//! Phase 9A (`v0.5.30`): Split-Pane Pixel-Map `HeavenCourtDiyuUI` Studio backend.
//! Replaces legacy `1-9` text modals for `HeavenlyCourt` and `CelestialDiyu` with a rich JSON API
//! covering Cosmology & 16 Mystical Clans, 2-Stage Exam & Censorate Dossiers, Six-Ministry Powers
//! & Yaochi/Lingxiao Raids, Faith Shrines & Avatar Descent, and Ten-Hall Diyu Reincarnation.

use crate::input::Frontend;
use crate::ui::{InputMode, PanelKind};
use serde_json::{Value, json};
use sim_core::components::{Cultivation, Wallet, CurrencyKind};
use sim_core::diyu_celestial::{CelestialDiyuAction, ImmortalPlaneLaw};
use sim_core::heaven_court_depth::{
    CELESTIAL_DISPUTATIONS, HeavenCourtAction, IMMORTAL_CLANS, MortalDescentMode,
    apex_boss_id_for_world, clan_treasury_catalog, clans_for_plane,
};
use sim_core::immortal::CourtCorruptionAction;
use sim_core::world_sim::WorldState;

impl Frontend {
    /// Intercepts Phase 9 `HeavenlyCourt` and `CelestialDiyu` modals so Godot opens
    /// the split-pane pixel-map `HeavenCourtDiyuUI` studio instead.
    pub fn take_intercepted_phase9_modal(&mut self) -> String {
        let hit = match self.ui.mode {
            InputMode::Modal(PanelKind::HeavenlyCourt) => Some("court"),
            InputMode::Modal(PanelKind::CelestialDiyu) => Some("planes"),
            _ => None,
        };
        if let Some(tab) = hit {
            self.ui.mode = InputMode::Normal;
            self.ui.menu = None;
            self.ui.revision = self.ui.revision.saturating_add(1);
            return tab.to_string();
        }
        String::new()
    }

    pub fn heaven_court_studio_json(&mut self, tab: &str, _sub_arg: &str) -> String {
        if self.game.sim.tutorial_state().active
            && self.game.sim.tutorial_ui_milestone("world_panel")
        {
            self.ui.revision = self.ui.revision.saturating_add(1);
        }
        let player = self.game.sim.controlled_creature();
        let (player_realm, player_karma) = player
            .and_then(|p| self.game.sim.world().get::<Cultivation>(p))
            .map_or(("mortal".to_string(), 0), |c| (c.realm.clone(), c.karma));
        let (imm_jade, spirit_stones) = player
            .and_then(|p| self.game.sim.world().get::<Wallet>(p))
            .map_or((0, 0), |w| {
                (w.count(CurrencyKind::ImmortalSpiritJade), w.count(CurrencyKind::SpiritStone))
            });
        let ov = self.game.sim.immortal_overview();
        let imm = self.game.sim.immortal_state();
        let hd = self.game.sim.heaven_depth();
        let cd = self.game.sim.celestial_diyu();
        let cur_world = imm.current_world.clone();

        let cur_size = self.game.sim.world().resource::<WorldState>().grid.width();
        let cur_h = self.game.sim.world().resource::<WorldState>().grid.height();
        let plane_clans: Vec<Value> = clans_for_plane(&cur_world)
            .into_iter()
            .map(|c| {
                let claimed = hd.claimed_heritages.iter().any(|h| h == c.heritage_id);
                let trial_done = hd.completed_clan_trials.iter().any(|id| id == c.id);
                let treasury: Vec<Value> = clan_treasury_catalog(c.id)
                    .iter()
                    .enumerate()
                    .map(|(idx, &(item_id, label, cost))| {
                        json!({
                            "idx": idx,
                            "item_id": item_id,
                            "label": label,
                            "cost": cost,
                        })
                    })
                    .collect();
                json!({
                    "id": c.id,
                    "name": c.name,
                    "hq_name": c.hq_name,
                    "heritage_id": c.heritage_id,
                    "heritage_name": c.heritage_name,
                    "heritage_desc": c.heritage_desc,
                    "claimed": claimed,
                    "trial_done": trial_done,
                    "treasury": treasury,
                    "color": format!("#{:02x}{:02x}{:02x}", c.color[0], c.color[1], c.color[2]),
                })
            })
            .collect();

        let all_planes: Vec<Value> = ImmortalPlaneLaw::ALL
            .iter()
            .map(|law| {
                let wid = law.world_id();
                let wdef = self.game.sim.content().worlds.get(wid);
                json!({
                    "id": wid,
                    "name": wdef.map_or(law.label(), |w| w.name.as_str()),
                    "law": law.physics_rule(),
                    "apex": law.apex_beast(),
                    "time_ratio": wdef.map_or(12, |w| w.time_ratio),
                    "qi_pct": wdef.map_or(250, |w| w.qi_density_percent),
                    "current": cur_world == wid,
                    "clans_count": clans_for_plane(wid).len(),
                })
            })
            .collect();

        let pool_arrivals: Vec<Value> = hd
            .pool_arrivals
            .iter()
            .map(|a| {
                json!({
                    "id": a.id,
                    "name": a.name,
                    "relation": a.relation,
                    "is_nemesis": a.is_nemesis,
                    "resolved": a.resolved,
                })
            })
            .collect();

        let disputation = if hd.exam_stage == 1 {
            let qi = (hd.exam_question_idx as usize) % CELESTIAL_DISPUTATIONS.len();
            let (q, opts, _ans) = CELESTIAL_DISPUTATIONS[qi];
            json!({
                "index": qi,
                "question": q,
                "options": opts,
            })
        } else {
            Value::Null
        };

        let dossiers: Vec<Value> = hd
            .lord_dossiers
            .iter()
            .enumerate()
            .map(|(i, d)| {
                json!({
                    "idx": i,
                    "lord_name": d.lord_name,
                    "office_id": d.office_id,
                    "ministry": d.ministry,
                    "scandal": if d.inspected { d.scandal.as_str() } else { "Sealed under Imperial Censorate Wax." },
                    "inspected": d.inspected,
                    "extorted": d.extorted,
                    "impeached": d.impeached,
                })
            })
            .collect();

        let offices: Vec<Value> = ov
            .offices
            .iter()
            .map(|(id, name, min, rank, merit_req, held)| {
                json!({
                    "id": id,
                    "name": name,
                    "ministry": min,
                    "rank": rank,
                    "merit_required": merit_req,
                    "held": held,
                })
            })
            .collect();

        let fengshen: Vec<Value> = hd
            .fengshen_appointments
            .iter()
            .map(|a| {
                json!({
                    "office_id": a.office_id,
                    "appointee_name": a.appointee_name,
                    "relation": a.relation,
                    "daily_merit_bonus": a.daily_merit_bonus,
                })
            })
            .collect();

        let shrines: Vec<Value> = hd
            .faith_shrines
            .iter()
            .map(|s| {
                json!({
                    "site_id": s.site_id,
                    "site_name": s.site_name,
                    "devotees": s.devotees,
                    "crisis": s.crisis.clone().unwrap_or_default(),
                })
            })
            .collect();

        let descent_label = match &hd.descent_mode {
            MortalDescentMode::None => "In Heaven / Standard",
            MortalDescentMode::LowerRealmAvatar { .. } => "Lower-Realm Avatar (Safe)",
            MortalDescentMode::TrueBodyUnsuppressed => "True Body (Rejection Lightning!)",
        };

        let raid_label = hd.active_raid.as_ref().map(|r| {
            format!("{:?} (Stage {}, Loot {})", r.kind, r.stage, r.loot_taken)
        }).unwrap_or_default();

        let kin: Vec<Value> = imm
            .ascended_kin
            .iter()
            .enumerate()
            .map(|(i, k)| {
                json!({
                    "idx": i,
                    "name": k.name,
                    "relation": k.relation,
                    "realm": k.realm,
                })
            })
            .collect();

        let mut out = json!({
            "ok": true,
            "tab": tab,
            "ascended": ov.ascended,
            "current_world": cur_world,
            "current_world_name": ov.current_world_name,
            "world_grid_dims": format!("{cur_size}x{cur_h}"),
            "mortal_continent_size": hd.mortal_continent_size.label(),
            "time_ratio": ov.time_ratio,
            "configured_dilation": cd.configured_time_dilation,
            "qi_density_percent": ov.qi_density_percent,
            "mortal_years_elapsed": ov.mortal_years_elapsed,
            "player_realm": player_realm,
            "player_karma": player_karma,
            "immortal_jade": imm_jade,
            "spirit_stones": spirit_stones,
            "merit": ov.merit,
            "office_label": ov.office_label,
            "faction_label": ov.faction_label,
            "purge_heat": ov.purge_heat,
            "corruption_evidence": ov.corruption_evidence,
            "quota_due_day": hd.planar_quota_due_day,
            "quota_paid": hd.planar_quota_paid,
            "quota_heat": hd.quota_enforcer_heat,
            "total_immortal_clans": IMMORTAL_CLANS.len(),
        });
        let diyu_st = self.game.sim.diyu_continuity();
        let legally_dead_exempt = sim_core::continuity::is_legally_dead_tax_exempt(self.game.sim.world());
        let banquet_active = hd.active_raid.as_ref().is_some_and(|r| {
            r.kind == sim_core::heaven_court_depth::CelestialRaidKind::MillennialPeachBanquet
        });
        let extra = json!({
            "claimed_heritages": hd.claimed_heritages,
            "apex_boss_id": apex_boss_id_for_world(&cur_world),
            "apex_bosses_slain": hd.apex_bosses_slain,
            "planes": all_planes,
            "plane_clans": plane_clans,
            "pool_arrivals": pool_arrivals,
            "exam_stage": hd.exam_stage,
            "exam_score": hd.exam_score,
            "disputation": disputation,
            "dossiers": dossiers,
            "offices": offices,
            "fengshen": fengshen,
            "ascended_kin": kin,
            "incense_power": cd.incense_power,
            "faith_fiefdoms": cd.faith_fiefdoms,
            "faith_shrines": shrines,
            "faith_shield_hp": hd.faith_shield_hp,
            "faith_shield_max": hd.faith_shield_max,
            "descent_label": descent_label,
            "rejection_strikes": hd.rejection_strikes,
            "active_raid": raid_label,
            "yaochi_heists_won": hd.yaochi_heists_won,
            "sovereign_crowned": hd.sovereign_crowned || cd.is_celestial_emperor,
            "in_diyu": cd.in_diyu_yellow_springs,
            "souls_rescued": cd.souls_rescued_book_of_life,
            "reincarnation_cycle": cd.reincarnation_cycle,
            "awakened_memory_pct": cd.awakened_memory_pct,
            "active_clan_trial": hd.active_clan_trial.as_ref().map(|t| {
                let ready = self.game.sim.is_clan_trial_ready_to_complete();
                json!({
                    "clan_id": t.clan_id,
                    "completed": t.completed,
                    "guardian_alive": !ready,
                    "guardian_sid": t.guardian_sid,
                })
            }),
            "exam_duel_alive": hd.exam_stage == 2 && !self.game.sim.is_exam_duel_ready_to_complete(),
            "completed_clan_trials": hd.completed_clan_trials,
            "immortal_branch_sect_plane": hd.immortal_branch_sect_plane,
            "relayed_mortal_roster": hd.relayed_mortal_roster,
            "field_ledger_raids_done": hd.field_ledger_raids_done,
        });
        let phase24 = json!({
            "stable_manure_mucked": hd.stable_manure_mucked,
            "cloud_stables_unlatched": hd.cloud_stables_unlatched,
            "tax_exempt_shrine_active": hd.tax_exempt_shrine_active,
            "banquet_active": banquet_active,
            "banquet_table_flipped": hd.banquet_table_flipped,
            "franchised_weasel_shrines": hd.franchised_weasel_shrines,
            "stele_graffiti_count": hd.stele_graffiti_count,
            "celestial_hr_recruiter_sent": hd.celestial_hr_recruiter_sent,
            "earth_bound_envoys_defeated": hd.earth_bound_envoys_defeated,
            "living_rescue_mode": diyu_st.living_rescue_mode,
            "sin_mirror_roasted": diyu_st.sin_mirror_roasted,
            "meng_po_bottles_taken": diyu_st.meng_po_bottles_taken,
            "legally_dead_tax_exempt": legally_dead_exempt,
            "faith_decrees_issued": hd.faith_decrees_issued,
            "active_faith_decree": hd.active_faith_decree.as_ref().map(|dec| json!({
                "kind": dec.kind,
                "title": dec.title,
                "summary": dec.summary,
                "issued_day": dec.issued_day,
                "expires_day": dec.expires_day,
            })),
            "past_life_unlocks": player.map(|p| {
                sim_core::diyu_celestial::past_life_technique_status(self.game.sim.world(), p)
                    .into_iter()
                    .enumerate()
                    .map(|(idx, (req_pct, tech_id, name, unlocked, can_unlock))| {
                        json!({
                            "idx": idx,
                            "req_pct": req_pct,
                            "tech_id": tech_id,
                            "name": name,
                            "unlocked": unlocked,
                            "can_unlock": can_unlock,
                        })
                    })
                    .collect::<Vec<_>>()
            }).unwrap_or_default(),
        });
        if let Some(dst) = out.as_object_mut() {
            for src in [extra, phase24] {
                if let Some(map) = src.as_object() {
                    for (k, v) in map {
                        dst.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        out.to_string()
    }

    pub fn heaven_court_studio_action(
        &mut self,
        _tab: &str,
        act: &str,
        arg1: i64,
        arg2: &str,
    ) -> String {
        let mut close_into_map = false;
        let res: Result<String, String> = match act {
            "travel_plane" => self.game.sim.travel_world(arg2),
            "pay_quota" => self.game.sim.heaven_court_action(HeavenCourtAction::PayFeishengJadeQuota),
            "defy_quota" => self.game.sim.heaven_court_action(HeavenCourtAction::DefyFeishengQuota),
            "spawn_pool" => self.game.sim.heaven_court_action(HeavenCourtAction::SpawnAscensionPoolArrivals),
            "recruit_kin" => self.game.sim.heaven_court_action(HeavenCourtAction::RecruitPoolKin(arg1.max(0) as u64)),
            "confront_rival" => self.game.sim.heaven_court_action(HeavenCourtAction::ConfrontPoolNemesis(arg1.max(0) as u64)),
            "spawn_apex" => {
                close_into_map = true;
                self.game.sim.heaven_court_action(HeavenCourtAction::SpawnPlanarApexBoss)
            }
            "claim_heritage" => self.game.sim.heaven_court_action(HeavenCourtAction::ClaimClanHeritage(arg2.to_string())),
            "start_clan_trial" => {
                close_into_map = true;
                self.game.sim.heaven_court_action(HeavenCourtAction::StartClanBloodlineTrial(arg2.to_string()))
            }
            "complete_clan_trial" => self.game.sim.heaven_court_action(HeavenCourtAction::CompleteClanBloodlineTrial),
            "buy_clan_treasury" => self.game.sim.heaven_court_action(HeavenCourtAction::BuyClanTreasuryItem {
                clan_id: arg2.to_string(),
                item_idx: arg1.max(0) as u8,
            }),
            "start_censor_raid" => {
                close_into_map = true;
                self.game.sim.heaven_court_action(HeavenCourtAction::StartCensorateFieldRaid(arg1.max(0) as u8))
            }
            "found_immortal_sect" => {
                let sname = if arg2.trim().is_empty() { None } else { Some(arg2.trim().to_string()) };
                self.game.sim.heaven_court_action(HeavenCourtAction::FoundImmortalBranchSect { name: sname })
            }
            "relay_mortal_roster" => {
                close_into_map = true;
                self.game.sim.heaven_court_action(HeavenCourtAction::PullMortalRosterUpward)
            }
            "start_exam" => self.game.sim.heaven_court_action(HeavenCourtAction::StartTwoStageCelestialExam),
            "answer_exam" => self.game.sim.heaven_court_action(HeavenCourtAction::AnswerCelestialDisputation(arg1.clamp(0, 2) as u8)),
            "complete_duel" => self.game.sim.heaven_court_action(HeavenCourtAction::CompleteExamDuel),
            "claim_office" => self.game.sim.claim_court_office(arg2),
            "pledge_faction" => self.game.sim.pledge_court_faction(arg2),
            "ministry_thunder" => self.game.sim.heaven_court_action(HeavenCourtAction::MinistryExtinctionThunder(
                if arg2.is_empty() { "Black Wind Stronghold".to_string() } else { arg2.to_string() },
            )),
            "ministry_vein_bless" => self.game.sim.heaven_court_action(HeavenCourtAction::MinistryAlterMortalVein {
                province_idx: arg1.max(0) as u8,
                bless: true,
            }),
            "ministry_vein_curse" => self.game.sim.heaven_court_action(HeavenCourtAction::MinistryAlterMortalVein {
                province_idx: arg1.max(0) as u8,
                bless: false,
            }),
            "summon_tianbing" => {
                close_into_map = true;
                self.game.sim.heaven_court_action(HeavenCourtAction::MinistrySummonTianbing)
            }
            "inspect_dossier" => self.game.sim.heaven_court_action(HeavenCourtAction::CensorInspectDossier(arg1.max(0) as u8)),
            "extort_lord" => self.game.sim.heaven_court_action(HeavenCourtAction::CensorExtortLord(arg1.max(0) as u8)),
            "impeach_lord" => self.game.sim.heaven_court_action(HeavenCourtAction::CensorImpeachAndSeizeOffice(arg1.max(0) as u8)),
            "appoint_fengshen" => self.game.sim.heaven_court_action(HeavenCourtAction::AppointFengshenKin {
                office_id: if arg2.is_empty() { "thunder_patrol_envoy".to_string() } else { arg2.to_string() },
                kin_idx: arg1.max(0) as usize,
            }),
            "bribe_censor" => self.game.sim.court_corruption_action(CourtCorruptionAction::BribeCensorAuditor),
            "consecrate_shrine" => self.game.sim.heaven_court_action(HeavenCourtAction::ConsecrateMortalSiteShrine(arg1.max(0) as u16)),
            "miracle_shrine" => self.game.sim.heaven_court_action(HeavenCourtAction::CastShrineMiracle {
                site_id: arg1.max(0) as u16,
                kind: 0,
            }),
            "spend_xianghuo" => self.game.sim.heaven_court_action(HeavenCourtAction::SpendXianghuoPower(arg1.clamp(0, 2) as u8)),
            "descend_avatar" => {
                close_into_map = true;
                self.game.sim.heaven_court_action(HeavenCourtAction::DescendToMortalJianghu { as_avatar: true })
            }
            "descend_true_body" => {
                close_into_map = true;
                self.game.sim.heaven_court_action(HeavenCourtAction::DescendToMortalJianghu { as_avatar: false })
            }
            "ascend_return" => {
                close_into_map = true;
                self.game.sim.heaven_court_action(HeavenCourtAction::AscendBackFromMortalVisit)
            }
            "enter_yaochi_heist" => {
                close_into_map = true;
                self.game.sim.heaven_court_action(HeavenCourtAction::EnterYaochiBaguaHeistMap)
            }
            "loot_vault" => self.game.sim.heaven_court_action(HeavenCourtAction::LootCelestialVaultFixture),
            "enter_lingxiao_gauntlet" => {
                close_into_map = true;
                self.game.sim.heaven_court_action(HeavenCourtAction::EnterLingxiaoThroneGauntlet)
            }
            "exit_raid" => {
                close_into_map = true;
                self.game.sim.heaven_court_action(HeavenCourtAction::ExitCelestialRaidMap)
            }
            "peach_banquet" => self.game.sim.celestial_diyu_action(CelestialDiyuAction::AttendMillennialPeachBanquet),
            "set_dilation" => self.game.sim.celestial_diyu_action(CelestialDiyuAction::SetCrossWorldTimeDilation(arg1.clamp(12, 60) as u8)),
            "diyu_rescue" => self.game.sim.celestial_diyu_action(CelestialDiyuAction::DescendYellowSpringsSoulRescue),
            "diyu_reincarnate" => {
                close_into_map = true;
                self.game.sim.celestial_diyu_action(CelestialDiyuAction::ReincarnateWithSealedMemories)
            }
            "awaken_past_life_tech" => self
                .game
                .sim
                .celestial_diyu_action(CelestialDiyuAction::AwakenPastLifeTechnique(arg1.clamp(0, 3) as u8)),
            "issue_faith_decree" => self
                .game
                .sim
                .heaven_court_action(HeavenCourtAction::IssueCrossWorldFaithDecree(arg1.clamp(0, 3) as u8)),
            "muck_stables" => self.game.sim.muck_cloud_stables(),
            "unlatch_stables" => {
                close_into_map = true;
                self.game.sim.unlatch_cloud_stables()
            }
            "claim_tax_exempt" => self.game.sim.claim_tax_exempt_shrine(),
            "enter_peach_banquet" => {
                close_into_map = true;
                self.game.sim.enter_peach_banquet_hall()
            }
            "banquet_seating" => self.game.sim.banquet_sabotage_action("seating"),
            "banquet_spike" => self.game.sim.banquet_sabotage_action("spike_nectar"),
            "banquet_flip_table" => {
                close_into_map = true;
                self.game.sim.banquet_sabotage_action("flip_table")
            }
            "shrine_suplex_weasel" => {
                close_into_map = true;
                self.game.sim.resolve_fake_god_shrine(arg1.max(0) as u16, false)
            }
            "shrine_franchise_weasel" => self.game.sim.resolve_fake_god_shrine(arg1.max(0) as u16, true),
            "enter_living_diyu" => {
                close_into_map = true;
                self.game.sim.enter_living_diyu_jailbreak()
            }
            "bribe_diyu_joss" => self.game.sim.bribe_diyu_warden_joss(),
            "bottle_meng_po" => self.game.sim.bottle_meng_po_soup(),
            "spilled_sleeve_reincarnate" => {
                close_into_map = true;
                self.game.sim.death_drink_meng_po_spilled_sleeve()
            }
            "zen_glare_exam" => self.game.sim.heaven_court_action(HeavenCourtAction::AnswerCelestialDisputation(9)),
            _ => Err(format!("Unknown Heaven/Court action: {act}")),
        };

        match res {
            Ok(msg) => {
                self.game.revision += 1;
                if close_into_map {
                    self.game.generation += 1;
                }
                self.ui.revision = self.ui.revision.saturating_add(1);
                json!({
                    "ok": true,
                    "message": msg,
                    "close_into_map": close_into_map,
                })
                .to_string()
            }
            Err(err) => json!({ "ok": false, "message": err, "close_into_map": false }).to_string(),
        }
    }
}
