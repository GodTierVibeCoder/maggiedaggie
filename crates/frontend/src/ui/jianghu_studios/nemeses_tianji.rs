//! Nemesis Pyramid (`"nemeses"`) and Tianji Scrolls (`"tianji"`) Jianghu Studio tabs.

use super::*;
use crate::input::Frontend;
use serde_json::{Value, json};
use sim_core::components::{
    Cultivation, Dead, DisplayName, Inventory, ItemKind, StableId,
};
use sim_core::grid::GridPos;
use sim_core::items::display_name;
use sim_core::nemesis::{MAX_RANK, NemesisBoard, RANK_LABELS};
use sim_core::tianji_scrolls::{RankingBoard, TianjiAction};


impl Frontend {
    pub(super) fn build_nemeses_json(&mut self, sub_arg: &str, player: sim_core::Entity, player_copper: u64, player_stones: u32) -> String {
        let _ = (sub_arg, player, player_copper, player_stones);
        let board = self.game.sim.world().resource::<NemesisBoard>();
        let mut tiers = Vec::new();
        for rk in (0..=MAX_RANK).rev() {
            let cards: Vec<Value> = board
                .records
                .iter()
                .filter(|r| r.rank == rk)
                .map(|r| {
                    let bb_name = r
                        .blood_brother
                        .and_then(|bid| board.get(bid).map(|b| b.name.clone()))
                        .unwrap_or_default();
                    let id_state = if !r.knows_player && r.encounters == 0 {
                        "silhouette"
                    } else if (r.creature.contains("masked") || r.creature.contains("cutthroat") || r.creature.contains("assassin")) && r.revealed < 2 {
                        "masked"
                    } else {
                        "known"
                    };
                    let traits_known: Vec<String> = r.known_traits().map(|t| format!("{}: {}", t.label(), t.description())).collect();
                    let history: Vec<String> = r.history.iter().rev().take(6).map(|h| format!("Day {} [{}]: {}", h.day, h.category, h.text)).collect();
                    let trophy_name = r.trophies.first().and_then(|t| t.name.clone()).unwrap_or_default();
                    json!({
                        "id": r.id,
                        "name": if id_state == "silhouette" { "???".to_string() } else { r.name.clone() },
                        "epithet": if id_state == "silhouette" { "Unseen Rival".to_string() } else { r.epithet.clone() },
                        "rank": r.rank,
                        "rank_label": r.rank_label(),
                        "level": r.level,
                        "faction": r.faction.replace('_', " "),
                        "grudge": r.grudge,
                        "status": r.status_label(),
                        "alive": r.is_active(),
                        "knows_player": r.knows_player,
                        "identity_state": id_state,
                        "blood_brother_id": r.blood_brother.unwrap_or(0),
                        "blood_brother_name": bb_name,
                        "adapted_element": r.adapted_element.clone().unwrap_or_default(),
                        "stolen_trophy": trophy_name,
                        "scars": r.scars,
                        "traits_known": traits_known,
                        "traits_hidden": r.hidden_traits(),
                        "wins": r.times_beat_player,
                        "escapes": r.times_fled,
                        "history": history,
                    })
                })
                .collect();
            tiers.push(json!({
                "rank": rk,
                "label": RANK_LABELS[rk as usize],
                "cards": cards,
            }));
        }
        let captives_panel = {
            let w = self.game.sim.world();
            let reg = self.game.sim.content();
            let ppos = w.get::<GridPos>(player).copied().unwrap_or_default();
            let chains_carried = sim_core::crafts::count_inventory_item(w, player, "meridian_sealing_chains");
            let near_sealing_cage = w.iter_entities().any(|er| {
                let (Some(fp), Some(pf)) = (
                    er.get::<GridPos>(),
                    er.get::<sim_core::components::PlacedFormation>(),
                ) else {
                    return false;
                };
                reg.formations.get(&pf.def_id).is_some_and(|def| {
                    def.kind == sim_core::content::FormationKind::SealingCage
                        && ppos.chebyshev(*fp) <= def.radius + 1
                })
            });
            let near_guard_post = w
                .resource::<sim_core::sect::SettlementJobBoard>()
                .facilities
                .iter()
                .any(|(fp, k)| {
                    *k == sim_core::sect::FacilityKind::GuardPost
                        && ppos.chebyshev(*fp) <= 3
                });
            let can_shackle_any = chains_carried > 0 || near_sealing_cage || near_guard_post;
            let mut captives = Vec::new();
            let mut shackleable = Vec::new();
            for er in w.iter_entities() {
                let e = er.id();
                if e == player || er.contains::<Dead>() {
                    continue;
                }
                let Some(gp) = er.get::<GridPos>().copied() else { continue };
                let sid = er.get::<StableId>().map_or(0, |s| s.0);
                let name = display_name(w, e);
                let realm = er
                    .get::<Cultivation>()
                    .and_then(|c| reg.realms.get(&c.realm).map(|r| r.name.clone()))
                    .unwrap_or_else(|| "Mortal".to_string());
                let (hp, max_hp) = er
                    .get::<sim_core::components::Health>()
                    .map_or((0, 0), |h| (h.current, h.max));
                if let Some(cap) = er.get::<sim_core::components::CagedCaptive>() {
                    captives.push(json!({
                        "sid": sid,
                        "name": name,
                        "realm": realm,
                        "orig_faction": cap.orig_faction.replace('_', " "),
                        "hp": hp,
                        "max_hp": max_hp,
                        "interrogations": cap.interrogations,
                        "adjacent": ppos.chebyshev(gp) <= 1,
                        "ransom_copper": sim_core::captivity::estimate_ransom_copper(w, e),
                        "indoctrinate_pct": sim_core::captivity::estimate_indoctrinate_chance(w, player, e, cap.interrogations),
                        "is_nemesis": er.contains::<sim_core::nemesis::NemesisMark>(),
                    }));
                } else if er.contains::<sim_core::components::Persona>()
                    && !er.contains::<sim_core::dungeon::RealmGuardian>()
                    && ppos.chebyshev(gp) <= 1
                    && max_hp > 0
                    && hp * 4 <= max_hp
                {
                    shackleable.push(json!({
                        "sid": sid,
                        "name": name,
                        "realm": realm,
                        "hp": hp,
                        "max_hp": max_hp,
                        "can_shackle": can_shackle_any,
                    }));
                }
            }
            json!({
                "chains_carried": chains_carried,
                "near_sealing_cage": near_sealing_cage,
                "near_guard_post": near_guard_post,
                "captives": captives,
                "shackleable": shackleable,
            })
        };
        json!({
            "ok": true,
            "tab": "nemeses",
            "enabled": board.enabled,
            "player_copper": player_copper,
            "tiers": tiers,
            "captives_panel": captives_panel,
        })
        .to_string()

    }

