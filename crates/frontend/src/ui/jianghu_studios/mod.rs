//! Phase 6 (`v0.5.30`): Split-Pane Visual Jianghu Studios (`N`, `P`, `F8`, `L`, `t`).
//!
//! Serves structured JSON views, replay-safe actions, and `96×96` 3-state portrait RGBA bytes for
//! all five former `1–9` modals in Godot 4.8:
//! 1. `"natal"`, *Benming Fabao*, 3-Slot Five-Element Cauldron & Notebook (`E2`), Puppets, *Gu* Jar, Wine & Zither
//! 2. `"physician"`, *Dianxue* Acupoint Body Chart, Silver-Needle Cures, 30-Day Three-Corpse Leashes,
//!    Five-Phase Terrain Chemistry, AoE Combos, Bloodline Purity & Spirit-Ice Crisis Wakeup (`E6`)
//! 3. `"nemeses"`, 5-tier *Shadow of Mordor* Nemesis Pyramid with `96×96` 3-state portraits & Blood-Brothers
//! 4. `"tianji"`, 4-Roll *Tianji* Leaderboards with `96×96` 3-state portraits & True/Masked Identity Desk (`E4`)
//! 5. `"clan"`, 4-Generation Visual Clan & Lineage Tree with `96×96` live/memorial portraits & Heirloom Vault

mod almanac_clan;
mod natal_physician;
mod nemeses_tianji;

use crate::input::Frontend;
use crate::ui::{InputMode, PanelKind};
use serde_json::{Value, json};
use sim_core::components::{Dead, DisplayName, StableId, Wallet};
use sim_core::martial_medicine::{AcupointKind, AoeShape};
use sim_core::natal_alchemy::{CauldronFire, QuenchMedium};
use sim_core::surfaces::FivePhaseReaction;
use sim_core::tianji_scrolls::RankingBoard;

pub(super) fn parse_fire(s: &str) -> CauldronFire {
    match s {
        "gentle" => CauldronFire::GentleSimmer,
        "fierce" => CauldronFire::FierceYangFire,
        "overdrive" => CauldronFire::HeavenlyOverdrive,
        _ => CauldronFire::SteadyFlame,
    }
}

pub(super) fn parse_quench(s: &str) -> QuenchMedium {
    match s {
        "blood" => QuenchMedium::YaoBloodQuench,
        "lightning" => QuenchMedium::TribulationLightningQuench,
        _ => QuenchMedium::SpiritSpringQuench,
    }
}

pub(super) fn parse_acupoint(s: &str) -> AcupointKind {
    match s {
        "root" | "yongquan" => AcupointKind::RootLegs,
        "disarm" | "quchi" => AcupointKind::NumbWristDisarm,
        "rupture" | "dantian" => AcupointKind::DelayedInternalRupture,
        _ => AcupointKind::MuteMeridian,
    }
}

pub(super) fn parse_board(s: &str) -> RankingBoard {
    match s {
        "prodigy" => RankingBoard::ProdigyRoll,
        "bounty" => RankingBoard::ScarletBountyRoll,
        "relics" => RankingBoard::DivineRelicsRoll,
        _ => RankingBoard::HeavenRoll,
    }
}

pub(super) fn parse_reaction(idx: i64) -> FivePhaseReaction {
    match idx {
        1 => FivePhaseReaction::FreezeOrSteam,
        2 => FivePhaseReaction::IgniteAlcoholGourd,
        3 => FivePhaseReaction::ShatterCavePillar,
        4 => FivePhaseReaction::RaiseMidnightJiangshi,
        _ => FivePhaseReaction::LightningOverWater,
    }
}

pub(super) fn parse_aoe(s: &str) -> AoeShape {
    match s {
        "cone" => AoeShape::Cone,
        "ring" => AoeShape::Ring,
        _ => AoeShape::Line,
    }
}

pub(super) fn parse_three_slots(s: &str) -> ([u64; 3], CauldronFire) {
    let mut parts = s.split('|');
    let slot_part = parts.next().unwrap_or("");
    let fire_part = parts.next().unwrap_or("steady");
    let mut slots = [0u64; 3];
    for (i, tok) in slot_part.split(',').take(3).enumerate() {
        slots[i] = tok.trim().parse::<u64>().unwrap_or(0);
    }
    (slots, parse_fire(fire_part.trim()))
}

