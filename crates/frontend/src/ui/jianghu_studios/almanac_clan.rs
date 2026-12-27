//! Jianghu Almanac (`"almanac"`) and Clan & Lineage (`"clan"`) Jianghu Studio tabs.

use super::*;
use crate::input::Frontend;
use serde_json::{Value, json};
use sim_core::components::{
    Cultivation, Dead, DisplayName, Inventory, ItemKind, StableId, Wallet,
};
use sim_core::family::ClanState;
use sim_core::grid::GridPos;
use sim_core::items::display_name;


impl Frontend {
    pub(super) fn build_almanac_json(&mut self, sub_arg: &str, player: sim_core::Entity, player_copper: u64, player_stones: u32) -> String {
        let _ = (sub_arg, player, player_copper, player_stones);
        let w = self.game.sim.world();
        let day = w.get_resource::<sim_core::systems::GameTime>().map_or(1, |t| t.day() as u32 + 1);
        let season = sim_core::world_depth::season_for_day(day);
        let cur_weather = sim_core::world_depth::active_weather_for_player(w);
        let seed = self.game.sim.seed();
        let province_name = w
            .get_resource::<sim_core::world_sim::WorldState>()
            .map(|ws| {
                let (ox, oy) = ws.player_overworld_pos();
                format!("{:?}", ws.grid.province_at(ox, oy))
            })
            .unwrap_or_else(|| "Central Plains".to_string());
        let mut forecast = Vec::new();
        for offset in 1..=7u32 {
            let fday = day + offset;
            let idx = (seed.wrapping_add(fday as u64 * 37)) % 6;
            let flbl = match idx {
                0 => "Clear Skies",
                1 => "Rainstorm",
                2 => "Thunderstorm",
                3 => "Blizzard",
                4 => "Sandstorm",
                _ => "Spirit-Tide Mist",
            };
            forecast.push(json!({ "day": fday, "label": flbl }));
        }
        let decree = w
            .get_resource::<sim_core::world_depth::WorldDepthState>()
            .map(|wd| wd.active_decree)
            .unwrap_or_default();
        let recent_edicts: Vec<String> = w
            .get_resource::<sim_core::mortal_empire::MortalEmpireState>()
            .map(|emp| emp.edicts_log.iter().rev().take(6).cloned().collect())
            .unwrap_or_default();
        let ws_opt = w.get_resource::<sim_core::world_sim::WorldState>();
        let site_xy = |site_id: u16| -> (i32, i32) {
            ws_opt
                .and_then(|ws| ws.sites.get(site_id as usize).map(|s| (s.x, s.y)))
                .unwrap_or((0, 0))
        };
        let (active_crisis, rumor_chains) = if let Some(ai) = w.get_resource::<sim_core::atlas_intel::AtlasIntelState>() {
            let cr = ai.active_crisis.as_ref().map(|c| {
                let prov_low = c.province.to_lowercase();
                let xy = if c.target_x != 0 || c.target_y != 0 {
                    (c.target_x, c.target_y)
                } else if let Some(sid) = c.target_site_id {
                    site_xy(sid)
                } else {
                    ws_opt
                        .and_then(|ws| {
                            let in_prov = |s: &sim_core::world_sim::OverworldSite| -> bool {
                                let p = ws.grid.province_at(s.x, s.y);
                                p.name().to_lowercase() == prov_low
                                    || format!("{p:?}").to_lowercase() == prov_low
                                    || (!prov_low.is_empty() && p.name().to_lowercase().contains(&prov_low))
                            };
                            ws.sites
                                .iter()
                                .find(|s| in_prov(s) && (s.faction == c.faction_a || s.faction == c.faction_b))
                                .or_else(|| ws.sites.iter().find(|s| in_prov(s)))
                                .or_else(|| ws.sites.iter().find(|s| s.faction == c.faction_b || s.faction == c.faction_a))
                                .map(|s| (s.x, s.y))
                        })
                        .unwrap_or((0, 0))
                };
                json!({
                    "title": c.kind.label(),
                    "stage": c.stage,
                    "province": c.province,
                    "summary": c.headline,
                    "expires_day": c.expires_day,
                    "x": xy.0,
                    "y": xy.1,
                })
            });
            let chains: Vec<Value> = ai
                .active_chains
                .iter()
                .map(|ch| {
                    let (cx, cy) = site_xy(ch.target_site_id);
                    json!({
                        "id": ch.id,
                        "title": ch.title,
                        "kind": ch.kind.label(),
                        "stage": ch.stage,
                        "max_stage": 3,
                        "summary": ch.summary,
                        "expires_day": ch.expires_day,
                        "x": cx,
                        "y": cy,
                    })
                })
                .collect();
            (cr, chains)
        } else {
            (None, Vec::new())
        };
        let rumors: Vec<String> = ws_opt
            .map(|ws| ws.rumors.iter().rev().take(8).map(|r| r.rendered.clone()).collect())
            .unwrap_or_default();
        let chronicles: Vec<Value> = ws_opt
            .map(|ws| {
                ws.chronicles
                    .iter()
                    .rev()
                    .take(8)
                    .map(|c| json!({ "day": c.day, "category": c.category, "text": c.text }))
                    .collect()
            })
            .unwrap_or_default();
        let faction_quirks: Vec<Value> = ws_opt
            .map(|ws| {
                ws.faction_quirks
                    .iter()
                    .filter(|(fid, _)| ws.factions.contains_key(*fid))
                    .take(8)
                    .map(|(fid, q)| {
                        let fname = ws.factions.get(fid).map_or(fid.as_str(), |f| f.name.as_str());
                        json!({
                            "faction_name": fname,
                            "taboo": q.taboo.label(),
                            "econ_quirk": q.econ_quirk.label(),
                            "eccentricity": q.founder_eccentricity,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let secret_realm = w.get_resource::<sim_core::dungeon::Dungeon>().and_then(|d| {
            let p = d.realm_profile.as_ref()?;
            Some(json!({
                "epoch": p.epoch_theme.label(),
                "law": p.ancient_law.label(),
                "puzzle": p.puzzle_kind.label(),
                "guardian_mutator": p.guardian_mutator.label(),
                "reward_focus": p.reward_focus.label(),
            }))
        });
        let estate_debt = w
            .get_resource::<sim_core::wacky_mini::WackyMiniState>()
            .map_or(0, |wm| wm.estate_debt_copper);
        let mlm_recruits = w
            .get_resource::<sim_core::wacky_mini::WackyMiniState>()
            .map_or(0, |wm| wm.mlm_direct_recruits.len());
        let weather_bets = w
            .get_resource::<sim_core::wacky_mini::WackyMiniState>()
            .map_or(0, |wm| usize::from(wm.weather_bet.is_some()));
        let nemesis_alerts: Vec<String> = w
            .get_resource::<sim_core::world_depth::WorldDepthState>()
            .map(|wd| wd.nemesis_scheme_alerts.iter().rev().take(4).cloned().collect())
            .unwrap_or_default();
        let active_oaths = w
            .get_resource::<sim_core::oaths::OathLedger>()
            .map_or(0, |ol| ol.oaths.len());
        let active_leashes = w
            .get_resource::<sim_core::martial_medicine::MartialMedicineState>()
            .map_or(0, |mm| mm.leashed_servants.len());
        let duel_pacts_desk: Vec<Value> = w
            .get_resource::<sim_core::living_bonds::LivingBondsState>()
            .map(|lb| {
                lb.duel_pacts
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let days_left = (p.due_day as i32) - (day as i32);
                        json!({
                            "idx": i,
                            "rival_name": p.rival_name,
                            "faction_name": p.faction_name,
                            "due_day": p.due_day,
                            "days_left": days_left,
                            "overdue": !p.resolved && days_left <= 0,
                            "resolved": p.resolved,
                            "won": p.won,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let nearby_impostors: Vec<Value> = {
            let ppos = w.get::<GridPos>(player).copied().unwrap_or(GridPos::new(0, 0));
            let mut imps: Vec<(i32, u64, Value)> = w
                .iter_entities()
                .filter_map(|er| {
                    if er.contains::<Dead>() {
                        return None;
                    }
                    let st = er.get::<sim_core::components::ImpostorState>()?;
                    if st.settled {
                        return None;
                    }
                    let sid = er.get::<StableId>()?.0;
                    let gp = er.get::<GridPos>().copied().unwrap_or(ppos);
                    let dist = ppos.chebyshev(gp);
                    let name = er
                        .get::<DisplayName>()
                        .map_or_else(|| "Impostor".to_string(), |n| n.0.clone());
                    Some((
                        dist,
                        sid,
                        json!({
                            "sid": sid,
                            "name": name,
                            "claims_name": st.claims_name,
                            "boast": st.boast,
                            "dist": dist,
                        }),
                    ))
                })
                .collect();
            imps.sort_by_key(|(d, s, _)| (*d, *s));
            imps.into_iter().map(|(_, _, v)| v).collect()
        };
        let duel_desk = json!({
            "site_name": ws_opt.and_then(|ws| ws.sites.get(ws.current_site as usize).map(|s| s.name.clone())).unwrap_or_else(|| "Wilderness".to_string()),
            "site_kind": ws_opt.and_then(|ws| ws.sites.get(ws.current_site as usize).map(|s| s.kind.label().to_string())).unwrap_or_else(|| "Wilds".to_string()),
            "in_overworld": self.game.sim.in_overworld_map(),
            "on_surface": self.game.sim.current_floor() == 0,
            "player_copper": w.get::<Wallet>(player).map_or(0, |wl| wl.total_copper_value()),
            "gate_rung_cleared": self.game.sim.gate_rung_cleared(),
            "next_gate_rung": (self.game.sim.gate_rung_cleared() + 1).min(4),
            "can_gate_challenge": !self.game.sim.in_overworld_map()
                && self.game.sim.current_floor() == 0
                && !self.game.sim.active_duel_active()
                && ws_opt.and_then(|ws| ws.sites.get(ws.current_site as usize)).is_some_and(|s| s.kind == sim_core::world_sim::SiteKind::Sect),
            "can_enter_tournament": !self.game.sim.in_overworld_map()
                && self.game.sim.current_floor() == 0
                && !self.game.sim.active_duel_active()
                && ws_opt.and_then(|ws| ws.sites.get(ws.current_site as usize)).is_some_and(|s| matches!(s.kind, sim_core::world_sim::SiteKind::MarketTown | sim_core::world_sim::SiteKind::ImperialCapital | sim_core::world_sim::SiteKind::Sect)),
            "can_visit_teahouse": !self.game.sim.in_overworld_map()
                && self.game.sim.current_floor() == 0
                && ws_opt.and_then(|ws| ws.sites.get(ws.current_site as usize)).is_some_and(|s| matches!(s.kind, sim_core::world_sim::SiteKind::Village | sim_core::world_sim::SiteKind::MarketTown | sim_core::world_sim::SiteKind::ImperialCapital | sim_core::world_sim::SiteKind::Sect)),
            "has_impostor_decoy": ws_opt.is_some_and(|ws| ws.has_impostor_decoy),
            "sore_loser_ambush_faction": ws_opt.and_then(|ws| ws.pending_sore_loser_ambush.clone()).unwrap_or_default(),
            "mask_active": w.get_resource::<sim_core::tianji_scrolls::TianjiState>().is_some_and(|t| t.mask_active),
            "active_duel": active_duel_json(&self.game.sim),
            "active_tournament": ws_opt.and_then(|ws| ws.active_tournament.as_ref()).map(|t| json!({
                "round": t.round,
                "bracket_names": t.bracket_names,
            })),
            "active_duel_bet": w.get_resource::<sim_core::living_bonds::LivingBondsState>().and_then(|lb| lb.active_duel_bet.as_ref()).map(|b| json!({
                "wager": b.wager,
                "bet_on_self": b.bet_on_self,
                "masked": b.masked,
                "payout_mult": if !b.bet_on_self && b.masked { 4 } else { 2 },
            })),
            "duel_pacts": duel_pacts_desk,
            "nearby_impostors": nearby_impostors,
            "qi_mishap": w.get::<sim_core::components::QiMishap>(player).map_or_else(
                || json!({ "reversed_turns": 0, "leaky_sword_turns": 0 }),
                |m| json!({ "reversed_turns": m.reversed_turns, "leaky_sword_turns": m.leaky_sword_turns }),
            ),
        });
        json!({
            "ok": true,
            "tab": "almanac",
            "day": day,
            "season": { "label": season.label(), "monsoon": season.monsoon_note() },
            "weather": {
                "province": province_name,
                "label": cur_weather.label(),
                "summary": cur_weather.effect_summary(),
                "forecast": forecast,
            },
            "decree": {
                "label": decree.label(),
                "summary": decree.summary(),
                "recent_edicts": recent_edicts,
            },
            "crisis": active_crisis,
            "rumor_chains": rumor_chains,
            "rumors": rumors,
            "chronicles": chronicles,
            "faction_quirks": faction_quirks,
            "secret_realm": secret_realm,
            "lore_codex": w.get_resource::<sim_core::lore_codex::LoreCodexState>().map(|lc| json!({
                "myths_discovered": lc.discovered_myth_ids.len(),
                "myths_total": sim_core::lore_codex::HANDCRAFTED_MYTHS.len(),
                "inscriptions_discovered": lc.discovered_inscriptions.len(),
            })),
            "entanglements": {
                "estate_debt_copper": estate_debt,
                "nemesis_alerts": nemesis_alerts,
                "mlm_recruits": mlm_recruits,
                "weather_bets": weather_bets,
                "active_oaths": active_oaths,
                "active_leashes": active_leashes,
            },
            "festival": {
                "year": sim_core::festivals::festival_year(day),
                "ghost_stock_left": sim_core::festivals::ghost_stock_remaining(self.game.sim.festivals(), day),
                "active": self.game.sim.active_festival().map(|f| {
                    let yr = sim_core::festivals::festival_year(day);
                    let prize_ready = self.game.sim.festivals().claimed_yearly_bonuses.get(f.id()) != Some(&yr);
                    json!({
                        "label": f.label(),
                        "days": f.days_text(),
                        "summary": f.summary(),
                        "yearly_prize_ready": prize_ready,
                    })
                }),
                "lanterns_released": self.game.sim.festivals().lanterns_released,
                "qingming_offerings": self.game.sim.festivals().qingming_offerings,
                "mid_autumn_toasts": self.game.sim.festivals().mid_autumn_toasts,
                "ghost_trades_made": self.game.sim.festivals().ghost_trades_made,
            },
            "wulin_assembly": {
                "active_on_peak": self.game.sim.wulin_assembly().active_on_peak,
                "assemblies_won": self.game.sim.wulin_assembly().assemblies_won,
                "next_assembly_day": self.game.sim.wulin_assembly().next_assembly_day,
                "pursuit_ambush_armed": self.game.sim.wulin_assembly().pursuit_ambush_armed,
                "five_greats": self.game.sim.wulin_assembly().five_greats,
            },
            "legacy": {
                "weiqi_matches_won": self.game.sim.legacy_arts().weiqi_matches_won,
                "guqin_duets_played": self.game.sim.legacy_arts().guqin_duets_played,
                "sweeper_epiphanies": self.game.sim.legacy_arts().sweeper_epiphanies,
                "chuan_gong_count": self.game.sim.legacy_arts().chuan_gong_history.len(),
                "carved_poems": self.game.sim.legacy_arts().carved_poems.iter().rev().take(4).map(|p| json!({
                    "title": p.title,
                    "author": p.author,
                    "verse": p.verse,
                    "site_name": p.site_name,
                    "admirers": p.admirers,
                })).collect::<Vec<_>>(),
                "carved_caves": self.game.sim.legacy_arts().inheritance_caves.iter().rev().take(4).map(|c| json!({
                    "id": c.id,
                    "founder_name": c.founder_name,
                    "site_name": c.site_name,
                    "epitaph": c.epitaph,
                    "art_name": c.art_name,
                    "claimed_by": c.claimed_by,
                })).collect::<Vec<_>>(),
            },
            "standing": {
                "face": self.game.sim.jianghu_code().face,
                "face_tier": self.game.sim.jianghu_code().face_tier_label(),
                "public_renown": self.game.sim.jianghu_code().public_renown,
                "secret_karma": self.game.sim.jianghu_code().secret_karma,
                "weijunzi_active": self.game.sim.jianghu_code().is_weijunzi_hypocrite(),
                "unmasked_hypocrite": self.game.sim.jianghu_code().unmasked_hypocrite,
                "active_evidence": self.game.sim.jianghu_code().active_evidence_count(),
                "unpaid_debts": self.game.sim.jianghu_code().unpaid_debt_count(),
                "active_feuds": self.game.sim.jianghu_code().active_feud_count(),
                "local_heat": sim_core::crime_justice::active_local_heat(w),
                "alert_label": sim_core::crime_justice::active_alert_level(w).label(),
                "bounty_posted": w
                    .get_resource::<sim_core::crime_justice::CrimeJusticeState>()
                    .and_then(|cj| cj.ledgers.get(&sim_core::crime_justice::current_settlement_key(w)))
                    .is_some_and(|l| l.bounty_posted),
                "active_warrant": w
                    .get_resource::<sim_core::mortal_empire::MortalEmpireState>()
                    .and_then(|e| e.active_jinyiwei_warrant.as_ref())
                    .map(|wr| json!({
                        "target_name": wr.target_name,
                        "charge": wr.charge,
                        "target_site": wr.target_site,
                        "x": wr.x,
                        "y": wr.y,
                        "reward_copper": wr.reward_copper,
                    })),
                "title_epithet": sim_core::titles_epithets::format_title_epithet_badge(w, player),
                "unclaimed_caves": self.game.sim.legacy_arts().inheritance_caves.iter().filter(|c| c.claimed_by.is_none()).count(),
                "first_cave_loc": self.game.sim.legacy_arts().inheritance_caves.iter().find(|c| c.claimed_by.is_none()).map(|c| format!("{} [{},{}]", c.site_name, c.overworld_xy.0, c.overworld_xy.1)),
            },
            "duel_desk": duel_desk,
        })
        .to_string()

    }

    pub(super) fn build_clan_json(&mut self, sub_arg: &str, player: sim_core::Entity, player_copper: u64, player_stones: u32) -> String {
        let _ = (sub_arg, player, player_copper, player_stones);
        let tree = self.game.sim.family_tree_view();
        let pid = self.game.sim.world().get::<StableId>(player).map_or(0, |s| s.0);
        let pname = self
            .game
            .sim
            .world()
            .get::<DisplayName>(player)
            .map_or_else(|| "Protagonist".to_string(), |n| n.0.clone());
        let (p_off, p_epi) = sim_core::titles_epithets::display_title_and_epithet(self.game.sim.world(), player);
        let p_realm = self
            .game
            .sim
            .world()
            .get::<Cultivation>(player)
            .and_then(|c| self.game.sim.content().realms.get(&c.realm).map(|r| r.stage_label(c.stage)))
            .unwrap_or_else(|| "Mortal".to_string());
        let mut elders = Vec::new();
        let mut peers = Vec::new();
        let mut children = Vec::new();
        for m in &tree.members {
            let epi = self
                .game
                .sim
                .entity_by_id(StableId(m.id))
                .map(|e| sim_core::titles_epithets::format_title_epithet_badge(self.game.sim.world(), e))
                .unwrap_or_default();
            let card = json!({
                "id": m.id,
                "name": m.name,
                "bond": m.bond,
                "age": m.age.unwrap_or(0),
                "stage": m.stage,
                "alive": m.alive,
                "can_succeed": m.can_succeed,
                "epithet": epi,
            });
            match m.bond.as_str() {
                "parent" | "Parent" | "master" | "Master" => elders.push(card),
                "child" | "Child" | "disciple" | "Disciple" => children.push(card),
                _ => peers.push(card),
            }
        }
        let ancestors: Vec<Value> = tree
            .ancestors
            .iter()
            .map(|a| {
                json!({
                    "id": a.id,
                    "name": a.name,
                    "realm": a.realm,
                    "age": a.age,
                    "cause": a.cause,
                    "epithet": a.epithet,
                })
            })
            .collect();
        let clan_set = self.game.sim.world().resource::<ClanState>().heirlooms.clone();
        let mut consecratable = Vec::new();
        if let Some(inv) = self.game.sim.world().get::<Inventory>(player) {
            for &ie in &inv.items {
                let sid = self.game.sim.world().get::<StableId>(ie).map_or(0, |s| s.0);
                let nm = display_name(self.game.sim.world(), ie);
                consecratable.push(json!({
                    "sid": sid,
                    "name": nm,
                    "is_heirloom": clan_set.contains(&sid),
                }));
            }
        }
        let romance_pref = self.game.sim.romance_pref_label().to_string();
        let lb = self.game.sim.living_bonds();
        let pending_events: Vec<Value> = lb
            .pending_events
            .iter()
            .map(|e| {
                json!({
                    "id": e.id,
                    "day": e.day,
                    "actor_name": e.actor_name,
                    "title": e.title,
                    "summary": e.summary,
                    "choices": e.choices,
                })
            })
            .collect();
        let clan_cur_day = self
            .game
            .sim
            .world()
            .get_resource::<sim_core::systems::GameTime>()
            .map_or(1, |t| t.day() as u32 + 1);
        let active_duel_bet = lb.active_duel_bet.as_ref().map(|b| {
            json!({
                "wager": b.wager,
                "bet_on_self": b.bet_on_self,
                "masked": b.masked,
                "payout_mult": if !b.bet_on_self && b.masked { 4 } else { 2 },
            })
        });
        let duel_pacts: Vec<Value> = lb
            .duel_pacts
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let days_left = (p.due_day as i32) - (clan_cur_day as i32);
                json!({
                    "idx": i,
                    "rival_name": p.rival_name,
                    "faction_name": p.faction_name,
                    "due_day": p.due_day,
                    "days_left": days_left,
                    "overdue": !p.resolved && days_left <= 0,
                    "resolved": p.resolved,
                    "won": p.won,
                })
            })
            .collect();
        let roaming_heirs: Vec<Value> = lb
            .roaming_heirs
            .iter()
            .map(|h| {
                json!({
                    "npc_id": h.npc_id,
                    "name": h.name,
                    "realm_idx": h.realm_idx,
                    "age": h.age,
                    "tianji_ranked": h.tianji_ranked,
                    "current_region": h.current_region,
                })
            })
            .collect();
        let jade_letters: Vec<Value> = lb
            .jade_letters
            .iter()
            .rev()
            .take(8)
            .map(|l| {
                json!({
                    "id": l.id,
                    "day": l.day,
                    "sender_name": l.sender_name,
                    "title": l.title,
                    "body": l.body,
                    "gift_copper": l.gift_copper,
                    "claimed": l.claimed,
                    "is_distress": l.is_distress,
                })
            })
            .collect();

        // Overhaul #1: Heart-Demon Oaths & Loopholes, Personal Disciples, Spirit Tablets & Unveiled Obsessions.
        let w = self.game.sim.world();
        let reg = self.game.sim.content();
        let today = w.resource::<sim_core::systems::GameTime>().day() as u32;
        let ppos = w.get::<GridPos>(player).copied().unwrap_or_default();
        let player_wit = w
            .get::<sim_core::persona_stats::PersonaStats>(player)
            .map_or(50u32, |p| p.wit as u32);
        let player_silver_tongue = sim_core::skills::skill_level(
            w,
            player,
            sim_core::skills::SkillId::SilverTongue,
        );
        let oath_lawyer_ready = player_wit >= 55 || player_silver_tongue >= 5;
        let graph = w.resource::<sim_core::social::SocialGraph>();

        let oaths_ledger: Vec<Value> = w
            .get_resource::<sim_core::oaths::OathLedger>()
            .map(|ol| {
                ol.oaths
                    .iter()
                    .filter(|o| o.swearer == pid || o.counterparty == pid)
                    .map(|o| {
                        let is_swearer = o.swearer == pid;
                        let partner_sid = if is_swearer { o.counterparty } else { o.swearer };
                        let partner_name = graph
                            .names
                            .get(&partner_sid)
                            .cloned()
                            .unwrap_or_else(|| "Unknown".to_string());
                        let days_left = o
                            .expires_day
                            .map(|exp| exp.saturating_sub(today) as i64)
                            .unwrap_or(-1);
                        let currently_binds = if o.broken {
                            false
                        } else if is_swearer {
                            sim_core::oaths::clause_currently_binds(w, player, o.clause)
                        } else {
                            true
                        };
                        json!({
                            "id": o.id,
                            "kind": o.kind.key(),
                            "kind_label": o.kind.label(),
                            "clause": o.clause.key(),
                            "clause_label": o.clause.label(),
                            "clause_summary": o.kind.clause_summary(),
                            "partner_sid": partner_sid,
                            "partner_name": partner_name,
                            "role": if is_swearer { "swearer" } else { "counterparty" },
                            "days_left": days_left,
                            "broken": o.broken,
                            "is_loophole": o.clause != sim_core::oaths::OathClause::Standard,
                            "currently_binds": currently_binds,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let mut adjacent_oath_targets: Vec<Value> = Vec::new();
        for er in w.iter_entities() {
            if er.id() == player
                || er.contains::<Dead>()
                || !er.contains::<sim_core::components::Persona>()
            {
                continue;
            }
            let Some(gp) = er.get::<GridPos>() else { continue };
            if gp.chebyshev(ppos) > 1 {
                continue;
            }
            let sid = er.get::<StableId>().map_or(0, |s| s.0);
            let nm = display_name(w, er.id());
            let r_lbl = er
                .get::<Cultivation>()
                .and_then(|c| reg.realms.get(&c.realm).map(|r| r.name.clone()))
                .unwrap_or_else(|| "Mortal".to_string());
            adjacent_oath_targets.push(json!({
                "sid": sid,
                "name": nm,
                "realm": r_lbl,
            }));
        }

        let player_qi = w
            .get::<sim_core::components::Qi>(player)
            .map_or(0, |q| q.current);
        let mut disc_list: Vec<Value> = Vec::new();
        if let Some(rels) = graph.relations.get(&pid) {
            for (&other_sid, rel) in rels {
                if !rel.bonds.contains(&sim_core::social::Bond::Disciple) {
                    continue;
                }
                let Some(de) = self.game.sim.entity_by_id(StableId(other_sid)) else {
                    continue;
                };
                if w.get::<Dead>(de).is_some()
                    || w.get::<sim_core::sect::ColonistAi>(de).is_some()
                {
                    continue;
                }
                let dname = display_name(w, de);
                let dc = w.get::<Cultivation>(de);
                let d_realm = dc
                    .and_then(|c| reg.realms.get(&c.realm).map(|r| r.name.clone()))
                    .unwrap_or_else(|| "Mortal".to_string());
                let d_stage = dc.map_or(1, |c| c.stage);
                let d_method = dc
                    .and_then(|c| c.method.as_ref())
                    .and_then(|mid| reg.methods.get(mid).map(|m| m.name.clone()))
                    .unwrap_or_else(|| "None".to_string());
                let bt_aid = dc.map_or(0, |c| c.breakthrough_aid);
                let trained_today = dc.is_some_and(|c| c.last_train_day == today && today > 0);
                let adjacent = w
                    .get::<GridPos>(de)
                    .is_some_and(|gp| gp.chebyshev(ppos) <= 1);
                let can_impart_today = adjacent && !trained_today && player_qi >= 5;
                disc_list.push(json!({
                    "sid": other_sid,
                    "name": dname,
                    "realm": d_realm,
                    "stage": d_stage,
                    "method": d_method,
                    "breakthrough_aid": bt_aid,
                    "adjacent": adjacent,
                    "trained_today": trained_today,
                    "can_impart_today": can_impart_today,
                    "qi_cost": 5,
                }));
            }
        }
        let disc_count = disc_list.len();

        let mut carried_tablets = 0u32;
        let mut carried_incense = 0u32;
        if let Some(inv) = w.get::<Inventory>(player) {
            for &ie in &inv.items {
                if let Some(k) = w.get::<ItemKind>(ie) {
                    if k.0 == "soul_cleansing_incense" {
                        carried_incense += 1;
                    }
                    if reg.items.get(&k.0).is_some_and(|d| d.enshrines_tablet) {
                        carried_tablets += 1;
                    }
                }
            }
        }
        let player_copper = w.get::<Wallet>(player).map_or(0, |wl| wl.total_copper_value());
        let pending_altar_drops = w
            .get_resource::<sim_core::immortal::ImmortalState>()
            .map_or(0, |im| im.smuggled_altar_blessings);
        let mut tablets: Vec<Value> = Vec::new();
        for er in w.iter_entities() {
            let Some(tab) = er.get::<sim_core::components::SpiritTablet>() else {
                continue;
            };
            let tsid = er.get::<StableId>().map_or(0, |s| s.0);
            let adjacent = er
                .get::<GridPos>()
                .is_some_and(|gp| gp.chebyshev(ppos) <= 1);
            let counsel_ready_today = tab.last_counsel_day != today.max(1);
            let guard_dmg = 4 + tab.realm_order.max(1) as i32 * 3;
            tablets.push(json!({
                "sid": tsid,
                "ancestor_name": tab.ancestor_name,
                "ancestor_realm": tab.ancestor_realm,
                "realm_order": tab.realm_order,
                "incense_turns": tab.incense_turns,
                "adjacent": adjacent,
                "counsel_ready_today": counsel_ready_today,
                "guard_dmg": guard_dmg,
            }));
        }

        let mut unveiled_obsessions: Vec<Value> = Vec::new();
        if let Some(obs_ledger) = w.get_resource::<sim_core::oaths::ObsessionLedger>() {
            for entry in obs_ledger.0.values() {
                if entry.target != pid {
                    continue;
                }
                let Some(he) = self.game.sim.entity_by_id(StableId(entry.holder)) else {
                    continue;
                };
                if w.get::<Dead>(he).is_some() {
                    continue;
                }
                let known = entry.mask_slipped
                    || self.game.sim.known_obsession(player, he).is_some();
                if !known {
                    continue;
                }
                let hname = display_name(w, he);
                let adjacent = w
                    .get::<GridPos>(he)
                    .is_some_and(|gp| gp.chebyshev(ppos) <= 1);
                let res_lbl = match entry.resolution {
                    Some(sim_core::oaths::ObsessionResolution::RideOrDie) => "ride_or_die",
                    Some(sim_core::oaths::ObsessionResolution::Tempered) => "tempered",
                    Some(sim_core::oaths::ObsessionResolution::SecludedFury) => "secluded_fury",
                    None => "unresolved",
                };
                let can_resolve =
                    adjacent && entry.obsession >= 40 && entry.resolution.is_none();
                unveiled_obsessions.push(json!({
                    "sid": entry.holder,
                    "name": hname,
                    "obsession": entry.obsession,
                    "resolution": res_lbl,
                    "stolen_keepsakes": entry.stolen_keepsakes,
                    "adjacent": adjacent,
                    "can_resolve": can_resolve,
                }));
            }
        }

        json!({
            "ok": true,
            "tab": "clan",
            "clan_name": tree.clan_name,
            "generation": tree.generation,
            "reputation": tree.clan_reputation,
            "romance_pref": romance_pref,
            "player_card": {
                "id": pid,
                "name": pname,
                "realm": p_realm,
                "title": p_off.unwrap_or_default(),
                "epithet": p_epi.unwrap_or_default(),
            },
            "ancestors": ancestors,
            "elders": elders,
            "peers": peers,
            "children": children,
            "heirlooms": tree.heirlooms,
            "consecratable": consecratable,
            "pending_events": pending_events,
            "duel_pacts": duel_pacts,
            "active_duel_bet": active_duel_bet,
            "roaming_heirs": roaming_heirs,
            "jade_letters": jade_letters,
            "oath_lawyer_ready": oath_lawyer_ready,
            "player_wit": player_wit,
            "player_silver_tongue": player_silver_tongue,
            "oaths_ledger": oaths_ledger,
            "adjacent_oath_targets": adjacent_oath_targets,
            "personal_disciples": {
                "count": disc_count,
                "max": sim_core::oaths::MAX_PERSONAL_DISCIPLES,
                "player_qi": player_qi,
                "list": disc_list,
            },
            "spirit_tablets": {
                "carried_tablets": carried_tablets,
                "carried_incense": carried_incense,
                "player_copper": player_copper,
                "pending_altar_drops": pending_altar_drops,
                "tablets": tablets,
            },
            "unveiled_obsessions": unveiled_obsessions,
        })
        .to_string()

    }

    pub(super) fn handle_almanac_action(&mut self, act: &str, arg1: i64, arg2: &str) -> Result<String, String> {
        match ("almanac", act) {
            ("almanac", "gate_challenge") => self.game.sim.start_gate_challenge(),
            ("almanac", "enter_tournament") => self.game.sim.enter_tournament(),
            ("almanac", "visit_teahouse") => self.game.sim.visit_teahouse(),
            ("almanac", "concede_duel") => self.game.sim.concede_honor_duel(),
            ("almanac", "live_duel_pact") => self.game.sim.start_live_three_year_duel(arg1.max(0) as usize),
            ("almanac", "duel_bet_self") => self.game.sim.place_teahouse_duel_bet(true, arg1.clamp(10, 500) as u64),
            ("almanac", "duel_bet_dive") => self.game.sim.place_teahouse_duel_bet(false, arg1.clamp(10, 500) as u64),
            ("almanac", "impostor_act") => {
                let act = match arg2 {
                    "extort" => sim_core::duels::ImpostorAction::ExtortRoyalties,
                    "decoy" => sim_core::duels::ImpostorAction::RecruitDecoy,
                    _ => sim_core::duels::ImpostorAction::ExposeAndSlap,
                };
                self.game.sim.impostor_action_by_sid(arg1.max(0) as u64, act)
            }

            _ => Err(format!("Unknown Jianghu studio action: almanac/{act}")),
        }
    }

    pub(super) fn handle_clan_action(&mut self, act: &str, arg1: i64, arg2: &str) -> Result<String, String> {
        match ("clan", act) {
            ("clan", "cycle_romance") => self
                .game
                .sim
                .cycle_romance_pref()
                .ok_or_else(|| "Unable to cycle romance preference.".to_string()),
            ("clan", "toggle_heirloom") => {
                let target_opt = self
                    .game
                    .sim
                    .world()
                    .iter_entities()
                    .find(|er| er.get::<StableId>().is_some_and(|s| s.0 == arg1.max(0) as u64))
                    .map(|er| er.id());
                match target_opt {
                    Some(target_e) => {
                        self.game.act(sim_core::Action::ToggleHeirloom(target_e));
                        Ok("Updated Clan Heirloom vault.".to_string())
                    }
                    None => Err("Item not found.".to_string()),
                }
            }
            ("clan", "succeed_as") => self.game.sim.succeed_as(arg1.max(0) as u64),
            ("clan", "bond_event") => {
                let choice = arg2.parse::<u8>().unwrap_or(0);
                self.game.sim.resolve_living_bond_event(arg1.max(0) as u64, choice)
            }
            ("clan", "heir_path") => {
                let path = match arg2 {
                    "party" => sim_core::living_bonds::HeirPath::KeepInParty,
                    "sect" => sim_core::living_bonds::HeirPath::AssignToSect,
                    _ => sim_core::living_bonds::HeirPath::SendToRoamJianghu,
                };
                self.game.sim.assign_adult_heir_path(arg1.max(0) as u64, path)
            }
            ("clan", "claim_letter") => self.game.sim.claim_jade_letter(arg1.max(0) as u64),
            ("clan", "duel_pact") => self.game.sim.resolve_three_year_duel_pact(arg1.max(0) as usize),
            ("clan", "live_duel_pact") => self.game.sim.start_live_three_year_duel(arg1.max(0) as usize),
            ("clan", "duel_bet_self") => self.game.sim.place_teahouse_duel_bet(true, arg1.max(10) as u64),
            ("clan", "duel_bet_dive") => self.game.sim.place_teahouse_duel_bet(false, arg1.max(10) as u64),
            ("clan", "carve_inheritance_cave") => self.game.sim.carve_inheritance_cave(arg2, true),
            ("clan", "swear_oath_clause") => {
                let mut parts = arg2.split('|');
                let kind_s = parts.next().unwrap_or("");
                let clause_s = parts.next().unwrap_or("standard");
                match sim_core::oaths::OathKind::from_key(kind_s) {
                    Some(kind) => {
                        let clause = sim_core::oaths::OathClause::from_key(clause_s);
                        self.game
                            .sim
                            .swear_oath_clause(arg1.max(0) as u64, kind, clause)
                    }
                    None => Err(format!("Unknown oath kind: {kind_s}")),
                }
            }
            ("clan", "impart_dao") => self.game.sim.impart_dao_to_disciple(arg1.max(0) as u64),
            ("clan", "enshrine_tablet") => self.game.sim.enshrine_carried_tablet(),
            ("clan", "offer_incense") => self.game.sim.offer_incense_to_tablet(arg1.max(0) as u64),
            ("clan", "embrace_obsession") => self
                .game
                .sim
                .resolve_obsession_action(arg1.max(0) as u64, true),
            ("clan", "rebuke_obsession") => self
                .game
                .sim
                .resolve_obsession_action(arg1.max(0) as u64, false),

            _ => Err(format!("Unknown Jianghu studio action: clan/{act}")),
        }
    }
}
