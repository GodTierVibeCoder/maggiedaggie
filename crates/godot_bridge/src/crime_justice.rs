//! Phase 4 (`v0.5.30`): Godot bridge endpoints for Pocket Casing, Real Item Pickpocketing,
//! 4-Stage Settlement Alerts, Arrest Confrontation, Local Yamen Brig, Fencing & Counterfeit Relics.

use crate::XianluSim;
use godot::prelude::*;
use serde_json::{Value, json};
use sim_core::components::{DisplayName, MeridianSeal, StableId};
use sim_core::crime_justice::{
    ArrestChoice, CrimeJusticeState, active_alert_level, carried_stolen_items, constable_tier_label,
    current_settlement_faction, current_settlement_key, is_gong_muffled, player_has_item_kind,
};
use sim_core::tianji_scrolls::TianjiState;

impl XianluSim {
    pub(crate) fn crime_hud_json_impl(&mut self) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from(r#"{"alert_level":0}"#);
        };
        let sim = &mut fe.game.sim;
        let player_opt = sim.player();
        let now = sim.time().ticks;
        let world = sim.world();
        let cj = world.resource::<CrimeJusticeState>();
        let key = current_settlement_key(world);
        let mask_active = world
            .get_resource::<TianjiState>()
            .is_some_and(|t| t.mask_active);
        let ledger = cj.ledgers.get(&key);
        let alert = active_alert_level(world);
        let heat = ledger.map_or(0, |l| l.active_heat(mask_active));
        let cooldown = ledger.map_or(0, |l| l.cooldown_ticks);
        let shutters_locked = ledger.is_some_and(|l| l.shutters_locked);
        let muffled_gongs = cj.muffled_gongs.values().filter(|&&u| u > now).count();

        if alert.code() == 0
            && heat == 0
            && cooldown == 0
            && !shutters_locked
            && muffled_gongs == 0
            && cj.active_sentence.is_none()
            && cj.pending_arrest.is_none()
            && cj.pending_ui_request.is_none()
        {
            return GString::from(r#"{"alert_level":0}"#);
        }

        let (in_brig, seal_layers, has_master_key, stolen_count) = match player_opt {
            Some(p) => (
                world.get::<MeridianSeal>(p).is_some() && cj.active_sentence.is_some(),
                world.get::<MeridianSeal>(p).map_or(0, |m| m.layers),
                player_has_item_kind(world, p, "iron_prison_key"),
                carried_stolen_items(world, p).len(),
            ),
            None => (false, 0, false, 0),
        };
        let sentence_days = cj.active_sentence.as_ref().map_or(0, |s| s.remaining_days);
        let (cellmate_name, cellmate_sid, cellmate_freed) = cj.active_sentence.as_ref().map_or(
            (String::new(), 0u64, false),
            |s| (s.cellmate_name.clone(), s.cellmate_sid.unwrap_or(0), s.cellmate_freed),
        );

        let pending_arrest = cj.pending_arrest.as_ref().map(|a| {
            json!({
                "guard_sid": a.guard_sid,
                "guard_name": a.guard_name,
                "guard_tier": a.guard_tier,
                "guard_tier_label": constable_tier_label(a.guard_tier),
                "faction": a.faction,
                "charges": a.charges,
                "bounty_copper": a.bounty_copper,
                "fine_copper": a.fine_copper,
                "bribe_copper": a.bribe_copper,
                "bribe_chance_pct": a.bribe_chance_pct,
                "stolen_count": a.stolen_count,
                "sentence_days": a.sentence_days,
                "compass_pierced_mask": a.compass_pierced_mask,
            })
        });

        let pending_ui_req = cj.pending_ui_request.clone().unwrap_or_default();

        let out = json!({
            "alert_level": alert.code(),
            "alert_badge": alert.badge(),
            "alert_label": alert.label(),
            "cooldown_ticks": cooldown,
            "bounty_copper": heat,
            "mask_active": mask_active,
            "shutters_locked": shutters_locked,
            "muffled_gongs": muffled_gongs,
            "has_pending_arrest": pending_arrest.is_some(),
            "pending_arrest": pending_arrest,
            "in_brig": in_brig,
            "seal_layers": seal_layers,
            "sentence_days": sentence_days,
            "has_master_key": has_master_key,
            "stolen_count": stolen_count,
            "cellmate_name": cellmate_name,
            "cellmate_sid": cellmate_sid,
            "cellmate_freed": cellmate_freed,
            "pending_ui_request": pending_ui_req,
        })
        .to_string();
        GString::from(out.as_str())
    }