pub(super) fn active_duel_json(sim: &sim_core::Simulation) -> Option<Value> {
    let world = sim.world();
    let duel = world
        .get_resource::<sim_core::world_sim::WorldState>()?
        .active_duel
        .as_ref()?;
    let (opponent_name, opponent_hp, opponent_max_hp) = world
        .iter_entities()
        .find(|er| {
            !er.contains::<Dead>()
                && er
                    .get::<StableId>()
                    .is_some_and(|s| s.0 == duel.opponent_id)
        })
        .map_or_else(
            || ("Unknown Duelist".to_string(), 0, 0),
            |er| {
                let nm = er
                    .get::<DisplayName>()
                    .map_or_else(|| "Duelist".to_string(), |d| d.0.clone());
                let (hp, max_hp) = er
                    .get::<sim_core::components::Health>()
                    .map_or((0, 0), |h| (h.current, h.max));
                (nm, hp, max_hp)
            },
        );
    let (kind, label) = if let Some(r) = duel.tournament_round {
        ("tournament", format!("Tourney R{r}/3"))
    } else if duel.duel_pact_idx.is_some() {
        ("pact", "3-Yr Duel".to_string())
    } else {
        ("gate", format!("Gate Rung {}/4", duel.rung))
    };
    Some(json!({
        "kind": kind,
        "label": label,
        "opponent_sid": duel.opponent_id,
        "opponent_name": opponent_name,
        "opponent_hp": opponent_hp,
        "opponent_max_hp": opponent_max_hp,
        "sect_faction": duel.sect_faction,
        "rung": duel.rung,
        "tournament_round": duel.tournament_round,
        "foul": duel.foul_committed,
    }))
}

