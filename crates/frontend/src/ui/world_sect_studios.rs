//! Phase 7 (`v0.5.30`): Split-Pane Visual Studios for Sect & Tournament (`F6`),
//! All-Faction War-Table (`W`), Imperial Court & *Jinshi* Exam (`I`),
//! Ecology, `2×2` Yao-King & *Bagua* Divination (`E`), plus Dockable Architect Palette (`F9`).

use crate::input::Frontend;
use crate::ui::{InputMode, PanelKind};
use serde_json::{Value, json};
use sim_core::components::{BuildKind, Inventory, ItemInstance, ItemKind, StableId, Wallet};
use sim_core::ecology_phenomena::PhenomenaAction;
use sim_core::faction_wars::WarDiplomacyAction;
use sim_core::grid::GridPos;
use sim_core::mortal_empire::{ImperialAction, JINSHI_QUESTIONS};
use sim_core::sect::SectState;
use sim_core::sect_politics::{SectPeak, SectPoliticsAction, SectPoliticsState};
use sim_core::worldgen::ClimateProvince;

impl Frontend {
    /// Intercepts Phase 7 former `1–9` text modals so Godot opens the graphical split-pane studio instead.
    pub fn take_intercepted_phase7_modal(&mut self) -> String {
        let hit = match self.ui.mode {
            InputMode::Modal(PanelKind::SectOverview) => Some("sect"),
            InputMode::Modal(PanelKind::FactionDiplomacy) => Some("wars"),
            InputMode::Modal(PanelKind::ImperialCourt) => Some("empire"),
            InputMode::Modal(PanelKind::EcologyDivination) => Some("ecology"),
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

    /// Unified JSON payload for `WorldSectStudiosUI` (`"sect"`, `"wars"`, `"empire"`, `"ecology"`).
    pub fn world_sect_studio_json(&mut self, tab: &str, sub_arg: &str) -> String {
        if self.game.sim.tutorial_state().active {
            let changed = match tab {
                "empire" | "ecology" | "wars" => self.game.sim.tutorial_ui_milestone("world_panel"),
                _ => {
                    let a = self.game.sim.tutorial_ui_milestone("social_panel");
                    let b = self.game.sim.tutorial_ui_milestone("sect_panel");
                    a || b
                }
            };
            if changed {
                self.ui.revision = self.ui.revision.saturating_add(1);
            }
        }
        match tab {
            "wars" => self.war_table_json(sub_arg),
            "empire" => self.imperial_court_json(),
            "ecology" => self.ecology_studio_json(sub_arg),
            _ => self.sect_hall_json(),
        }
    }

    /// Execute an action inside `WorldSectStudiosUI`.
    pub fn world_sect_studio_action(&mut self, tab: &str, act: &str, arg1: i64, arg2: &str) -> String {
        let zone_before = self.game.sim.zone_name().to_string();
        let mut extra = Value::Null;
        let res: Result<String, String> = match tab {
            "sect" => match act {
                "start_tournament" => self.game.sim.sect_politics_act(SectPoliticsAction::StartGrandTournament),
                "fight_bout" => self.game.sim.sect_politics_act(SectPoliticsAction::FightTournamentBout),
                "promote_rank" => self.game.sim.sect_politics_act(SectPoliticsAction::PromoteRank),
                "pay_extortion" => self.game.sim.sect_politics_act(SectPoliticsAction::PayExtortion),
                "defy_bully" => self.game.sim.sect_politics_act(SectPoliticsAction::DefyBully),
                "frame_elder" => self.game.sim.sect_politics_act(SectPoliticsAction::FrameRivalElder(arg1.clamp(0, 2) as u8)),
                "marriage" => self.game.sim.sect_politics_act(SectPoliticsAction::PoliticalMarriage),
                "coup" => self.game.sim.sect_politics_act(SectPoliticsAction::LaunchSuccessionCoup),
                "defect" => self.game.sim.sect_politics_act(SectPoliticsAction::DefectBreakaway),
                "study_floor" => self.game.sim.sect_politics_act(SectPoliticsAction::StudyScriptureFloor(arg1.clamp(1, 5) as u8)),
                "asura" => self.game.sim.sect_politics_act(SectPoliticsAction::EmbraceMadMonkAsura),
                "contest_budget" => {
                    let peak = SectPeak::ALL[(arg1.max(0) as usize) % SectPeak::ALL.len()];
                    self.game.sim.contest_peak_budget(peak)
                }
                _ => Err(format!("Unknown sect action: {act}")),
            },
            "wars" => match act {
                "escort_caravan" => self.game.sim.war_diplomacy_action(WarDiplomacyAction::DispatchOrEscortCaravan),
                "intercept_caravan" => self.game.sim.war_diplomacy_action(WarDiplomacyAction::InterceptRivalCaravan),
                "caravan_escort_skirmish" => {
                    match sim_core::biaoju_caravan::enter_biaoju_ambush_skirmish(&mut self.game.sim) {
                        Ok(msg) => {
                            extra = json!({ "close_into_map": true });
                            Ok(msg)
                        }
                        Err(_) => self.game.sim.war_diplomacy_action(WarDiplomacyAction::DispatchOrEscortCaravan),
                    }
                }
                "siege_attack" => self.game.sim.war_diplomacy_action(WarDiplomacyAction::LaunchMountainGateSiege(false)),
                "siege_defend" => self.game.sim.war_diplomacy_action(WarDiplomacyAction::LaunchMountainGateSiege(true)),
                "siege_wave" => self.game.sim.war_diplomacy_action(WarDiplomacyAction::AdvanceSiegeWave),
                "spotlight_atlas" | "alliance" | "nap" | "marriage" | "declare_war" | "tribute" => {
                    match self.game.sim.faction_war_action_by_slug(arg2, act) {
                        Ok(msg) if msg.starts_with("SPOTLIGHT:") => {
                            let rest = msg.trim_start_matches("SPOTLIGHT:");
                            let mut parts = rest.splitn(2, ':');
                            let coords = parts.next().unwrap_or("0,0");
                            let name = parts.next().unwrap_or("Stronghold");
                            let mut xy = coords.split(',');
                            let x = xy.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
                            let y = xy.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
                            extra = json!({ "spotlight": { "x": x, "y": y, "name": name } });
                            Ok(format!("Spotlighted [{name}] at [{x},{y}] on Continental Atlas."))
                        }
                        other => other,
                    }
                }
                _ => Err(format!("Unknown war-table action: {act}")),
            },
            "empire" => match act {
                "start_exam" => self.game.sim.imperial_action(ImperialAction::StartJinshiExam),
                "answer_exam" => self.game.sim.imperial_action(ImperialAction::AnswerJinshiQuestion(arg1.clamp(0, 2) as u8)),
                "quick_exam" => self.game.sim.imperial_action(ImperialAction::TakeImperialExam),
                "enlist_mil" => self.game.sim.imperial_action(ImperialAction::EnlistOrPromoteMilitary),
                "toggle_formation" => self.game.sim.imperial_action(ImperialAction::ToggleWarFormation),
                "police_rogues" => self.game.sim.imperial_action(ImperialAction::PoliceRogueCultivators),
                "back_prince" => self.game.sim.imperial_action(ImperialAction::BackPrince(arg1.clamp(0, 2) as u8)),
                "curb_eunuchs" => self.game.sim.imperial_action(ImperialAction::CurbEunuchsAndConsorts),
                "preceptor" => self.game.sim.imperial_action(ImperialAction::BecomeStatePreceptor),
                "suppress_rebel" => self.game.sim.imperial_action(ImperialAction::SuppressRebellion),
                "usurp" => self.game.sim.imperial_action(ImperialAction::UsurpDragonThrone),
                "exam_whisper" => self.game.sim.jinshi_exam_trick("whisper"),
                "exam_bribe_wine" => self.game.sim.jinshi_exam_trick("bribe_wine"),
                "exam_zen_glare" => self.game.sim.jinshi_exam_trick("zen_glare"),
                "exam_awful_poem" => self.game.sim.jinshi_exam_trick("awful_poem"),
                "decree_qi_tax" => self.game.sim.issue_imperial_special_decree("qi_tax_sect", arg2),
                "decree_citizenship" => self.game.sim.issue_imperial_special_decree("species_citizenship", arg2),
                "xinmo_throne_edict" => self.game.sim.issue_heart_demon_throne_edict(arg1.clamp(0, 2) as u8),
                "issue_warrant" => self.game.sim.issue_jinyiwei_warrant(),
                "enforce_warrant" => self.game.sim.resolve_jinyiwei_warrant(false),
                "settle_warrant" => self.game.sim.resolve_jinyiwei_warrant(true),
                "pin_warrant" => match self.game.sim.mortal_empire().active_jinyiwei_warrant.clone() {
                    Some(w) => {
                        extra = json!({ "spotlight": { "x": w.x, "y": w.y, "name": w.target_name } });
                        Ok(format!("Pinned Jinyiwei warrant target [{}] at [{},{}] on Continental Atlas.", w.target_name, w.x, w.y))
                    }
                    None => Err("No active Jinyiwei warrant to pin.".to_string()),
                },
                "review_memorial" => {
                    if sim_core::mortal_empire::trigger_imperial_memorial(self.game.sim.world_mut(), true) {
                        extra = json!({ "close_into_map": true });
                        Ok("An urgent Imperial Memorial scroll is unrolled before you.".to_string())
                    } else {
                        Err("Resolve your current encounter popup before opening another memorial.".to_string())
                    }
                }
                "enter_palace" => match self.game.sim.enter_jade_palace() {
                    Ok(msg) => {
                        extra = json!({ "close_into_map": true });
                        Ok(msg)
                    }
                    Err(e) => Err(e),
                },
                "exit_palace" => match self.game.sim.exit_jade_palace() {
                    Ok(msg) => {
                        extra = json!({ "close_into_map": true });
                        Ok(msg)
                    }
                    Err(e) => Err(e),
                },
                "quell_coup" => self.game.sim.quell_palace_coup(),
                _ => Err(format!("Unknown imperial action: {act}")),
            },
            "ecology" => match act {
                "migrate_tide" => self.game.sim.ecology_action(PhenomenaAction::MigrateAndCheckBeastTide(arg1.clamp(0, 5) as u8)),
                "spawn_yao_king" => self.game.sim.ecology_action(PhenomenaAction::ChallengeYaoKingHerald(arg1.clamp(0, 5) as u8)),
                "evolve_familiar" => self.game.sim.studio_evolve_familiar(),
                "cross_breed" => self.game.sim.studio_cross_breed_herbs(),
                "hunt_flame" => self.game.sim.studio_fuse_flame(),
                "ghost_market" => self.game.sim.studio_buy_ghost_market_ware(if arg2.is_empty() { "venom_larva" } else { arg2 }),
                "mirage_city" | "anomaly" | "meteor" | "mijing" => {
                    let kind = match act {
                        "mirage_city" => "mirage",
                        other => other,
                    };
                    match self.game.sim.chart_timed_phenomenon(kind) {
                        Ok(msg) if msg.starts_with("SPOTLIGHT:") => {
                            let rest = msg.trim_start_matches("SPOTLIGHT:");
                            let mut parts = rest.splitn(2, ':');
                            let coords = parts.next().unwrap_or("0,0");
                            let name = parts.next().unwrap_or("Wonder");
                            let mut xy = coords.split(',');
                            let x = xy.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
                            let y = xy.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
                            extra = json!({ "spotlight": { "x": x, "y": y, "name": name } });
                            Ok(format!("Pinned {name} at [{x},{y}] on the Continental Atlas. Travel there on foot to explore it."))
                        }
                        other => other,
                    }
                }
                "divine_clean" => self.game.sim.ecology_action(PhenomenaAction::CastHexagramDivination(false)),
                "divine_overreach" => self.game.sim.ecology_action(PhenomenaAction::CastHexagramDivination(true)),
                "cook_flame" => self.game.sim.cook_with_heavenly_flame(),
                "select_flame" => self.game.sim.select_active_flame(arg1.max(0) as usize),
                "ghost_barter" => self.game.sim.ghost_market_weird_barter(arg2),
                "translate_beast" => self.game.sim.translate_nearby_beast(),
                "gu_pit" => self.game.sim.enter_gu_pit_match(arg1.max(10) as u64, arg2 == "spike"),
                _ => Err(format!("Unknown ecology action: {act}")),
            },
            _ => Err(format!("Unknown studio tab: {tab}")),
        };
        if res.is_ok() && self.game.sim.zone_name() != zone_before {
            self.game.generation += 1;
        }
        self.game.revision += 1;
        self.ui.revision = self.ui.revision.saturating_add(1);
        match res {
            Ok(msg) => json!({ "ok": true, "message": msg, "extra": extra }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }

    /// 96x96 3-state faction leader portrait bytes for the All-Faction War-Table.
    pub fn world_sect_portrait_rgba(&mut self, faction_slug: &str) -> (u32, u32, Vec<u8>) {
        let Some(style) = self.game.sim.content().portrait_style.as_ref() else {
            return (96, 96, Vec::new());
        };
        let palette = style.palette.clone();
        let rep = self.game.sim.world().resource::<sim_core::social::Reputation>().get(faction_slug);
        let seed = self.game.sim.seed()
            ^ faction_slug.bytes().fold(0x517cc1b727220a95u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64));
        let mut rng = sim_core::rng::SimRng::derive(seed, sim_core::rng::streams::PERSONA);
        let persona = sim_core::components::Persona {
            sex: if seed & 1 == 0 { sim_core::components::Sex::Male } else { sim_core::components::Sex::Female },
            age: 34 + (seed % 28) as u32,
        };
        let Some(mut portrait) = sim_core::portrait::generate(self.game.sim.content(), persona, &mut rng) else {
            return (96, 96, Vec::new());
        };
        let is_custom = {
            let s = self.game.sim.world().resource::<SectState>();
            s.founded && faction_slug == s.faction
        };
        let known = rep.abs() >= 10
            || matches!(
                faction_slug,
                "azure_cloud_sect" | "mortal_imperial_court" | "emerald_market" | "willow_ford"
            )
            || is_custom;
        let masked = !known
            && (faction_slug.contains("shadow")
                || faction_slug.contains("bandit")
                || faction_slug.contains("night")
                || faction_slug.contains("crimson")
                || faction_slug.contains("lotus"));
        let silhouette = !known && !masked;
        if masked {
            let m_id = if self.game.sim.content().portrait_parts.contains_key("mask_iron_demon") {
                "mask_iron_demon"
            } else {
                "mask_silk_veil"
            };
            if let Some(pos) = portrait.parts.iter().position(|pid| {
                self.game
                    .sim
                    .content()
                    .portrait_parts
                    .get(pid)
                    .is_some_and(|d| d.slot == sim_core::content::PortraitSlot::FaceMask)
            }) {
                portrait.parts[pos] = m_id.to_string();
            } else {
                portrait.parts.push(m_id.to_string());
            }
        }
        let Some(base) = sim_core::portrait::compose(self.game.sim.content(), &portrait, Some(persona), &[]) else {
            return (96, 96, Vec::new());
        };
        let final_img = if silhouette {
            sim_core::portrait::to_unknown_silhouette(self.game.sim.content(), &base)
        } else {
            base
        };
        (final_img.size, final_img.size, final_img.to_rgba(&palette))
    }

    fn sect_hall_json(&self) -> String {
        let pol = self.game.sim.world().resource::<SectPoliticsState>();
        let peaks: Vec<Value> = pol
            .peaks
            .iter()
            .enumerate()
            .map(|(i, p)| {
                json!({
                    "idx": i,
                    "label": p.peak.label(),
                    "dao": p.peak.dao_focus(),
                    "master": p.master_name,
                    "vein_share": p.spirit_vein_share,
                    "influence": p.influence,
                    "favor": p.player_favor,
                    "is_mine": p.peak == pol.peak,
                })
            })
            .collect();
        let bouts: Vec<Value> = pol
            .tournament
            .bouts
            .iter()
            .map(|b| {
                json!({
                    "round": b.round,
                    "label": b.round_label,
                    "opponent": b.opponent_name,
                    "peak": b.opponent_peak.label(),
                    "defeated": b.defeated,
                    "is_current": pol.tournament.active && pol.tournament.current_round == b.round,
                })
            })
            .collect();
        let custom = self.game.sim.world().resource::<SectState>();
        json!({
            "ok": true,
            "enrolled": pol.enrolled_faction.is_some(),
            "sect_name": if pol.enrolled_faction.is_some() { pol.enrolled_name.clone() } else { "Unaligned Wanderer".into() },
            "rank": pol.rank.label(),
            "peak": pol.peak.label(),
            "merit": pol.merit,
            "doctrine": pol.doctrine.label(),
            "patriarch": pol.patriarch_name,
            "clearance": pol.rank.pavilion_clearance(),
            "precepts_active": pol.precepts_active,
            "precept_violations": pol.precept_violations,
            "mad_monk_asura": pol.mad_monk_asura,
            "custom_sect_founded": custom.founded,
            "custom_sect_name": custom.name,
            "peaks": peaks,
            "rivals": pol.rival_elders,
            "tournament": {
                "active": pol.tournament.active,
                "current_round": pol.tournament.current_round,
                "championships_won": pol.tournament.championships_won,
                "bouts": bouts,
            },
            "log": pol.politics_log.iter().rev().take(6).cloned().collect::<Vec<_>>(),
        })
        .to_string()
    }

    fn war_table_json(&self, filter_kind: &str) -> String {
        let ws = self.game.sim.world_state();
        let dip = self.game.sim.diplomacy();
        let rep = self.game.sim.world().resource::<sim_core::social::Reputation>();
        let pol = self.game.sim.world().resource::<SectPoliticsState>();
        let sect = self.game.sim.world().resource::<SectState>();
        let player_fac = if sect.founded && !sect.faction.is_empty() {
            sect.faction.clone()
        } else {
            pol.enrolled_faction.clone().unwrap_or_else(|| "jianghu".to_string())
        };

        let mut rows: Vec<Value> = Vec::new();
        for (slug, f) in &ws.factions {
            let is_major = matches!(
                slug.as_str(),
                "azure_cloud_sect" | "emerald_market" | "mortal_imperial_court" | "willow_ford" | "black_wind_bandits" | "undead"
            );
            let is_custom = sect.founded && slug == &sect.faction;
            let cat = if is_custom {
                "custom"
            } else if is_major {
                "major"
            } else {
                "minor"
            };
            if filter_kind == "major" && cat != "major" && cat != "custom" {
                continue;
            }
            if filter_kind == "minor" && cat != "minor" {
                continue;
            }
            let site_count = ws.sites.iter().filter(|s| s.faction == *slug).count();
            let treaty = dip
                .pacts
                .iter()
                .find(|p| {
                    (p.faction_a == player_fac && p.faction_b == *slug)
                        || (p.faction_b == player_fac && p.faction_a == *slug)
                })
                .map_or("Neutral", |p| p.kind.label());
            let reveal = if rep.get(slug).abs() >= 10 || is_major || is_custom {
                "Known"
            } else if slug.contains("shadow") || slug.contains("bandit") {
                "Masked"
            } else {
                "Silhouette"
            };
            rows.push(json!({
                "slug": slug,
                "name": f.name,
                "category": cat,
                "power": f.power,
                "reputation": rep.get(slug),
                "sites": site_count,
                "treaty": treaty,
                "portrait_state": reveal,
                "has_site": site_count > 0,
            }));
        }
        rows.sort_by(|a, b| {
            let ca = a["category"].as_str().unwrap_or("minor");
            let cb = b["category"].as_str().unwrap_or("minor");
            let rank = |c: &str| match c { "custom" => 0, "major" => 1, _ => 2 };
            rank(ca)
                .cmp(&rank(cb))
                .then_with(|| b["power"].as_i64().unwrap_or(0).cmp(&a["power"].as_i64().unwrap_or(0)))
        });

        let caravans: Vec<Value> = dip
            .caravans
            .iter()
            .filter(|c| !c.arrived && !c.intercepted)
            .map(|c| {
                json!({
                    "id": c.id,
                    "route": c.route_label,
                    "stones": c.cargo_stones,
                    "copper": c.cargo_copper,
                    "days_left": c.days_left,
                    "escorted": c.escorted,
                })
            })
            .collect();
        let siege = dip.active_siege.as_ref().map(|s| {
            json!({
                "site": s.site_name,
                "defending": s.defending,
                "wave": s.wave,
                "max_waves": s.max_waves,
                "enemy_strength": s.enemy_strength,
                "array_power": s.defense_arrays_power,
            })
        });
        json!({
            "ok": true,
            "player_faction": player_fac,
            "total_factions": ws.factions.len(),
            "sites_captured": dip.sites_captured,
            "sieges_won": dip.sieges_won,
            "factions": rows,
            "caravans": caravans,
            "active_siege": siege,
        })
        .to_string()
    }

    fn imperial_court_json(&self) -> String {
        let emp = self.game.sim.mortal_empire();
        let princes: Vec<Value> = emp
            .princes
            .iter()
            .map(|p| {
                json!({
                    "id": p.id,
                    "name": p.name,
                    "clique": p.clique,
                    "influence": p.influence,
                    "backed": p.backed_by_player,
                })
            })
            .collect();
        let exam_json = emp.active_exam.as_ref().map(|sess| {
            let qi = sess.question_indices[(sess.current_step as usize).min(2)] as usize;
            let (prompt, choices, _) = JINSHI_QUESTIONS[qi % JINSHI_QUESTIONS.len()];
            json!({
                "step": sess.current_step + 1,
                "correct": sess.correct_answers,
                "prompt": prompt,
                "choices": choices,
            })
        });
        json!({
            "ok": true,
            "dynasty": emp.dynasty_name,
            "emperor": emp.emperor_name,
            "dragon_qi": emp.dragon_qi,
            "civil_rank": emp.civil_rank.label(),
            "military_rank": emp.military_rank.label(),
            "merit": emp.imperial_merit,
            "war_formation": emp.war_formation_active,
            "is_preceptor": emp.is_state_preceptor,
            "is_emperor": emp.player_is_emperor,
            "eunuchs": emp.eunuch_influence,
            "ministries": emp.ministries_influence,
            "jinyiwei": emp.jinyiwei_terror,
            "consorts": emp.consort_influence,
            "unrest": emp.rebellion_unrest,
            "palace_coup_active": emp.palace_coup_active,
            "palace_longqi_suppressed": emp.palace_longqi_suppressed,
            "in_jade_palace": self.game.sim.in_jade_palace(),
            "warrants_enforced": emp.warrants_enforced,
            "active_warrant": emp.active_jinyiwei_warrant.as_ref().map(|w| json!({
                "id": w.id,
                "target": w.target_name,
                "charge": w.charge,
                "site": w.target_site,
                "x": w.x,
                "y": w.y,
                "reward_copper": w.reward_copper,
                "reward_merit": w.reward_merit,
                "issued_day": w.issued_day,
            })),
            "exams_passed": emp.exams_passed,
            "active_exam": exam_json,
            "princes": princes,
            "edicts": emp.edicts_log.iter().rev().take(6).cloned().collect::<Vec<_>>(),
            "active_species_citizenship": emp.active_species_citizenship,
            "taxed_sect_faction": emp.taxed_sect_faction,
            "heart_demon_throne_coup": emp.heart_demon_throne_coup,
            "legally_dead_exempt": sim_core::continuity::is_legally_dead_tax_exempt(self.game.sim.world()),
            "has_mute_vow": self.game.sim.world().iter_entities().find(|e| e.contains::<sim_core::components::DirectPlayerControl>()).and_then(|e| e.get::<sim_core::destiny::DestinyFate>()).is_some_and(|f| f.has_flaw("mute_vow")),
        })
        .to_string()
    }

    fn ecology_studio_json(&self, _sub: &str) -> String {
        let eco = self.game.sim.ecology();
        let provs: Vec<Value> = eco
            .provinces
            .iter()
            .enumerate()
            .map(|(i, p)| {
                json!({
                    "idx": i,
                    "name": p.province.name(),
                    "population": p.beast_population,
                    "flux": p.migration_flux,
                    "tide_active": p.beast_tide_active,
                })
            })
            .collect();
        let _ = ClimateProvince::ALL;
        let familiar = eco.mount_familiar.as_ref().map(|f| {
            json!({
                "name": f.name,
                "stage": f.stage,
                "bonus": f.combat_bonus,
            })
        });
        let mut out = json!({
            "ok": true,
            "active_tide": eco.active_beast_tide_province.map(|p| p.name()),
            "tides_repelled": eco.tides_repelled,
            "active_yao_king_sid": eco.active_yao_king_sid,
            "timed_sites": eco.timed_sites.iter().map(|t| json!({
                "site_id": t.site_id,
                "kind": t.kind,
                "title": t.title,
                "province": t.province.name(),
                "x": t.x,
                "y": t.y,
                "expires_day": t.expires_day,
            })).collect::<Vec<_>>(),
            "is_night": self.game.sim.world().resource::<sim_core::systems::GameTime>().time_of_day() == sim_core::systems::TimeOfDay::Night,
            "provinces": provs,
            "familiar": familiar,
            "mutant_strains": eco.mutant_strains_bred,
            "flames": eco.tamed_flames,
            "ghost_market_open": eco.ghost_market_open,
            "ghost_trades": eco.ghost_market_trades,
            "mirage_province": eco.mirage_city_province.name(),
            "anomaly_depth": eco.anomaly_zone_depth,
            "meteor_days": eco.active_meteor_days_left,
            "meteors_harvested": eco.meteors_harvested,
            "mijing": {
                "name": eco.mijing.realm_name,
                "stage": eco.mijing.stage,
                "rivals": eco.mijing.rivals_remaining,
                "relics": eco.mijing.relics_claimed,
            },
            "hexagram": {
                "lines": eco.last_hexagram_lines,
                "name": eco.last_hexagram_name,
                "omen": eco.last_hexagram_omen,
                "foresight": eco.divination_foresight,
                "backlash": eco.tianji_backlash_count,
                "lifespan_lost": eco.tianji_lifespan_lost_years,
            }
        });
        if let Some(m) = out.as_object_mut() {
            let cur_day = self.game.sim.world().resource::<sim_core::systems::GameTime>().day() as u32;
            let na = self.game.sim.world().resource::<sim_core::natal_alchemy::NatalAlchemyState>();
            m.insert("active_flame_idx".into(), json!(eco.active_flame_idx));
            m.insert("flame_jealousy".into(), json!(eco.flame_jealousy));
            m.insert("hearth_hijacks".into(), json!(eco.hearth_hijacks));
            m.insert("shadow_mortgaged".into(), json!(eco.shadow_mortgaged_until_day >= cur_day && eco.shadow_mortgaged_until_day > 0));
            m.insert("active_hexagram_idx".into(), json!(eco.active_hexagram_idx));
            m.insert("gu_pit_wins".into(), json!(na.gu_pit_wins));
            m.insert("gu_pit_losses".into(), json!(na.gu_pit_losses));
            m.insert("gu_pit_last_log".into(), json!(na.gu_pit_last_log));
        }
        out.to_string()
    }

    /// Dockable `ArchitectPaletteUI` (`F9`) snapshot + live hover Feng Shui delta preview.
    pub fn architect_palette_json(&mut self, category: &str, arg: &str, hover_x: i32, hover_y: i32) -> String {
        let Some(player) = self.game.sim.player().or_else(|| self.game.sim.patriarch_entity()) else {
            return json!({ "ok": false, "message": "No active protagonist." }).to_string();
        };
        let planks = sim_core::crafts::count_inventory_item(self.game.sim.world(), player, "timber_plank");
        let stones = sim_core::crafts::count_inventory_item(self.game.sim.world(), player, "cut_stone_block");
        let jade = sim_core::crafts::count_inventory_item(self.game.sim.world(), player, "polished_jade_slab");
        let copper = self.game.sim.world().get::<Wallet>(player).map_or(0, |w| w.total_copper_value());
        let (deed, vein_tier, cur_ox, cur_oy, last_harvest_day, cur_day, res_elem, res_tier, estates) = {
            let ws = self.game.sim.world_state();
            let pos = ws.player_overworld_pos();
            let cur_day = (self.game.sim.world().resource::<sim_core::systems::GameTime>().day() as u32).max(1);
            let mut coords = std::collections::BTreeSet::new();
            for &c in &ws.deeded_cells {
                coords.insert(c);
            }
            for &(x, y, _) in &ws.dongfu_parcels {
                coords.insert((x, y));
            }
            for &(x, y, _) in &ws.dongfu_vein_tiers {
                coords.insert((x, y));
            }
            let mut est_list: Vec<Value> = coords
                .into_iter()
                .map(|(x, y)| {
                    let vt = sim_core::dongfu::dongfu_vein_tier_at(ws, x, y);
                    let vn = sim_core::dongfu::dongfu_vein_spec(vt).map_or("Dormant Earth", |s| s.name);
                    let juris = sim_core::dongfu::jurisdiction_at(ws, x, y)
                        .map_or_else(|| "Unclaimed Wilds".to_string(), |(_, nm, _)| nm);
                    json!({
                        "x": x,
                        "y": y,
                        "is_here": (x, y) == pos,
                        "deeded": ws.deeded_cells.contains(&(x, y)),
                        "builds": sim_core::dongfu::parcel_build_count(ws, x, y),
                        "vein_tier": vt,
                        "vein_name": vn,
                        "jurisdiction": if ws.deeded_cells.contains(&(x, y)) { "Private Deeded Estate".to_string() } else { juris },
                    })
                })
                .collect();
            est_list.sort_by_key(|v| (v["y"].as_i64().unwrap_or(0), v["x"].as_i64().unwrap_or(0)));
            let res_pair = sim_core::dongfu::dongfu_elemental_resonance(self.game.sim.world(), player);
            (
                ws.deeded_cells.contains(&pos),
                sim_core::dongfu::dongfu_vein_tier_at(ws, pos.0, pos.1),
                pos.0,
                pos.1,
                sim_core::dongfu::dongfu_vein_last_harvest_at(ws, pos.0, pos.1),
                cur_day,
                res_pair.map(|(e, _)| e.label().to_string()).unwrap_or_default(),
                res_pair.map_or(0, |(_, t)| t),
                est_list,
            )
        };
        let vein_spec = sim_core::dongfu::dongfu_vein_spec(vein_tier);
        let next_vein = sim_core::dongfu::dongfu_vein_spec(vein_tier + 1);
        let vein_daily_yield = vein_spec.map_or(0, |s| s.daily_copper_yield);
        let vein_accrued_days = if vein_tier >= 1 {
            cur_day.saturating_sub(last_harvest_day).min(7)
        } else {
            0
        };
        let vein_accrued_copper = vein_daily_yield.saturating_mul(vein_accrued_days as u64);
        let ppos = self.game.sim.world().get::<GridPos>(player).copied().unwrap_or_default();
        let cur_fs = self.game.sim.feng_shui_at(ppos);
        let can_attune_resonance = !self.game.sim.in_overworld_map()
            && self.game.sim.current_floor() == 0
            && cur_fs.enclosed
            && matches!(
                cur_fs.grade,
                sim_core::dongfu::FengShuiGrade::AuspiciousAbode
                    | sim_core::dongfu::FengShuiGrade::SupremeGrottoHeaven
            )
            && (vein_tier > 0 || cur_fs.score >= 70);
        let rooms_json: Vec<Value> = self
            .game
            .sim
            .inspect_feng_shui_rooms()
            .into_iter()
            .map(|r| {
                json!({
                    "x": r.center.x,
                    "y": r.center.y,
                    "role": r.report.room_role.label(),
                    "grade_short": r.report.grade.short_label(),
                    "score": r.report.score,
                    "tiles": r.report.room_tiles,
                    "meditation_pct": r.report.meditation_pct,
                    "alchemy_bonus": r.report.alchemy_bonus,
                    "has_clash": r.report.scorching_wood_clash || r.report.molten_slag_clash || r.report.element_clash,
                })
            })
            .collect();
        let estate_json = json!({
            "parcel_x": cur_ox,
            "parcel_y": cur_oy,
            "jurisdiction": self.game.sim.current_jurisdiction_label(),
            "illusion_veil": sim_core::dongfu::has_active_illusion_veil(self.game.sim.world()),
            "resonance_element": res_elem,
            "resonance_tier": res_tier,
            "can_attune_resonance": can_attune_resonance,
            "vein_alchemy_bonus": vein_spec.map_or(0, |s| s.alchemy_bonus),
            "vein_bt_bonus": vein_spec.map_or(0, |s| s.breakthrough_bonus),
            "vein_daily_yield": vein_daily_yield,
            "vein_calms_hd": vein_tier >= 3,
            "vein_accrued_days": vein_accrued_days,
            "vein_accrued_copper": vein_accrued_copper,
            "current_room": {
                "enclosed": cur_fs.enclosed,
                "room_tiles": cur_fs.room_tiles,
                "score": cur_fs.score,
                "grade": cur_fs.grade.label(),
                "grade_short": cur_fs.grade.short_label(),
                "role": cur_fs.room_role.label(),
                "meditation_pct": cur_fs.meditation_pct,
                "alchemy_bonus": cur_fs.alchemy_bonus,
                "scorching_wood_clash": cur_fs.scorching_wood_clash,
                "molten_slag_clash": cur_fs.molten_slag_clash,
                "element_clash": cur_fs.element_clash,
                "notes": cur_fs.notes,
            },
            "rooms": rooms_json,
            "estates": estates,
        });

        let kits: Vec<Value> = self
            .game
            .sim
            .world()
            .get::<Inventory>(player)
            .map(|inv| {
                inv.items
                    .iter()
                    .copied()
                    .filter_map(|ie| {
                        let inst = self.game.sim.world().get::<ItemInstance>(ie)?;
                        let fdef = inst.furniture_def.as_ref()?;
                        let sid = self.game.sim.world().get::<StableId>(ie)?.0;
                        let kind = self.game.sim.world().get::<ItemKind>(ie)?.0.as_str();
                        let (label, sprite) = self
                            .game
                            .sim
                            .content()
                            .furniture
                            .get(fdef)
                            .map_or((kind, "item_furniture_kit"), |d| (d.name.as_str(), d.sprite.as_str()));
                        let sprite_tags = sim_core::furniture::sprite_tags_for_material_item(
                            self.game.sim.content(),
                            Some(inst),
                            kind,
                        )
                        .join(",");
                        Some(json!({ "sid": sid, "label": label, "sprite": sprite, "sprite_tags": sprite_tags }))
                    })
                    .collect()
            })
            .unwrap_or_default();

        let stations: Vec<Value> = BuildKind::ALL
            .iter()
            .enumerate()
            .map(|(i, bk)| {
                let sprite = match bk {
                    BuildKind::SpiritWoodWall => "misty_bamboo_forest_wall",
                    BuildKind::JadeStoneWall => "jade_cloud_terrace_wall",
                    BuildKind::IronveinWall => "black_wind_stronghold_wall",
                    BuildKind::CaveDoor => "dongfu_door",
                    BuildKind::PillFurnace => "furn_alchemy_tripod",
                    BuildKind::ForgeAnvil => "furn_anvil",
                    BuildKind::SpiritWell => "furn_lotus_basin",
                    BuildKind::MeditationDais => "furn_pedestal",
                    BuildKind::HerbPlot => "node_herb_patch",
                };
                json!({
                    "idx": i,
                    "label": bk.label(),
                    "element": bk.element().label(),
                    "cost_copper": bk.cost_copper(),
                    "sprite": sprite,
                })
            })
            .collect();

        let preview = if hover_x >= 0 && hover_y >= 0 {
            let p = self.game.sim.preview_architect_brush(category, arg, GridPos::new(hover_x, hover_y));
            json!({
                "has_hover": true,
                "x": hover_x,
                "y": hover_y,
                "valid": p.valid,
                "reason": p.reason,
                "cost_label": p.cost_label,
                "cur_grade": p.cur_grade,
                "cur_role": p.cur_role,
                "cur_score": p.cur_score,
                "delta_score": p.delta_score,
                "delta_note": p.delta_note,
            })
        } else {
            json!({ "has_hover": false })
        };

        json!({
            "ok": true,
            "feng_shui_overlay": self.ui.feng_shui_overlay,
            "deed_owned": deed,
            "copper": copper,
            "planks": planks,
            "stones": stones,
            "jade": jade,
            "vein_tier": vein_tier,
            "vein_name": vein_spec.map_or("Dormant Earth", |s| s.name),
            "vein_med_pct": vein_spec.map_or(0, |s| s.meditation_pct),
            "vein_fs_bonus": vein_spec.map_or(0, |s| s.feng_shui_bonus),
            "vein_next_name": next_vein.map_or("", |s| s.name),
            "vein_next_cost": next_vein.map_or(0, |s| s.cost_copper),
            "vein_maxed": next_vein.is_none(),
            "stations": stations,
            "kits": kits,
            "preview": preview,
            "estate": estate_json,
        })
        .to_string()
    }

    /// Execute a brush paint or toggle inside `ArchitectPaletteUI` (`F9`).
    pub fn architect_palette_action(&mut self, act: &str, category: &str, arg: &str, tx: i32, ty: i32) -> String {
        let res: Result<String, String> = match act {
            "paint" => self.game.sim.apply_architect_brush(category, arg, GridPos::new(tx, ty)),
            "toggle_overlay" => {
                if self.game.sim.tutorial_state().active {
                    self.game.sim.tutorial_ui_milestone("feng_shui_overlay");
                }
                self.ui.feng_shui_overlay = !self.ui.feng_shui_overlay;
                Ok(if self.ui.feng_shui_overlay {
                    "Feng Shui Room Overlay: ON".to_string()
                } else {
                    "Feng Shui Room Overlay: OFF".to_string()
                })
            }
            "buy_deed" => self.game.sim.buy_land_deed(),
            "upgrade_vein" => self.game.sim.upgrade_dongfu_spirit_vein(),
            "harvest_vein" => self.game.sim.harvest_dongfu_spirit_vein(),
            "attune_resonance" => self.game.sim.attune_dongfu_resonance(),
            _ => Err(format!("Unknown architect action: {act}")),
        };
        self.game.revision += 1;
        self.ui.revision = self.ui.revision.saturating_add(1);
        match res {
            Ok(msg) => json!({ "ok": true, "message": msg }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }

    /// Phase 13: Full snapshot for the dedicated `SectCommanderUI` HUD & 5 governance windows.
    pub fn sect_commander_json(&mut self) -> String {
        let ov = self.game.sim.sect_overview();
        if !ov.state.founded {
            return r#"{"ok":true,"founded":false}"#.to_string();
        }
        let fs_grade = if ov.in_cursor_mode {
            self.game
                .sim
                .player_pos()
                .map(|p| sim_core::dongfu::evaluate_feng_shui(self.game.sim.world(), p).grade.short_label().to_string())
                .unwrap_or_else(|| "B".to_string())
        } else {
            "B".to_string()
        };
        let sc = self.game.sim.sect_commander();
        let embodied_sid = ov.state.embodied_member_id.unwrap_or(0);
        let (embodied_name, embodied_rank) = ov
            .disciples
            .iter()
            .find(|d| d.id == embodied_sid)
            .map_or_else(|| (String::new(), String::new()), |d| (d.name.clone(), d.rank.clone()));
        let disciples: Vec<Value> = ov
            .disciples
            .iter()
            .map(|d| {
                let mood = sc.disciple_moods.get(&d.id).copied().unwrap_or(72);
                let risk = sc.inner_demon_risk.get(&d.id).copied().unwrap_or(0);
                let mentor = sc.mentor_pairs.get(&d.id).copied().unwrap_or(0);
                json!({
                    "sid": d.id,
                    "name": d.name,
                    "rank": d.rank,
                    "job": d.job.label(),
                    "loyalty": d.loyalty,
                    "mood": mood,
                    "inner_demon_risk": risk,
                    "mentor_sid": mentor,
                    "realm": d.realm,
                    "hp": d.hp.0,
                    "hp_max": d.hp.1,
                })
            })
            .collect();
        let applicants: Vec<Value> = sc
            .gate_applicants
            .iter()
            .map(|a| {
                json!({
                    "id": a.id,
                    "name": a.name,
                    "root_label": a.root_label,
                    "realm_label": a.realm_label,
                    "talent_score": a.talent_score,
                    "is_rival_spy": a.is_rival_spy,
                    "spy_revealed": a.spy_revealed,
                    "bio": a.bio,
                })
            })
            .collect();
        let expeditions: Vec<Value> = sc
            .expeditions
            .iter()
            .rev()
            .take(8)
            .map(|e| {
                json!({
                    "id": e.id,
                    "target_name": e.target_name,
                    "mission_kind": e.mission_kind,
                    "members": e.member_names,
                    "return_day": e.return_day,
                    "completed": e.completed,
                    "report": e.report,
                })
            })
            .collect();
        let drama_events: Vec<Value> = sc
            .drama_events
            .iter()
            .map(|e| {
                json!({
                    "id": e.id,
                    "disciple_name": e.disciple_name,
                    "kind": e.kind,
                    "summary": e.summary,
                    "choices": e.choices,
                })
            })
            .collect();
        let peak_specs: Vec<Value> = sc
            .peak_specs
            .iter()
            .map(|p| json!({ "x": p.district_xy.0, "y": p.district_xy.1, "role": p.peak_role }))
            .collect();
        let mut out = json!({
            "ok": true,
            "founded": ov.state.founded,
            "in_commander_mode": ov.in_cursor_mode,
            "embodied_sid": embodied_sid,
            "embodied_name": embodied_name,
            "embodied_rank": embodied_rank,
            "name": ov.state.name,
            "prestige": ov.state.prestige,
            "spirit_stones": ov.state.spirit_stones,
            "herb_stock": ov.state.herb_stock,
            "pill_stock": ov.state.pill_stock,
            "ore_stock": ov.state.ore_stock,
            "talisman_stock": ov.state.talisman_stock,
            "array_integrity": ov.state.array_integrity,
            "war_active": ov.state.war_active,
            "feng_shui": fs_grade,
            "doctrine": sc.doctrine.id(),
            "doctrine_label": sc.doctrine.label(),
            "stipend_level": sc.stipend_level,
            "gate_locked": sc.gate_locked,
            "disciples": disciples,
            "applicants": applicants,
            "expeditions": expeditions,
            "drama_events": drama_events,
            "peak_specs": peak_specs,
            "facilities": ov.facility_counts,
        });
        if let Some(m) = out.as_object_mut() {
            m.insert("undercover_spy_count".into(), json!(sc.undercover_spy_sids.len()));
            m.insert("converted_spy_count".into(), json!(sc.converted_spy_sids.len()));
            m.insert("spy_sabotage_log".into(), json!(sc.spy_sabotage_log.iter().rev().take(6).cloned().collect::<Vec<_>>()));
        }
        out.to_string()
    }

    /// Execute an action from the dedicated `SectCommanderUI`.
    pub fn sect_commander_action(&mut self, act: &str, arg1: i64, arg2: &str) -> String {
        let res = self.game.sim.sect_commander_action(act, arg1, arg2);
        self.game.revision += 1;
        self.ui.revision = self.ui.revision.saturating_add(1);
        match res {
            Ok(msg) => json!({ "ok": true, "message": msg }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }

    /// Phase 19: Unified snapshot for Weather/Seasons, Dream-Cultivation, Guqin, Wine Cellar,
    /// Mounts, Biaoju Mercenaries, Highway Checkpoints, Imperial Decrees & Nemesis Schemes.
    pub fn world_depth_json(&mut self) -> String {
        let sim = &self.game.sim;
        let world = sim.world();
        let wd = sim.world_depth();
        let season = sim.current_season();
        let weather = sim.active_weather();
        let day = world.resource::<sim_core::systems::GameTime>().day() as u32;
        let player_opt = world
            .iter_entities()
            .find_map(|er| er.contains::<sim_core::components::DirectPlayerControl>().then_some(er.id()));
        let (dream_lv, guqin_lv, fish_lv, has_guqin, wine_count) = match player_opt {
            Some(p) => {
                let d_lv = sim_core::skills::skill_level(world, p, sim_core::skills::SkillId::DreamCultivation);
                let g_lv = sim_core::skills::skill_level(world, p, sim_core::skills::SkillId::GuqinMusic);
                let f_lv = sim_core::skills::skill_level(world, p, sim_core::skills::SkillId::Fishing);
                let (gq, wc) = world.get::<sim_core::components::Inventory>(p).map_or((false, 0u32), |inv| {
                    let g = inv.items.iter().any(|&e| world.get::<sim_core::components::ItemKind>(e).is_some_and(|k| k.0.contains("guqin") || k.0.contains("zither")));
                    let w = inv.items.iter().filter(|&&e| world.get::<sim_core::components::ItemKind>(e).is_some_and(|k| k.0 == "aged_spirit_wine")).count() as u32;
                    (g, w)
                });
                (d_lv, g_lv, f_lv, gq, wc)
            }
            None => (0, 0, 0, false, 0),
        };
        let buried_wines: Vec<Value> = world
            .get_resource::<sim_core::furniture::HomesteadState>()
            .map_or_else(Vec::new, |hs| {
                hs.buried_wines
                    .iter()
                    .map(|j| {
                        json!({
                            "id": j.id,
                            "label": j.label,
                            "years_aged": j.years_aged(day),
                            "tier_label": j.tier_label(day),
                        })
                    })
                    .collect()
            });
        let mounts: Vec<Value> = wd
            .mounts
            .iter()
            .map(|m| {
                json!({
                    "id": m.id,
                    "name": m.name,
                    "flying": m.flying,
                    "speed_pct": m.speed_mult_pct,
                    "tier": m.tier,
                    "active": wd.active_mount_id.as_deref() == Some(m.id.as_str()),
                })
            })
            .collect();
        let active_mount_label = wd
            .active_mount_id
            .as_deref()
            .and_then(|id| wd.mounts.iter().find(|m| m.id == id))
            .map(|m| m.name.clone())
            .unwrap_or_default();
        let mercs: Vec<Value> = wd
            .mercenaries
            .iter()
            .map(|m| json!({ "sid": m.sid, "name": m.name, "tier": m.tier, "daily_copper": m.daily_copper }))
            .collect();
        let emp = sim.mortal_empire();
        let can_enact = emp.is_court_protected() || (emp.civil_rank as u8) >= 3 || (emp.military_rank as u8) >= 3;
        let cp = wd.pending_checkpoint.as_ref().map(|c| {
            json!({
                "province": c.province,
                "reason": c.reason,
                "bribe_copper": c.bribe_copper,
                "fine_copper": c.fine_copper,
            })
        });
        let steam_count = world
            .get_resource::<sim_core::surfaces::SurfaceMap>()
            .map_or(0usize, |sm| sm.0.values().filter(|s| s.kind == sim_core::surfaces::SurfaceKind::SteamFog).count());
        let mut out = json!({
            "season": season.label(),
            "weather_id": weather.id(),
            "weather_label": weather.label(),
            "weather_effect": weather.effect_summary(),
            "monsoon_note": season.monsoon_note(),
            "dream_level": dream_lv,
            "can_dream_today": wd.last_dream_day < day || day == 0,
            "last_dream_summary": wd.last_dream_summary,
            "guqin_level": guqin_lv,
            "has_guqin": has_guqin,
            "fishing_level": fish_lv,
            "carried_wine_count": wine_count,
            "buried_wines": buried_wines,
            "mounts": mounts,
            "active_mount_label": active_mount_label,
            "mercenaries": mercs,
            "pending_checkpoint": cp,
            "active_decree": {
                "id": wd.active_decree.id(),
                "label": wd.active_decree.label(),
                "summary": wd.active_decree.summary(),
                "can_enact": can_enact,
            },
            "in_throne_hall": wd.in_throne_hall,
            "nemesis_alerts": wd.nemesis_scheme_alerts,
            "steam_fog_cells": steam_count,
        });
        let wm = sim.wacky_mini();
        let (f_day, f_weather) = sim_core::world_depth::next_week_weather_forecast(world);
        let (boxes_carried, umbrella_count) = match player_opt {
            Some(p) => world.get::<sim_core::components::Inventory>(p).map_or((0u32, 0u32), |inv| {
                let b = inv.items.iter().filter(|&&e| world.get::<sim_core::components::ItemKind>(e).is_some_and(|k| k.0 == "cursed_estate_box")).count() as u32;
                let u = inv.items.iter().filter(|&&e| world.get::<sim_core::components::ItemKind>(e).is_some_and(|k| matches!(k.0.as_str(), "bamboo_hat" | "spirit_umbrella"))).count() as u32;
                (b, u)
            }),
            None => (0, 0),
        };
        let active_bet = wm.weather_bet.as_ref().map(|b| {
            json!({
                "target": b.target_weather.label(),
                "wager": b.wager_copper,
                "settle_day": b.settle_day,
            })
        });
        let headlines: Vec<Value> = wm
            .tabloid_headlines
            .iter()
            .take(4)
            .map(|h| {
                json!({
                    "title": h.title,
                    "icon": h.woodblock_icon,
                    "body": h.body,
                    "comment": h.rival_comment,
                })
            })
            .collect();
        let part7 = json!({
            "mlm": {
                "active": wm.mlm_active,
                "rank": wm.mlm_rank,
                "recruits": wm.mlm_direct_recruits.len(),
                "cousins": wm.mlm_downline_cousins,
                "qi_harvested": wm.mlm_daily_qi_harvested,
                "heat": wm.mlm_heat,
                "busts": wm.mlm_busts,
                "last_log": wm.mlm_last_log,
            },
            "beggar": {
                "rolls": wm.beggar_rolls,
                "scams": wm.beggar_scams_bought,
                "jackpots": wm.beggar_jackpots,
                "last_result": wm.beggar_last_result,
            },
            "haunted_inn": {
                "active": wm.haunted_inn_active,
                "rules": wm.haunted_inn_rules,
                "step": wm.haunted_inn_step,
                "rules_broken": wm.haunted_inn_rules_broken,
                "survived": wm.haunted_inn_stays_survived,
                "last_log": wm.haunted_inn_last_log,
            },
            "tabloid": {
                "issue": wm.tabloid_issue_num,
                "headlines": headlines,
                "bought": wm.tabloids_bought,
            },
            "estate": {
                "boxes_carried": boxes_carried,
                "boxes_cracked": wm.estate_boxes_cracked,
                "debt_copper": wm.estate_debt_copper,
                "last_outcome": wm.estate_last_outcome,
            },
            "weather_cartel": {
                "forecast_day": f_day,
                "forecast_label": f_weather.label(),
                "active_bet": active_bet,
                "bets_won": wm.weather_bets_won,
                "bets_lost": wm.weather_bets_lost,
                "umbrella_count": umbrella_count,
                "cartel_active": sim_core::wacky_mini::is_rain_cartel_active(world),
                "profits": wm.umbrella_cartel_profits,
            },
        });
        if let (Some(dst), Some(src)) = (out.as_object_mut(), part7.as_object()) {
            for (k, v) in src {
                dst.insert(k.clone(), v.clone());
            }
        }
        out.to_string()
    }

    /// Phase 19 + Phase 25 (Part VII): Dispatch an action from `world_depth_json()` panels.
    pub fn world_depth_action(&mut self, act: &str, arg1: i64, arg2: &str) -> String {
        let zone_before = self.game.sim.zone_name().to_string();
        let sim = &mut self.game.sim;
        let res = match act {
            "dream" => sim.enter_lucid_dream(sim_core::world_depth::DreamFocus::from_id(arg2)),
            "guqin" => sim.play_guqin_score(sim_core::world_depth::GuqinScore::from_id(arg2)),
            "bury_wine" => sim.bury_spirit_wine(),
            "unearth_wine" => sim.unearth_aged_wine(arg1.max(0) as u64),
            "toggle_mount" => sim.toggle_mount(arg2),
            "hire_merc" => sim.hire_biaoju_mercenary(arg1.clamp(1, 3) as u8),
            "dismiss_merc" => sim.dismiss_biaoju_mercenary(arg1.max(0) as u64),
            "checkpoint" => sim.resolve_checkpoint(sim_core::world_depth::CheckpointChoice::from_id(arg2)),
            "enact_decree" => sim.enact_imperial_decree(sim_core::world_depth::ImperialDecree::from_id(arg2)),
            "enter_throne_hall" => sim.toggle_dragon_throne_hall(true),
            "exit_throne_hall" => sim.toggle_dragon_throne_hall(false),
            "mlm_join" => sim.mlm_buy_starter_kit(),
            "mlm_recruit" => sim.mlm_recruit_disciple(),
            "mlm_harvest" => sim.mlm_harvest_now(),
            "beggar_manual" => sim.buy_old_beggar_manual(arg1.clamp(1, 3) as u8),
            "haunted_inn_enter" => sim.enter_haunted_roadside_inn(),
            "haunted_inn_obey" => sim.haunted_inn_resolve_step(true),
            "haunted_inn_break" => sim.haunted_inn_resolve_step(false),
            "tabloid_buy" => sim.buy_jianghu_tabloid(),
            "estate_crack" => sim.crack_estate_mystery_box(arg1.max(0) as u64),
            "weather_bet" => sim.place_weather_bet(arg2, arg1.clamp(10, 200) as u64),
            "rainstorm_miracle" => sim.summon_cartel_rainstorm(),
            "hawk_umbrellas" => sim.hawk_umbrellas_in_storm(),
            "resolve_world_event" => sim.resolve_pending_world_event(arg1.max(0) as u8),
            _ => Err(format!("Unknown world depth action: {act}")),
        };
        let zone_changed = res.is_ok() && self.game.sim.zone_name() != zone_before;
        if zone_changed {
            self.game.generation += 1;
        }
        self.game.revision += 1;
        self.ui.revision = self.ui.revision.saturating_add(1);
        match res {
            Ok(msg) => json!({ "ok": true, "message": msg, "close_into_map": zone_changed }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }
}