    pub(super) fn build_tianji_json(&mut self, sub_arg: &str, player: sim_core::Entity, player_copper: u64, player_stones: u32) -> String {
        let _ = (player, player_copper, player_stones);
        let active_board = parse_board(sub_arg);
        let tj = self.game.sim.tianji().clone();
        let player_name = self
            .game
            .sim
            .world()
            .get::<DisplayName>(player)
            .map_or_else(|| "Wanderer".to_string(), |n| n.0.clone());
        let (true_off, true_epi, true_sticky, mask_epi, mask_sticky) = {
            let et = self
                .game
                .sim
                .world()
                .get::<sim_core::titles_epithets::EarnedTitles>(player)
                .cloned()
                .unwrap_or_default();
            let t_e = et.active_epithet_entry(false);
            let m_e = et.active_epithet_entry(true);
            (
                et.active_official_label().unwrap_or("Wandering Cultivator").to_string(),
                t_e.map(|e| e.label.clone()).or(tj.player_epithet.clone()).unwrap_or_else(|| "Unmarked".to_string()),
                t_e.is_some_and(|e| e.sticky),
                m_e.map(|e| e.label.clone()).unwrap_or_else(|| tj.masked_epithet.clone()),
                m_e.is_some_and(|e| e.sticky),
            )
        };
        let booklet_count = self
            .game
            .sim
            .world()
            .get::<Inventory>(player)
            .map_or(0usize, |inv| {
                inv.items
                    .iter()
                    .filter(|&&it| {
                        self.game
                            .sim
                            .world()
                            .get::<ItemKind>(it)
                            .is_some_and(|k| k.0 == "tianji_jade_scroll")
                    })
                    .count()
            });
        let d_tier = sim_core::tianji_scrolls::disguise_tier_for(self.game.sim.world(), player);
        let has_mask_item = d_tier != sim_core::tianji_scrolls::DisguiseTier::None;
        let entries: Vec<Value> = tj
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.board == active_board)
            .map(|(global_idx, e)| {
                let id_state = if e.is_player || e.revealed {
                    if active_board == RankingBoard::ScarletBountyRoll && !e.is_player {
                        "masked"
                    } else {
                        "known"
                    }
                } else {
                    "silhouette"
                };
                json!({
                    "global_idx": global_idx,
                    "rank": e.rank,
                    "name": e.display_name(),
                    "epithet": e.display_title(),
                    "faction": if e.revealed { e.faction.replace('_', " ") } else { "???".to_string() },
                    "realm": if e.revealed { e.realm_or_grade.clone() } else { "???".to_string() },
                    "power": if e.revealed { e.power_score } else { 0 },
                    "revealed": e.revealed,
                    "is_player": e.is_player,
                    "eliminated": e.eliminated,
                    "identity_state": id_state,
                })
            })
            .collect();
        json!({
            "ok": true,
            "tab": "tianji",
            "board": match active_board {
                RankingBoard::HeavenRoll => "heaven",
                RankingBoard::ProdigyRoll => "prodigy",
                RankingBoard::ScarletBountyRoll => "bounty",
                RankingBoard::DivineRelicsRoll => "relics",
            },
            "board_label": active_board.label(),
            "hidden_count": tj.hidden_count(),
            "entries": entries,
            "dual_identity": {
                "true_name": player_name,
                "true_title": true_off,
                "true_epithet": true_epi,
                "true_sticky": true_sticky,
                "true_bounty": tj.unmasked_bounty,
                "street_fame": tj.street_fame,
                "discount_pct": tj.merchant_face_discount_pct,
                "mask_active": tj.mask_active,
                "has_mask_item": has_mask_item,
                "disguise_tier": d_tier.as_key(),
                "disguise_label": d_tier.label(),
                "masked_alias": tj.masked_alias,
                "masked_epithet": mask_epi,
                "masked_sticky": mask_sticky,
                "masked_bounty": tj.masked_bounty,
                "booklet_count": booklet_count,
                "tournament_champion": tj.tournament_champion.unwrap_or_default(),
                "player_copper": player_copper,
                "player_stones": player_stones,
                "spin_cost": sim_core::titles_epithets::spin_legend_cost_copper(self.game.sim.world()),
            },
        })
        .to_string()

    }

    pub(super) fn handle_nemeses_action(&mut self, act: &str, arg1: i64, arg2: &str) -> Result<String, String> {
        let _ = arg2;
        match ("nemeses", act) {
            ("nemeses", "pin_atlas") => self.game.sim.pin_nemesis_on_atlas(arg1.max(0) as u64),
            ("nemeses", "shadow_contract") => self.game.sim.contract_nemesis_shadow_pavilion(arg1.max(0) as u64),
            ("nemeses", "shackle_captive") => self.game.sim.shackle_captive_by_sid(arg1.max(0) as u64),
            ("nemeses", "captive_interrogate") => self
                .game
                .sim
                .captive_action_by_sid(arg1.max(0) as u64, sim_core::components::CaptiveAction::Interrogate),
            ("nemeses", "captive_ransom") => self
                .game
                .sim
                .captive_action_by_sid(arg1.max(0) as u64, sim_core::components::CaptiveAction::Ransom),
            ("nemeses", "captive_indoctrinate") => self
                .game
                .sim
                .captive_action_by_sid(arg1.max(0) as u64, sim_core::components::CaptiveAction::Indoctrinate),
            ("nemeses", "captive_release") => self
                .game
                .sim
                .captive_action_by_sid(arg1.max(0) as u64, sim_core::components::CaptiveAction::ReleaseMercy),

            _ => Err(format!("Unknown Jianghu studio action: nemeses/{act}")),
        }
    }

    pub(super) fn handle_tianji_action(&mut self, act: &str, arg1: i64, arg2: &str) -> Result<String, String> {
        let _ = arg2;
        match ("tianji", act) {
            ("tianji", "buy_booklet") => self.game.sim.tianji_action(TianjiAction::BuyTianjiBooklet),
            ("tianji", "read_booklet") => self.game.sim.tianji_action(TianjiAction::ReadCarriedJadeBooklet),
            ("tianji", "inspect_board") => self.game.sim.tianji_action(TianjiAction::InspectNoticeBoard),
            ("tianji", "toggle_mask") => self.game.sim.tianji_action(TianjiAction::ToggleThousandFacesMask),
            ("tianji", "erase_alias") => self.game.sim.tianji_action(TianjiAction::EraseCompromisedAlias(arg1.clamp(0, 8) as u8)),
            ("tianji", "spin_legend") => self.game.sim.title_epithet_action(
                sim_core::titles_epithets::TitleEpithetAction::SpinNewLegend {
                    masked: self.game.sim.tianji().mask_active,
                },
            ),
            ("tianji", "plant_rumor") => self.game.sim.tianji_action(TianjiAction::PlantFalseRumor(arg1.max(0) as u8)),
            ("tianji", "shadow_hit") => self.game.sim.tianji_action(TianjiAction::HireShadowPavilion(arg1.max(0) as u8)),
            ("tianji", "crusade") => self.game.sim.tianji_action(TianjiAction::LaunchCrusadeCoalition),
            ("tianji", "challenge") => self.game.sim.tianji_action(TianjiAction::ChallengeRankedTianjiao(arg1.max(0) as u8)),
            ("tianji", "tournament") => self.game.sim.tianji_action(TianjiAction::EnterContinentalGrandTournament),
            ("tianji", "forge_rank") => self.game.sim.forge_tianji_prodigy_rank(),
            ("tianji", "impersonate_stipend") => self.game.sim.impersonate_nemesis_with_mask(arg1.max(0) as u64, false),
            ("tianji", "impersonate_war") => self.game.sim.impersonate_nemesis_with_mask(arg1.max(0) as u64, true),

            _ => Err(format!("Unknown Jianghu studio action: tianji/{act}")),
        }
    }
}