impl Frontend {
    /// Unified JSON snapshot for Phase 3 + Overhaul #5 HUD badges (Diyu, Qi Mishaps, Honor Duels, 3-Year Pacts, Companions).
    pub fn hud_phase3_status_json(&mut self) -> String {
        let sim = &mut self.game.sim;
        let leader = sim.player();
        let st = sim.diyu_continuity().clone();
        let active_duel = active_duel_json(sim);
        let world = sim.world();
        let cur_day = world
            .get_resource::<sim_core::systems::GameTime>()
            .map_or(1, |t| t.day() as u32 + 1);
        let mut comps: Vec<Value> = Vec::new();
        let qi_mishap = leader
            .and_then(|le| world.get::<sim_core::components::QiMishap>(le))
            .map_or_else(
                || json!({ "reversed_turns": 0, "leaky_sword_turns": 0 }),
                |m| json!({ "reversed_turns": m.reversed_turns, "leaky_sword_turns": m.leaky_sword_turns }),
            );
        if let Some(le) = leader {
            let lsid = world.get::<StableId>(le).map_or(0, |s| s.0);
            for er in world.iter_entities() {
                if er.get::<Dead>().is_some() {
                    continue;
                }
                if er
                    .get::<sim_core::components::Companion>()
                    .is_none_or(|c| c.leader != lsid)
                {
                    continue;
                }
                let sid = er.get::<StableId>().map_or(0, |s| s.0);
                let name = er
                    .get::<DisplayName>()
                    .map_or_else(|| "Companion".to_string(), |d| d.0.clone());
                let (hp, max_hp) = er
                    .get::<sim_core::components::Health>()
                    .map_or((0, 1), |h| (h.current, h.max.max(1)));
                let doc = er
                    .get::<sim_core::companions::CompanionOrder>()
                    .map_or("Guard", |o| match o.doctrine {
                        sim_core::companions::CompanionDoctrine::Aggressive => "Agg",
                        sim_core::companions::CompanionDoctrine::GuardLeader => "Guard",
                        sim_core::companions::CompanionDoctrine::SupportRanged => "Supp",
                        sim_core::companions::CompanionDoctrine::HoldEvadeTribulation => "Hold",
                    });
                comps.push(json!({ "sid": sid, "name": name, "hp": hp, "max_hp": max_hp, "doc": doc }));
            }
        }
        comps.sort_by_key(|v| v["sid"].as_u64().unwrap_or(0));
        let duel_pact_alert = world
            .get_resource::<sim_core::living_bonds::LivingBondsState>()
            .and_then(|lb| {
                lb.duel_pacts
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| !p.resolved)
                    .map(|(idx, p)| {
                        let days_left = (p.due_day as i32) - (cur_day as i32);
                        (days_left, idx, p)
                    })
                    .filter(|(dl, _, _)| *dl <= 30)
                    .min_by_key(|(dl, idx, _)| (*dl, *idx))
                    .map(|(days_left, idx, p)| {
                        json!({
                            "idx": idx,
                            "rival_name": p.rival_name,
                            "days_left": days_left,
                            "overdue": days_left <= 0,
                        })
                    })
            });
        json!({
            "in_diyu_trial": st.in_diyu_trial,
            "diyu_stage": st.diyu_stage,
            "yin_chilled_turns": st.yin_chilled_turns,
            "hell_grudge_escapes": st.hell_grudge_escapes,
            "companions": comps,
            "qi_mishap": qi_mishap,
            "active_duel": active_duel,
            "duel_pact_alert": duel_pact_alert,
        })
        .to_string()
    }

    /// True when the simulation is in plain exploration/movement mode (no targeting/look/modal/menu).
    pub fn is_normal_input_mode(&self) -> bool {
        self.ui.mode == InputMode::Normal && self.ui.menu.is_none()
    }

    /// Intercept any legacy Jianghu `1–9` modal opened from context menus so Godot launches
    /// the visual split-pane `JianghuStudiosUI` instead of a text modal.
    pub fn take_intercepted_jianghu_modal_tab(&mut self) -> Option<&'static str> {
        let InputMode::Modal(kind) = self.ui.mode else {
            return None;
        };
        let tab = match kind {
            PanelKind::AlchemyNatal => "natal",
            PanelKind::PhysicianArts => "physician",
            PanelKind::NemesisBoard => "nemeses",
            PanelKind::TianjiScrolls => "tianji",
            PanelKind::FamilyTree => "clan",
            _ => return None,
        };
        self.ui.mode = InputMode::Normal;
        self.ui.revision = self.ui.revision.saturating_add(1);
        Some(tab)
    }

    /// Structured JSON snapshot for all 5 Phase 6 Visual Jianghu Studios.
    pub fn jianghu_studio_json(&mut self, tab: &str, sub_arg: &str) -> String {
        if self.game.sim.tutorial_state().active {
            let changed = match tab {
                "almanac" | "tianji" => self.game.sim.tutorial_ui_milestone("tianji_panel"),
                "clan" => self.game.sim.tutorial_ui_milestone("clan_panel"),
                "physician" => self.game.sim.tutorial_ui_milestone("dianxue_panel"),
                _ => false,
            };
            if changed {
                self.ui.revision = self.ui.revision.saturating_add(1);
            }
        }
        let Some(player) = self.game.sim.player() else {
            return json!({ "ok": false, "message": "No active protagonist." }).to_string();
        };
        let player_copper = self
            .game
            .sim
            .world()
            .get::<Wallet>(player)
            .map_or(0, |w| w.total_copper_value());
        let player_stones = self
            .game
            .sim
            .world()
            .get::<Wallet>(player)
            .map_or(0, |w| w.low_stones);

        match tab {
            "natal" => self.build_natal_json(sub_arg, player, player_copper, player_stones),
            "physician" => self.build_physician_json(sub_arg, player, player_copper, player_stones),
            "nemeses" => self.build_nemeses_json(sub_arg, player, player_copper, player_stones),
            "tianji" => self.build_tianji_json(sub_arg, player, player_copper, player_stones),
            "almanac" => self.build_almanac_json(sub_arg, player, player_copper, player_stones),
            "clan" => self.build_clan_json(sub_arg, player, player_copper, player_stones),
            _ => json!({ "ok": false, "message": format!("Unknown Jianghu studio tab: {tab}") }).to_string(),
        }
    }

    /// Execute an action inside any of the 5 Phase 6 Visual Jianghu Studios.
    pub fn jianghu_studio_action(&mut self, tab: &str, act: &str, arg1: i64, arg2: &str) -> String {
        let res: Result<String, String> = match tab {
            "natal" => self.handle_natal_action(act, arg1, arg2),
            "physician" => self.handle_physician_action(act, arg1, arg2),
            "nemeses" => self.handle_nemeses_action(act, arg1, arg2),
            "tianji" => self.handle_tianji_action(act, arg1, arg2),
            "almanac" => self.handle_almanac_action(act, arg1, arg2),
            "clan" => self.handle_clan_action(act, arg1, arg2),
            _ => Err(format!("Unknown Jianghu studio action: {tab}/{act}")),
        };
        match res {
            Ok(msg) => {
                self.game.revision += 1;
                self.ui.revision = self.ui.revision.saturating_add(1);
                json!({ "ok": true, "message": msg }).to_string()
            }
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }

    /// Return `96×96` RGBA portrait bytes for Nemesis, Tianji, Dual-Identity, or Clan cards.
    pub fn jianghu_portrait_rgba(&mut self, kind: &str, id: i64) -> Vec<u8> {
        let Some(style) = self.game.sim.content().portrait_style.as_ref() else {
            return Vec::new();
        };
        let pal = style.palette.clone();
        match kind {
            "nemesis" => self
                .game
                .sim
                .nemesis_portrait_viewed(id.max(0) as u64)
                .map(|(_, bytes)| bytes)
                .unwrap_or_default(),
            "tianji_heaven" => self.game.sim.tianji_entry_portrait_rgba(RankingBoard::HeavenRoll, id.clamp(1, 255) as u8),
            "tianji_prodigy" => self.game.sim.tianji_entry_portrait_rgba(RankingBoard::ProdigyRoll, id.clamp(1, 255) as u8),
            "tianji_bounty" => self.game.sim.tianji_entry_portrait_rgba(RankingBoard::ScarletBountyRoll, id.clamp(1, 255) as u8),
            "player_true" => self
                .game
                .sim
                .player_dual_identity_portraits()
                .0
                .map(|img| img.to_rgba(&pal))
                .unwrap_or_default(),
            "player_masked" => self
                .game
                .sim
                .player_dual_identity_portraits()
                .1
                .map(|img| img.to_rgba(&pal))
                .unwrap_or_default(),
            "clan_member" => self.game.sim.clan_member_portrait_rgba(id.max(0) as u64, false),
            "clan_ancestor" => self.game.sim.clan_member_portrait_rgba(id.max(0) as u64, true),
            _ => Vec::new(),
        }
    }
}
