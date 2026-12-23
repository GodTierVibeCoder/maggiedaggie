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
        match tab {
            "wars" => self.war_table_json(sub_arg),
            "empire" => self.imperial_court_json(),
            "ecology" => self.ecology_studio_json(sub_arg),
            _ => self.sect_hall_json(),
        }
    }

    /// Execute an action inside `WorldSectStudiosUI`.
    pub fn world_sect_studio_action(&mut self, tab: &str, act: &str, arg1: i64, arg2: &str) -> String {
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
                _ => Err(format!("Unknown ecology action: {act}")),
            },
            _ => Err(format!("Unknown studio tab: {tab}")),
        };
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
            "consorts": emp.consort_influence,
            "unrest": emp.rebellion_unrest,
            "exams_passed": emp.exams_passed,
            "active_exam": exam_json,
            "princes": princes,
            "edicts": emp.edicts_log.iter().rev().take(6).cloned().collect::<Vec<_>>(),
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
        json!({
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
        })
        .to_string()
    }

    /// Dockable `ArchitectPaletteUI` (`F9`) snapshot + live hover Feng Shui delta preview.
    pub fn architect_palette_json(&mut self, category: &str, arg: &str, hover_x: i32, hover_y: i32) -> String {
        let Some(player) = self.game.sim.player().or_else(|| self.game.sim.patriarch_entity()) else {
            return json!({ "ok": false, "message": "No active protagonist." }).to_string();
        };
        let planks = sim_core::crafts::count_inventory_item(self.game.sim.world(), player, "timber_plank");
        let stones = sim_core::crafts::count_inventory_item(self.game.sim.world(), player, "cut_stone_block");
        let jade = sim_core::crafts::count_inventory_item(self.game.sim.world(), player, "polished_jade_slab");
        let copper = self.game.sim.world().get::<Wallet>(player).map_or(0, |w| w.copper);
        let deed = {
            let ws = self.game.sim.world_state();
            ws.deeded_cells.contains(&ws.player_overworld_pos())
        };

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
            "stations": stations,
            "kits": kits,
            "preview": preview,
        })
        .to_string()
    }

    /// Execute a brush paint or toggle inside `ArchitectPaletteUI` (`F9`).
    pub fn architect_palette_action(&mut self, act: &str, category: &str, arg: &str, tx: i32, ty: i32) -> String {
        let res: Result<String, String> = match act {
            "paint" => self.game.sim.apply_architect_brush(category, arg, GridPos::new(tx, ty)),
            "toggle_overlay" => {
                self.ui.feng_shui_overlay = !self.ui.feng_shui_overlay;
                Ok(if self.ui.feng_shui_overlay {
                    "Feng Shui Room Overlay: ON".to_string()
                } else {
                    "Feng Shui Room Overlay: OFF".to_string()
                })
            }
            "buy_deed" => self.game.sim.buy_land_deed(),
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
        let fs_grade = self
            .game
            .sim
            .player_pos()
            .map(|p| sim_core::dongfu::evaluate_feng_shui(self.game.sim.world(), p).grade.short_label().to_string())
            .unwrap_or_else(|| "B".to_string());
        let ov = self.game.sim.sect_overview();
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
        json!({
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
        })
        .to_string()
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
}