    pub(crate) fn take_crime_ui_request_impl(&mut self) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("");
        };
        let req = fe
            .game
            .sim
            .world_mut()
            .resource_mut::<CrimeJusticeState>()
            .pending_ui_request
            .take()
            .unwrap_or_default();
        GString::from(req.as_str())
    }

    pub(crate) fn open_pocket_casing_json_impl(&mut self, npc_sid: i64) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from(r#"{"ok":false,"message":"No active game."}"#);
        };
        let sid = npc_sid.max(0) as u64;
        if let Err(err) = fe.game.sim.case_npc_pockets(sid) {
            return GString::from(json!({ "ok": false, "message": err }).to_string().as_str());
        }
        self.pocket_casing_json_impl(npc_sid)
    }

    pub(crate) fn pocket_casing_json_impl(&self, npc_sid: i64) -> GString {
        let Some(fe) = self.fe.as_ref() else {
            return GString::from(r#"{"ok":false,"message":"No active game."}"#);
        };
        let sid = npc_sid.max(0) as u64;
        let out = match fe.game.sim.pocket_casing_view(sid) {
            Ok(v) => {
                let entries: Vec<Value> = v
                    .entries
                    .into_iter()
                    .map(|e| {
                        json!({
                            "item_sid": e.item_sid,
                            "name": e.name,
                            "category": e.category,
                            "weight": (e.weight * 10.0).round() / 10.0,
                            "est_value": e.est_value,
                            "chance_pct": e.chance_pct,
                            "container_count": e.container_count,
                            "is_key_or_token": e.is_key_or_token,
                            "is_ring": e.is_ring,
                            "is_coin": e.is_coin,
                        })
                    })
                    .collect();
                let mut obj = json!({
                    "ok": true,
                    "npc_sid": v.npc_sid,
                    "npc_name": v.npc_name,
                    "realm_name": v.realm_name,
                    "vigilance_lv": v.vigilance_lv,
                    "can_reach": v.can_reach,
                    "factors": v.factors,
                    "entries": entries,
                    "alert_level": v.alert_level.code(),
                    "alert_label": v.alert_label,
                });
                if let Some(m) = obj.as_object_mut() {
                    let mut plantable = Vec::new();
                    if let Some(p) = fe.game.sim.world().iter_entities().find_map(|er| {
                        er.contains::<sim_core::components::DirectPlayerControl>().then_some(er.id())
                    })
                        && let Some(inv) = fe.game.sim.world().get::<sim_core::components::Inventory>(p)
                    {
                        for &ie in &inv.items {
                            if sim_core::storage_stacking::item_locked(fe.game.sim.world(), ie) {
                                continue;
                            }
                            let is_bound = fe
                                .game
                                .sim
                                .world()
                                .get::<sim_core::components::ItemInstance>(ie)
                                .is_some_and(|i| i.bound_to.is_some());
                            if is_bound {
                                continue;
                            }
                            let Some(isid) = fe.game.sim.world().get::<StableId>(ie).map(|s| s.0) else {
                                continue;
                            };
                            if fe
                                .game
                                .sim
                                .world()
                                .resource::<sim_core::family::ClanState>()
                                .heirlooms
                                .contains(&isid)
                            {
                                continue;
                            }
                            let inst = fe.game.sim.world().get::<sim_core::components::ItemInstance>(ie);
                            let is_hot = inst.is_some_and(|i| i.is_stolen() || i.counterfeit);
                            let nm = sim_core::items::display_name(fe.game.sim.world(), ie);
                            plantable.push(json!({
                                "item_sid": isid,
                                "name": nm,
                                "is_hot": is_hot,
                            }));
                        }
                    }
                    m.insert("plantable_items".to_string(), Value::Array(plantable));
                }
                obj
            }
            Err(err) => json!({ "ok": false, "message": err }),
        };
        GString::from(out.to_string().as_str())
    }

    pub(crate) fn crime_action_json_impl(&mut self, act: GString, target_sid: i64, item_sid: i64) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from(r#"{"ok":false,"message":"No active game."}"#);
        };
        let act_s = act.to_string();
        let tsid = target_sid.max(0) as u64;
        let isid = item_sid.max(0) as u64;
        let res: Result<String, String> = match act_s.as_str() {
            "pickpocket_slot" => fe.game.sim.pickpocket_target(tsid, isid),
            "plant_slot" => fe.game.sim.plant_item_on_target(tsid, isid),
            "brig_taunt_cellmate" => fe.game.sim.brig_cellmate_action("taunt"),
            "brig_truce_cellmate" => fe.game.sim.brig_cellmate_action("truce"),
            "brig_free_cellmate" => fe.game.sim.brig_cellmate_action("free_riot"),
            "arrest_pay_fine" => fe.game.sim.resolve_arrest_choice(ArrestChoice::PayFineAndForfeit),
            "arrest_bribe" => fe.game.sim.resolve_arrest_choice(ArrestChoice::AttemptBribe),
            "arrest_surrender" => fe.game.sim.resolve_arrest_choice(ArrestChoice::SurrenderToBrig),
            "arrest_resist" => fe.game.sim.resolve_arrest_choice(ArrestChoice::ResistArrest),
            "serve_sentence" => fe.game.sim.serve_brig_sentence(),
            "use_master_key" => fe.game.sim.use_prison_master_key(),
            "brig_pick_lock" => fe.game.sim.prison_action(sim_core::components::PrisonAction::PickLock),
            "brig_smash" => fe.game.sim.prison_action(sim_core::components::PrisonAction::SmashDoor),
            "brig_bribe" => fe.game.sim.prison_action(sim_core::components::PrisonAction::BribeWarden),
            "launder_item" => fe.game.sim.launder_stolen_items(tsid, &[isid]),
            "launder_all" => fe.game.sim.launder_stolen_items(tsid, &[]),
            "forge_counterfeit" => fe.game.sim.forge_counterfeit_relic(isid),
            "appraise_any" => fe.game.sim.appraise_any_item(isid),
            "peddle_stolen" => fe.game.sim.peddle_stolen_to_vendor(tsid, isid),
            "open_settle_warrant" => {
                let skey = current_settlement_key(fe.game.sim.world());
                let fac = current_settlement_faction(fe.game.sim.world());
                let (gname, gtier) = fe
                    .game
                    .sim
                    .world()
                    .iter_entities()
                    .find_map(|er| {
                        if er.get::<StableId>().is_some_and(|s| s.0 == tsid) {
                            let n = er
                                .get::<DisplayName>()
                                .map_or_else(|| "Constable".to_string(), |d| d.0.clone());
                            let t = er
                                .get::<sim_core::components::CreatureKind>()
                                .map_or(2, |k| sim_core::crime_justice::constable_tier_of(&k.0).max(1));
                            Some((n, t))
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| ("Duty Constable".to_string(), 2));
                sim_core::crime_justice::queue_arrest_confrontation(
                    &mut fe.game.sim,
                    tsid,
                    &gname,
                    gtier,
                    &fac,
                    &skey,
                    false,
                );
                Ok("Stepping forward to settle your warrant...".to_string())
            }
            "check_gong" => {
                let muffled = is_gong_muffled(fe.game.sim.world(), tsid);
                Ok(if muffled {
                    "This gong is muffled with damp silk.".to_string()
                } else {
                    "This gong is live and ready to strike.".to_string()
                })
            }
            _ => Err(format!("Unknown crime action '{act_s}'.")),
        };
        if res.is_ok() {
            fe.game.revision += 1;
        }
        fe.ui.revision = fe.ui.revision.saturating_add(1);
        let out = match res {
            Ok(msg) => json!({ "ok": true, "message": msg }),
            Err(err) => json!({ "ok": false, "message": err }),
        };
        GString::from(out.to_string().as_str())
    }
}
