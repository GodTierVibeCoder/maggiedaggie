//! Phase 3 (`v0.5.30`): Godot bridge endpoints for Death Continuity, Playable Ten-Hall *Diyu*
//! Trial, Same-World New Wanderer / One-Way Retirement, and the Party & Companions Studio.

use crate::XianluSim;
use godot::prelude::*;
use serde_json::{Value, json};
use sim_core::AdvanceOutcome;
use sim_core::companions::{CompanionOrder, active_companion_count, max_companion_party_cap};
use sim_core::components::{
    Body, Companion, Cultivation, Dead, DirectPlayerControl, DisplayName, Health, Inventory,
    ItemKind, Portrait, Qi, StableId,
};
use sim_core::continuity::SPECTRAL_WEAPONS;
use sim_core::systems::{GameTime, TICKS_PER_DAY};

impl XianluSim {
    pub(crate) fn death_continuity_json_impl(&mut self) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from(r#"{"active":false}"#);
        };
        let sim = &mut fe.game.sim;
        let dead = fe.game.outcome == AdvanceOutcome::PlayerDead || sim.all_players_dead();
        if !dead {
            return GString::from(r#"{"active":false}"#);
        }
        let st = sim.diyu_continuity().clone();
        let cd = sim.celestial_diyu().clone();
        let (base_year, world_seed) = {
            let ws = sim.world_state();
            (ws.history.current_year, ws.history.seed)
        };
        let stats = sim.run_stats();
        let (mut name, mut realm, mut karma) = ("Fallen Wanderer".to_string(), "Mortal".to_string(), 0i32);
        if let Some(p) = sim.player() {
            name = sim.world().get::<DisplayName>(p).map_or_else(|| "Wanderer".to_string(), |d| d.0.clone());
            if let Some(c) = sim.cultivation(p) {
                realm = c.stage_label;
            }
            karma = sim.world().get::<Cultivation>(p).map_or(0, |c| c.karma);
        }
        let heirs: Vec<Value> = sim
            .family_tree_view()
            .members
            .into_iter()
            .filter(|m| m.alive && m.can_succeed)
            .map(|m| {
                json!({
                    "id": m.id,
                    "name": m.name,
                    "relation": m.bond,
                    "realm": m.stage,
                })
            })
            .collect();
        let weapons: Vec<Value> = SPECTRAL_WEAPONS
            .iter()
            .map(|(id, label, desc)| json!({ "id": id, "label": label, "desc": desc }))
            .collect();
        let cur_year = base_year + (sim.world().resource::<GameTime>().ticks / (TICKS_PER_DAY * 30)) as u32;

        let out = json!({
            "active": true,
            "name": name,
            "realm": realm,
            "zone": format!("{} (F{}/{})", sim.zone_name(), sim.current_floor() + 1, sim.floor_count()),
            "turns": sim.time().ticks,
            "kills": stats.kills,
            "deepest_floor": stats.deepest_floor + 1,
            "karma": karma,
            "permadeath": fe.game.permadeath,
            "in_diyu_trial": st.in_diyu_trial,
            "diyu_exhausted": st.diyu_revival_exhausted,
            "hell_grudge_escapes": st.hell_grudge_escapes,
            "warden_tier": st.warden_tier_label(),
            "death_zone_label": st.death_zone_label,
            "reincarnation_cycle": cd.reincarnation_cycle,
            "current_year": cur_year,
            "world_seed": world_seed,
            "heirs": heirs,
            "spectral_weapons": weapons,
        })
        .to_string();
        GString::from(out.as_str())
    }

    pub(crate) fn death_continuity_act_impl(&mut self, act: GString, arg: GString) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from(r#"{"ok":false,"message":"No active session."}"#);
        };
        let act_s = act.to_string();
        let arg_s = arg.to_string();
        let res = match act_s.as_str() {
            "enter_diyu" => fe.game.sim.enter_diyu_underworld_trial(&arg_s),
            "complete_diyu" => fe.game.sim.complete_diyu_revival(),
            "drink_meng_po" => fe.game.sim.death_drink_meng_po(),
            "succeed_heir" => match arg_s.parse::<u64>() {
                Ok(hid) => fe.game.sim.succeed_as(hid),
                Err(_) => Err("Invalid heir id.".to_string()),
            },
            _ => Err(format!("Unknown continuity action '{act_s}'.")),
        };
        let out = match res {
            Ok(msg) => {
                fe.game.outcome = fe.game.sim.advance_until_input();
                fe.game.generation += 1;
                fe.game.revision += 1;
                fe.reset_to_gameplay();
                json!({ "ok": true, "message": msg })
            }
            Err(err) => json!({ "ok": false, "message": err }),
        };
        GString::from(out.to_string().as_str())
    }

    pub(crate) fn embark_same_world_custom_impl(
        &mut self,
        spec: Dictionary,
        skip_years: i32,
        retire_living: bool,
    ) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("No active world session.");
        };
        let cspec = crate::char_weaver::spec_from_dict(&spec);
        if !cspec.unbound_sandbox {
            let (spent, budget, _) = sim_core::scenarios::compute_destiny_points(fe.game.sim.content(), &cspec);
            if spent > budget {
                let msg = format!(
                    "Destiny points exceeded ({spent}/{budget}). Balance with Karmic Flaws or enable Unbound Sandbox."
                );
                return GString::from(msg.as_str());
            }
        }
        match fe
            .game
            .sim
            .embark_same_world_wanderer(cspec, skip_years.max(0) as u32, retire_living)
        {
            Ok(_) => {
                fe.game.outcome = fe.game.sim.advance_until_input();
                fe.game.generation += 1;
                fe.game.revision += 1;
                fe.reset_to_gameplay();
                let _ = fe.game.save();
                if fe.game.autosave_enabled {
                    let _ = fe.game.autosave();
                }
                GString::new()
            }
            Err(e) => GString::from(e.as_str()),
        }
    }

    pub(crate) fn hud_phase3_status_json_impl(&mut self) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{}");
        };
        GString::from(fe.hud_phase3_status_json().as_str())
    }

    pub(crate) fn companion_studio_json_impl(&self) -> GString {
        let Some(fe) = self.fe.as_ref() else {
            return GString::from("{}");
        };
        let sim = &fe.game.sim;
        let world = sim.world();
        let Some(player) = world
            .iter_entities()
            .find_map(|er| er.contains::<DirectPlayerControl>().then_some(er.id()))
        else {
            return GString::from("{}");
        };
        let player_sid = world.get::<StableId>(player).map_or(0, |s| s.0);
        let (cap, cap_reason) = max_companion_party_cap(world, player);
        let cur = active_companion_count(world, player_sid);

        let mut party: Vec<Value> = Vec::new();
        for er in world.iter_entities() {
            if er.get::<Dead>().is_some() || er.get::<Companion>().is_none_or(|c| c.leader != player_sid) {
                continue;
            }
            let e = er.id();
            let sid = er.get::<StableId>().map_or(0, |s| s.0);
            let name = er.get::<DisplayName>().map_or_else(|| "Companion".to_string(), |d| d.0.clone());
            let (hp, max_hp) = er.get::<Health>().map_or((0, 1), |h| (h.current, h.max.max(1)));
            let (qi, max_qi) = er.get::<Qi>().map_or((0, 0), |q| (q.current, q.max));
            let ord = er.get::<CompanionOrder>().cloned().unwrap_or_default();
            let realm = er
                .get::<Cultivation>()
                .and_then(|c| sim.content().realms.get(&c.realm).map(|r| format!("{} (S{})", r.name, c.stage + 1)))
                .unwrap_or_else(|| "Mortal".to_string());
            let prog = er.get::<Cultivation>().map_or(0, |c| c.progress);
            let mut equipped: Vec<Value> = Vec::new();
            if let Some(body) = er.get::<Body>() {
                for p in &body.parts {
                    if let Some(ie) = p.equipped {
                        let isid = world.get::<StableId>(ie).map_or(0, |s| s.0);
                        let iname = sim_core::items::display_name(world, ie);
                        let sprite = world
                            .get::<ItemKind>(ie)
                            .and_then(|k| {
                                sim.content()
                                    .items
                                    .get(&k.0)
                                    .and_then(|d| d.sprite.clone())
                                    .or_else(|| Some(k.0.clone()))
                            })
                            .unwrap_or_default();
                        equipped.push(json!({ "sid": isid, "slot": p.name, "name": iname, "sprite": sprite }));
                    }
                }
            }
            let carried: Vec<Value> = er
                .get::<Inventory>()
                .map(|inv| {
                    inv.items
                        .iter()
                        .map(|&ie| {
                            let isid = world.get::<StableId>(ie).map_or(0, |s| s.0);
                            let sprite = world
                                .get::<ItemKind>(ie)
                                .and_then(|k| {
                                    sim.content()
                                        .items
                                        .get(&k.0)
                                        .and_then(|d| d.sprite.clone())
                                        .or_else(|| Some(k.0.clone()))
                                })
                                .unwrap_or_default();
                            json!({ "sid": isid, "name": sim_core::items::display_name(world, ie), "sprite": sprite })
                        })
                        .collect()
                })
                .unwrap_or_default();
            let cid = er
                .get::<sim_core::components::CreatureKind>()
                .map_or_else(String::new, |k| k.0.clone());
            let c_sprite = sim
                .content()
                .creatures
                .get(&cid)
                .and_then(|d| d.sprite.clone())
                .unwrap_or_else(|| cid.clone());
            let is_c = sim_core::companions::is_construct_companion(world, e);
            let is_b = sim_core::companions::is_beast_companion(world, e);
            let kind_tag = if is_c {
                "construct"
            } else if is_b {
                "beast"
            } else {
                "cultivator"
            };
            let construct_val = if is_c {
                let cp = er.get::<sim_core::components::ConstructPuppet>().cloned().unwrap_or_default();
                let st_id = if cp.tier >= 3 { "mid_spirit_stone" } else { "spirit_stone" };
                let (p_ore, c_ore) = sim_core::crafts::count_craft_material(world, player, "spirit_iron_ore");
                let (p_core, c_core) = sim_core::crafts::count_craft_material(world, player, "beast_core");
                let (p_st, c_st) = sim_core::crafts::count_craft_material(world, player, st_id);
                let (p_rep1, c_rep1) = sim_core::crafts::count_craft_material(world, player, "spirit_stone");
                let (p_rep2, c_rep2) = sim_core::crafts::count_craft_material(world, player, "spirit_iron_ore");
                let can_up = cp.tier < 5;
                let st_lbl = if cp.tier >= 3 { "Mid SS" } else { "SS" };
                json!({
                    "tier": cp.tier,
                    "tier_tag": sim_core::companions::puppet_tier_tag(cp.tier),
                    "core_charge": cp.core_charge,
                    "overclock_turns": cp.overclock_turns,
                    "can_upgrade": can_up,
                    "upgrade_cost_text": format!("2 Ore, 1 Core, 1 {st_lbl}"),
                    "repair_ready": p_rep1.saturating_add(c_rep1).saturating_add(p_rep2).saturating_add(c_rep2) > 0,
                    "upgrade_ready": can_up
                        && p_ore.saturating_add(c_ore) >= 2
                        && p_core.saturating_add(c_core) >= 1
                        && p_st.saturating_add(c_st) >= 1,
                })
            } else {
                Value::Null
            };
            let beast_val = if is_b {
                let tb = er.get::<sim_core::components::TamedBeast>().cloned().unwrap_or_default();
                let feed_ready = ["spirit_beast_bait", "beast_core", "blood_ginseng", "lingzhi", "meat_bun"]
                    .iter()
                    .any(|id| {
                        let (p, c) = sim_core::crafts::count_craft_material(world, player, id);
                        p.saturating_add(c) > 0
                    });
                json!({
                    "stage": tb.bloodline_stage,
                    "stage_label": sim_core::companions::beast_stage_label(tb.bloodline_stage),
                    "xp": tb.bloodline_xp,
                    "next_xp": sim_core::companions::beast_next_xp(tb.bloodline_stage),
                    "affinity": tb.affinity,
                    "feed_ready": feed_ready,
                })
            } else {
                Value::Null
            };
            party.push(json!({
                "sid": sid,
                "name": name,
                "sprite": c_sprite,
                "kind_tag": kind_tag,
                "construct": construct_val,
                "beast": beast_val,
                "realm": realm,
                "progress": prog,
                "hp": hp,
                "max_hp": max_hp,
                "qi": qi,
                "max_qi": max_qi,
                "doctrine": ord.doctrine.id(),
                "doctrine_label": ord.doctrine.label(),
                "auto_pill": ord.auto_pill_heal,
                "bond_xp": ord.bond_xp,
                "equipped": equipped,
                "carried": carried,
                "has_portrait": world.get::<Portrait>(e).is_some(),
            }));
        }
        party.sort_by_key(|v| v["sid"].as_u64().unwrap_or(0));

        let has_beast_bag = sim_core::companions::player_has_beast_bag(world, player);
        let stow_cap = sim_core::companions::menagerie_stow_cap(world, player);
        let stowed_list: Vec<Value> = world
            .resource::<sim_core::companions::MenagerieState>()
            .stowed
            .iter()
            .map(|sc| {
                let (ktag, sub) = if let Some(cp) = &sc.construct {
                    (
                        "construct",
                        format!("{} · Charge {}/100", sim_core::companions::puppet_tier_tag(cp.tier), cp.core_charge),
                    )
                } else if let Some(tb) = &sc.beast {
                    (
                        "beast",
                        format!("{} · {}", tb.affinity, sim_core::companions::beast_stage_label(tb.bloodline_stage)),
                    )
                } else {
                    ("cultivator", "Stowed".to_string())
                };
                json!({
                    "sid": sc.sid,
                    "name": sc.name,
                    "kind_tag": ktag,
                    "sprite": sc.sprite,
                    "hp": sc.hp,
                    "max_hp": sc.max_hp.max(sc.hp).max(1),
                    "subtitle": sub,
                })
            })
            .collect();

        let giveable: Vec<Value> = world
            .get::<Inventory>(player)
            .map(|inv| {
                inv.items
                    .iter()
                    .take(36)
                    .map(|&ie| {
                        let isid = world.get::<StableId>(ie).map_or(0, |s| s.0);
                        let def = world
                            .get::<ItemKind>(ie)
                            .and_then(|k| sim.content().items.get(&k.0));
                        let is_equip = def.is_some_and(|d| d.equip.is_some());
                        let is_pill = def.is_some_and(|d| d.on_use.as_ref().is_some_and(|u| u.heal > 0));
                        let sprite = world
                            .get::<ItemKind>(ie)
                            .and_then(|k| {
                                sim.content()
                                    .items
                                    .get(&k.0)
                                    .and_then(|d| d.sprite.clone())
                                    .or_else(|| Some(k.0.clone()))
                            })
                            .unwrap_or_default();
                        json!({
                            "sid": isid,
                            "name": sim_core::items::display_name(world, ie),
                            "is_equip": is_equip,
                            "is_pill": is_pill,
                            "sprite": sprite,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let out = json!({
            "count": cur,
            "cap": cap,
            "cap_reason": cap_reason,
            "party": party,
            "menagerie": {
                "has_beast_bag": has_beast_bag,
                "stow_cap": stow_cap,
                "stowed": stowed_list,
            },
            "player_items": giveable,
        })
        .to_string();
        GString::from(out.as_str())
    }

    pub(crate) fn companion_studio_act_impl(&mut self, comp_sid: i64, act: GString, arg_sid: i64) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from(r#"{"ok":false,"message":"No active game."}"#);
        };
        let res = fe
            .game
            .sim
            .companion_studio_action(comp_sid.max(0) as u64, &act.to_string(), arg_sid.max(0) as u64);
        fe.game.revision += 1;
        fe.ui.revision = fe.ui.revision.saturating_add(1);
        let out = match res {
            Ok(msg) => json!({ "ok": true, "message": msg }),
            Err(err) => json!({ "ok": false, "message": err }),
        };
        GString::from(out.to_string().as_str())
    }

    pub(crate) fn companion_portrait_rgba_impl(&self, comp_sid: i64) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_ref() else { return d };
        let Some(ent) = fe.game.sim.entity_by_id(StableId(comp_sid.max(0) as u64)) else { return d };
        let rgba = fe.render_entity_portrait_rgba(ent);
        if rgba.len() == 96 * 96 * 4 {
            d.set("width", 96i64);
            d.set("height", 96i64);
            d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        }
        d
    }
}
