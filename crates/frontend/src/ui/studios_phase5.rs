//! Phase 5 Split-Pane Studio JSON snapshots & action handlers:
//! - Merchant Trade, Batch Cart, Live Haggle & 3-Round Black-Market Auction Studio
//! - Mood-Reactive Conversational Dialogue Studio with Profession Quick-Action Chips
//! - Consolidated 10-Studio Hub Views (Quests, Sect, Jianghu, World, System)

use crate::input::Frontend;
use crate::ui::menus::execute;
use crate::ui::{MenuCommand, PanelKind, build_modal_with_tab};
use serde_json::{Value, json};
use sim_core::commerce::{BidderId, haggle_session_for};
use sim_core::components::{
    CreatureKind, Cultivation, Dead, DisplayName, Faction, HostileAi, Inventory, ItemInstance,
    ItemKind, NeutralAi, Persona, SpiritRoot, StableId, Wallet,
};
use sim_core::content::{ItemCategory, Mood};
use sim_core::interact::{can_trade_entities, in_trade_reach, mood_toward, opinion, traits_of};
use sim_core::mortal_empire::{CapitalGateChoice, ImperialAction};
use sim_core::persona_stats::PersonaStats;
use sim_core::skills::{LearnedSkills, SkillId};
use sim_core::storage_stacking::{gear_delta_for, item_locked};
use sim_core::{Action, Entity, GridPos};
use std::collections::BTreeMap;

/// Structured JSON view of loaded mods, validation errors, quarantine list, and definition overrides.
pub fn format_mod_report_json(
    r: &sim_core::content::ModValidationReport,
    mods_dir: &str,
) -> String {
    let loaded_mods: Vec<Value> = r
        .loaded_mods
        .iter()
        .map(|m| {
            json!({
                "id": m.id,
                "name": m.name,
                "version": m.version,
                "description": m.description,
                "dependencies": m.dependencies,
            })
        })
        .collect();
    let errors: Vec<String> = r.errors.iter().map(|e| e.to_string()).collect();
    let overrides: Vec<String> = r.overrides.iter().take(32).cloned().collect();
    json!({
        "ok": true,
        "mods_dir": mods_dir,
        "loaded_count": r.loaded_mods.len(),
        "error_count": r.errors.len(),
        "quarantined_count": r.quarantined_mods.len(),
        "override_count": r.overrides.len(),
        "loaded_mods": loaded_mods,
        "quarantined_mods": r.quarantined_mods,
        "errors": errors,
        "overrides": overrides,
    })
    .to_string()
}

impl Frontend {
    /// Return structured Mod Manager diagnostics for the active frontend run.
    pub fn mod_manager_json(&self) -> String {
        format_mod_report_json(&self.game.mod_report, "")
    }
}

fn find_entity_by_sid(fe: &Frontend, sid: u64) -> Option<Entity> {
    if sid == 0 {
        return None;
    }
    fe.game
        .sim
        .world()
        .iter_entities()
        .find_map(|er| er.get::<StableId>().is_some_and(|s| s.0 == sid).then_some(er.id()))
}

fn item_cat_bucket(cat: ItemCategory) -> &'static str {
    match cat {
        ItemCategory::Pill | ItemCategory::Food => "pills",
        ItemCategory::Weapon | ItemCategory::Armor | ItemCategory::Tool | ItemCategory::Trinket => "gear",
        ItemCategory::Manual => "manuals",
        _ => "mats",
    }
}

fn quality_str(fe: &Frontend, e: Entity) -> String {
    let world = fe.game.sim.world();
    world
        .get::<ItemInstance>(e)
        .map(|i| i.quality.clone())
        .unwrap_or_default()
}

fn delta_label(fe: &Frontend, actor: Entity, item: Entity) -> String {
    gear_delta_for(fe.game.sim.world(), actor, item)
        .map(|d| {
            let mut parts = Vec::new();
            if d.atk_delta != 0 {
                parts.push(format!("{:+}A", d.atk_delta));
            }
            if d.def_delta != 0 {
                parts.push(format!("{:+}D", d.def_delta));
            }
            if parts.is_empty() { String::new() } else { format!("[{}]", parts.join("/")) }
        })
        .unwrap_or_default()
}

fn role_label_for(kind: &str, dname: &str) -> &'static str {
    if dname == "Vermilion Gate Warden" || dname == "Forbidden Palace Warden" {
        return "Imperial Gate Warden";
    }
    if kind.contains("beggar") || dname.contains("Beggar") || dname.contains("Nine-Knots") {
        return "Beggars' Sect";
    }
    if dname.contains("Monk") || dname.contains("Golden Bell") {
        return "Monastic Order";
    }
    match kind {
        "merchant" => "Merchant · Stall",
        "herbalist" => "Herbalist · Pills",
        "blacksmith" => "Blacksmith · Anvil",
        "shadow_broker" => "Broker · Auction",
        "sect_elder" => "Sect Elder · Trials",
        "sect_recruiter" => "Sect Envoy Recruiter",
        "village_elder" => "Village Elder",
        "sect_disciple" => "Sect Disciple",
        "innkeeper" => "Tavern Keeper",
        _ => "Jianghu Traveler",
    }
}

fn mood_label_and_pct(mood: Mood, op: i32) -> (&'static str, i32) {
    let pct = ((op + 100) * 100 / 200).clamp(0, 100);
    let lbl = match mood {
        Mood::Warm => "Warm",
        Mood::Cold => "Cold",
        Mood::Neutral => "Neutral",
    };
    (lbl, pct)
}

fn resolve_vendor_or_nearest(fe: &Frontend, vendor_sid: u64, player: Entity) -> Option<(Entity, u64)> {
    if vendor_sid != 0
        && let Some(e) = find_entity_by_sid(fe, vendor_sid)
        && can_trade_entities(fe.game.sim.world(), player, e)
    {
        return Some((e, vendor_sid));
    }
    let ppos = fe.game.sim.world().get::<GridPos>(player).copied()?;
    fe.game
        .sim
        .world()
        .iter_entities()
        .filter_map(|er| {
            let e = er.id();
            if !can_trade_entities(fe.game.sim.world(), player, e) {
                return None;
            }
            let pos = er.get::<GridPos>()?;
            let sid = er.get::<StableId>()?.0;
            let k = er.get::<CreatureKind>().map(|c| c.0.as_str()).unwrap_or("");
            let is_vendor_role = matches!(k, "merchant" | "herbalist" | "blacksmith" | "shadow_broker");
            let reachable = in_trade_reach(fe.game.sim.world(), player, e);
            if !reachable && !is_vendor_role {
                return None;
            }
            Some((!reachable, !is_vendor_role, pos.chebyshev(ppos), e, sid))
        })
        .min_by_key(|(nr, nv, d, _, _)| (*nr, *nv, *d))
        .map(|(_, _, _, e, sid)| (e, sid))
}

fn auction_view_json(fe: &mut Frontend, player: Entity) -> Value {
    let can_auction = fe.game.sim.in_auction_hub();
    let consignable: Vec<Value> = fe
        .game
        .sim
        .world()
        .get::<Inventory>(player)
        .map(|iv| iv.items.clone())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| {
            let world = fe.game.sim.world();
            if item_locked(world, item) || sim_core::items::currency_kind_of(world, item).is_some() {
                return None;
            }
            let sid = world.get::<StableId>(item)?.0;
            let name = sim_core::items::display_name(world, item);
            Some(json!({ "sid": sid, "name": name }))
        })
        .take(16)
        .collect();

    let in_hall = fe.game.sim.in_auction_hall();
    let estate_boxes_carried = fe.game.sim.world().get::<Inventory>(player).map_or(0usize, |inv| {
        inv.items
            .iter()
            .filter(|&&e| fe.game.sim.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "cursed_estate_box"))
            .count()
    });
    let Some(av) = fe.game.sim.auction_view() else {
        return json!({
            "active": false,
            "can_auction": can_auction,
            "in_auction_hall": in_hall,
            "estate_boxes_carried": estate_boxes_carried,
            "finished": false,
            "consignable_items": consignable,
        });
    };
    let bidders: Vec<Value> = av
        .bidders
        .iter()
        .map(|b| {
            json!({
                "name": b.name,
                "faction": b.faction,
                "rank_note": b.rank_note,
                "folded": b.folded,
                "max_budget": b.max_budget,
            })
        })
        .collect();
    let won_by_npcs: Vec<Value> = av
        .won_by_npcs
        .iter()
        .enumerate()
        .map(|(idx, w)| {
            let item_name = w.item.name.clone().unwrap_or_else(|| "Won Lot".to_string());
            json!({
                "idx": idx,
                "winner_name": w.winner_name,
                "winner_faction": w.winner_faction,
                "item_name": item_name,
                "price_paid": w.price_paid,
                "stalked": w.stalked,
            })
        })
        .collect();
    json!({
        "active": true,
        "can_auction": can_auction,
        "in_auction_hall": in_hall,
        "estate_boxes_carried": estate_boxes_carried,
        "finished": av.finished,
        "session_day": av.session_day,
        "lot_title": av.lot_title,
        "category_note": av.category_note,
        "reserve_copper": av.reserve_copper,
        "contraband": av.contraband,
        "consigned_by_player": av.consigned_by_player,
        "round": av.round,
        "high_bid": av.high_bid,
        "high_bidder_label": av.high_bidder_label,
        "player_leads": av.high_bidder == Some(BidderId::Player),
        "min_raise": av.min_raise,
        "jump_bid": av.jump_bid,
        "active_lot": av.active_lot,
        "total_lots": av.total_lots,
        "player_copper": av.player_copper,
        "status_line": av.status_line,
        "bidders": bidders,
        "won_by_npcs": won_by_npcs,
        "consignable_items": consignable,
        "tier": av.tier,
        "tier_label": av.tier_label,
        "war_heat": av.war_heat,
    })
}

impl Frontend {
    /// 96x96 RGBA portrait bytes for any live entity identified by `StableId` (`0` = player).
    pub fn entity_portrait_rgba(&mut self, sid: u64) -> Vec<u8> {
        let target = if sid == 0 {
            self.game.sim.player()
        } else {
            find_entity_by_sid(self, sid)
        };
        let Some(e) = target else { return Vec::new() };
        self.render_entity_portrait_rgba(e)
    }

    /// Split-pane JSON snapshot for the Trade, Batch Cart, Live Haggle & 3-Round Auction Studio.
    pub fn trade_studio_json(&mut self, vendor_sid: u64) -> String {
        let Some(player) = self.game.sim.controlled_creature() else {
            return json!({ "ok": false, "message": "No active protagonist." }).to_string();
        };
        let auction = auction_view_json(self, player);
        let p_copper = self
            .game
            .sim
            .world()
            .get::<Wallet>(player)
            .map_or(0, |w| w.total_copper_value());
        let p_pouch = self
            .game
            .sim
            .wallet(player)
            .map_or_else(|| "0c".to_string(), |w| w.short_label());

        let Some((merchant, m_sid)) = resolve_vendor_or_nearest(self, vendor_sid, player) else {
            return json!({
                "ok": true,
                "has_vendor": false,
                "vendor_sid": 0,
                "vendor_name": "Black-Market Floor",
                "vendor_role": "Auction Hub",
                "player_copper": p_copper,
                "player_pouch": p_pouch,
                "vendor_items": [],
                "player_items": [],
                "haggle": { "discount_pct": 0, "patience": 100, "rolls": 0, "silver_tongue": 0, "appraisal": 0, "presence": 50 },
                "auction": auction,
            })
            .to_string();
        };

        let in_reach = in_trade_reach(self.game.sim.world(), player, merchant);
        let world = self.game.sim.world();
        let reg = self.game.sim.content();
        let v_name = world
            .get::<DisplayName>(merchant)
            .map_or_else(|| "Merchant".to_string(), |d| d.0.clone());
        let v_kind = world
            .get::<CreatureKind>(merchant)
            .map_or_else(String::new, |k| k.0.clone());
        let v_role = role_label_for(&v_kind, &v_name);
        let v_copper = world.get::<Wallet>(merchant).map_or(0, |w| w.total_copper_value());
        let v_pouch = self
            .game
            .sim
            .wallet(merchant)
            .map_or_else(|| "0c".to_string(), |w| w.short_label());
        let op = opinion(world, merchant, player);
        let (mood_lbl, mood_pct) = mood_label_and_pct(mood_toward(world, merchant, player), op);
        let h = haggle_session_for(world, merchant);
        let silver = world
            .get::<LearnedSkills>(player)
            .map_or(0, |s| s.level(SkillId::SilverTongue));
        let appraisal = world
            .get::<LearnedSkills>(player)
            .map_or(0, |s| s.level(SkillId::Appraisal));
        let presence = world.get::<PersonaStats>(player).map_or(50, |ps| ps.presence);
        let restock_days = self.game.sim.restock_days_remaining(m_sid);

        let is_fence = sim_core::crime_justice::is_underworld_fence(world, merchant);
        // Group identical vendor items into clean stacks (keep distinct procedural curios separate).
        let mut v_groups: BTreeMap<(String, String, u64, String, bool, bool, bool, String), Value> = BTreeMap::new();
        if let Some(minv) = world.get::<Inventory>(merchant) {
            for &it in &minv.items {
                let Some(price) = sim_core::interact::buy_price_copper(world, player, merchant, it) else {
                    continue;
                };
                let Some(def_id) = world.get::<ItemKind>(it).map(|k| k.0.clone()) else { continue };
                let Some(def) = reg.items.get(&def_id) else { continue };
                let Some(sid) = world.get::<StableId>(it).map(|s| s.0) else { continue };
                let inst_opt = world.get::<ItemInstance>(it);
                let unappraised = inst_opt.is_some_and(|i| i.unappraised);
                let counterfeit = inst_opt.is_some_and(|i| i.counterfeit);
                let counterfeit_exposed = inst_opt.is_some_and(|i| i.counterfeit_exposed);
                let curio_opt = inst_opt.and_then(|i| i.curio.as_ref());
                let (has_curio, curio_hidden, curio_epithet, curio_origin, curio_power, curio_drawback, curio_key) =
                    if let Some(c) = curio_opt {
                        if unappraised {
                            (false, true, String::new(), String::new(), String::new(), String::new(), "HIDDEN".to_string())
                        } else {
                            let pwr = c.power.label();
                            let drw = c.quirk_drawback.map(|d| d.label().to_string()).unwrap_or_default();
                            let ck = format!("{}|{}|{}|{}", c.epithet, pwr, drw, c.origin_tag);
                            (true, false, c.epithet.clone(), c.origin_tag.clone(), pwr, drw, ck)
                        }
                    } else {
                        (false, false, String::new(), String::new(), String::new(), String::new(), String::new())
                    };
                let disp_price = if counterfeit_exposed {
                    (price / 5).max(1)
                } else {
                    price
                };
                let name = sim_core::items::display_name(world, it);
                let qual = quality_str(self, it);
                let cat = item_cat_bucket(def.category);
                let key = (
                    def_id.clone(),
                    name.clone(),
                    disp_price,
                    qual.clone(),
                    unappraised,
                    counterfeit,
                    counterfeit_exposed,
                    curio_key.clone(),
                );
                let sprite = def.sprite.clone().unwrap_or_else(|| def_id.clone());
                let sprite_tags = sim_core::furniture::sprite_tags_for_material_item(reg, inst_opt, &def_id).join(",");
                let entry = v_groups.entry(key).or_insert_with(|| {
                    json!({
                        "group_key": format!(
                            "v:{def_id}:{qual}:{disp_price}:{}{}{}:{}",
                            if unappraised { "U" } else { "-" },
                            if counterfeit { "F" } else { "-" },
                            if counterfeit_exposed { "E" } else { "-" },
                            curio_key
                        ),
                        "def_id": def_id,
                        "name": name,
                        "sprite": sprite,
                        "sprite_tags": sprite_tags,
                        "cat": cat,
                        "unit_price": disp_price,
                        "weight": (def.weight * 10.0).round() / 10.0,
                        "quality": qual,
                        "delta": delta_label(self, player, it),
                        "unappraised": unappraised,
                        "counterfeit": counterfeit,
                        "counterfeit_exposed": counterfeit_exposed,
                        "has_curio": has_curio,
                        "curio_hidden": curio_hidden,
                        "curio_epithet": curio_epithet,
                        "curio_origin": curio_origin,
                        "curio_power": curio_power,
                        "curio_drawback": curio_drawback,
                        "sids": [],
                    })
                });
                if let Some(arr) = entry.get_mut("sids").and_then(Value::as_array_mut) {
                    arr.push(json!(sid));
                }
            }
        }

        // Group player's carried items (including locked & [Stolen] items marked clearly; keep distinct curios separate).
        let mut p_groups: BTreeMap<(String, String, u64, String, bool, bool, bool, bool, String), Value> = BTreeMap::new();
        if let Some(pinv) = world.get::<Inventory>(player) {
            for &it in &pinv.items {
                if sim_core::items::currency_kind_of(world, it).is_some() {
                    continue;
                }
                let Some(def_id) = world.get::<ItemKind>(it).map(|k| k.0.clone()) else { continue };
                let Some(def) = reg.items.get(&def_id) else { continue };
                let Some(sid) = world.get::<StableId>(it).map(|s| s.0) else { continue };
                let locked = item_locked(world, it);
                let inst_opt = world.get::<ItemInstance>(it);
                let unappraised = inst_opt.is_some_and(|i| i.unappraised);
                let stolen = inst_opt.is_some_and(|i| i.is_stolen());
                let stolen_from = inst_opt.and_then(|i| i.stolen_from.clone()).unwrap_or_default();
                let counterfeit = inst_opt.is_some_and(|i| i.counterfeit);
                let counterfeit_exposed = inst_opt.is_some_and(|i| i.counterfeit_exposed);
                let curio_opt = inst_opt.and_then(|i| i.curio.as_ref());
                let (has_curio, curio_hidden, curio_epithet, curio_origin, curio_power, curio_drawback, curio_key) =
                    if let Some(c) = curio_opt {
                        if unappraised {
                            (false, true, String::new(), String::new(), String::new(), String::new(), "HIDDEN".to_string())
                        } else {
                            let pwr = c.power.label();
                            let drw = c.quirk_drawback.map(|d| d.label().to_string()).unwrap_or_default();
                            let ck = format!("{}|{}|{}|{}", c.epithet, pwr, drw, c.origin_tag);
                            (true, false, c.epithet.clone(), c.origin_tag.clone(), pwr, drw, ck)
                        }
                    } else {
                        (false, false, String::new(), String::new(), String::new(), String::new(), String::new())
                    };
                let refused_stolen = stolen && !is_fence;
                let launder_cost = if stolen { sim_core::crime_justice::launder_fee_copper(world, it) } else { 0 };
                let sell_price = sim_core::interact::sell_price_copper(world, player, merchant, it).unwrap_or(0);
                let sellable = !locked && !refused_stolen && sell_price > 0;
                let name = sim_core::items::display_name(world, it);
                let qual = quality_str(self, it);
                let cat = item_cat_bucket(def.category);
                let key = (
                    def_id.clone(),
                    name.clone(),
                    sell_price,
                    qual.clone(),
                    locked,
                    stolen,
                    counterfeit,
                    counterfeit_exposed,
                    curio_key.clone(),
                );
                let sprite = def.sprite.clone().unwrap_or_else(|| def_id.clone());
                let sprite_tags = sim_core::furniture::sprite_tags_for_material_item(reg, inst_opt, &def_id).join(",");
                let entry = p_groups.entry(key).or_insert_with(|| {
                    json!({
                        "group_key": format!(
                            "p:{def_id}:{qual}:{sell_price}:{}{}{}{}:{}",
                            if locked { "L" } else { "U" },
                            if stolen { "S" } else { "-" },
                            if counterfeit { "F" } else { "-" },
                            if counterfeit_exposed { "E" } else { "-" },
                            curio_key
                        ),
                        "def_id": def_id,
                        "name": name,
                        "sprite": sprite,
                        "sprite_tags": sprite_tags,
                        "cat": cat,
                        "unit_price": sell_price,
                        "weight": (def.weight * 10.0).round() / 10.0,
                        "quality": qual,
                        "locked": locked,
                        "stolen": stolen,
                        "stolen_from": stolen_from,
                        "refused_stolen": refused_stolen,
                        "launder_cost": launder_cost,
                        "counterfeit": counterfeit,
                        "counterfeit_exposed": counterfeit_exposed,
                        "unappraised": unappraised,
                        "has_curio": has_curio,
                        "curio_hidden": curio_hidden,
                        "curio_epithet": curio_epithet,
                        "curio_origin": curio_origin,
                        "curio_power": curio_power,
                        "curio_drawback": curio_drawback,
                        "sellable": sellable,
                        "sids": [],
                    })
                });
                if let Some(arr) = entry.get_mut("sids").and_then(Value::as_array_mut) {
                    arr.push(json!(sid));
                }
            }
        }

        let carried_wt = sim_core::items::carried_weight(world, player);
        let max_wt = sim_core::items::effective_capacity(world, player);
        let vendor_items: Vec<Value> = v_groups.into_values().collect();
        let player_items: Vec<Value> = p_groups.into_values().collect();

        json!({
            "ok": true,
            "has_vendor": true,
            "in_reach": in_reach,
            "is_fence": is_fence,
            "vendor_sid": m_sid,
            "vendor_name": v_name,
            "vendor_role": v_role,
            "vendor_copper": v_copper,
            "vendor_pouch": v_pouch,
            "player_copper": p_copper,
            "player_pouch": p_pouch,
            "carried_wt": (carried_wt * 10.0).round() / 10.0,
            "max_wt": (max_wt * 10.0).round() / 10.0,
            "opinion": op,
            "mood": mood_lbl,
            "mood_pct": mood_pct,
            "restock_days": restock_days,
            "vendor_items": vendor_items,
            "player_items": player_items,
            "haggle": {
                "discount_pct": h.discount_pct,
                "patience": h.patience,
                "rolls": h.rolls,
                "silver_tongue": silver,
                "appraisal": appraisal,
                "presence": presence,
            },
            "auction": auction,
        })
        .to_string()
    }

    /// Execute an action inside the Trade, Cart, Haggle & 3-Round Auction Studio.
    pub fn trade_studio_action(&mut self, vendor_sid: u64, act: &str, payload_json: &str) -> String {
        let payload: Value = serde_json::from_str(payload_json).unwrap_or(Value::Null);
        let res: Result<String, String> = (|| {
            match act {
                "roll_haggle" => {
                    let player = self.game.sim.controlled_creature().ok_or("No active protagonist.")?;
                    let (_, m_sid) = resolve_vendor_or_nearest(self, vendor_sid, player)
                        .ok_or("No vendor nearby to bargain with.")?;
                    let msg = self.game.sim.roll_merchant_haggle(m_sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "confirm_cart" => {
                    let player = self.game.sim.controlled_creature().ok_or("No active protagonist.")?;
                    let (_, m_sid) = resolve_vendor_or_nearest(self, vendor_sid, player)
                        .ok_or("No vendor nearby to trade with.")?;
                    let buy_sids: Vec<u64> = payload
                        .get("buy_sids")
                        .and_then(Value::as_array)
                        .map(|a| a.iter().filter_map(Value::as_u64).collect())
                        .unwrap_or_default();
                    let sell_sids: Vec<u64> = payload
                        .get("sell_sids")
                        .and_then(Value::as_array)
                        .map(|a| a.iter().filter_map(Value::as_u64).collect())
                        .unwrap_or_default();
                    let msg = self.game.sim.execute_batch_trade(m_sid, &buy_sids, &sell_sids)?;
                    self.prune_depleted_quickbar();
                    self.game.revision += 1;
                    Ok(msg)
                }
                "toggle_lock" => {
                    let sid = payload.get("sid").and_then(Value::as_u64).unwrap_or(0);
                    let msg = self.game.sim.toggle_item_lock(sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "appraise" => {
                    let sid = payload.get("sid").and_then(Value::as_u64).unwrap_or(0);
                    let msg = self.game.sim.appraise_any_item(sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "launder_item" => {
                    let sid = payload.get("sid").and_then(Value::as_u64).unwrap_or(0);
                    let player = self.game.sim.controlled_creature().ok_or("No active protagonist.")?;
                    let (_, m_sid) = resolve_vendor_or_nearest(self, vendor_sid, player)
                        .ok_or("No fence nearby.")?;
                    let msg = self.game.sim.launder_stolen_items(m_sid, &[sid])?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "launder_all" => {
                    let player = self.game.sim.controlled_creature().ok_or("No active protagonist.")?;
                    let (_, m_sid) = resolve_vendor_or_nearest(self, vendor_sid, player)
                        .ok_or("No fence nearby.")?;
                    let msg = self.game.sim.launder_stolen_items(m_sid, &[])?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "peddle_stolen" => {
                    let sid = payload.get("sid").and_then(Value::as_u64).unwrap_or(0);
                    let player = self.game.sim.controlled_creature().ok_or("No active protagonist.")?;
                    let (_, m_sid) = resolve_vendor_or_nearest(self, vendor_sid, player)
                        .ok_or("No vendor nearby.")?;
                    let msg = self.game.sim.peddle_stolen_to_vendor(m_sid, sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "auction_open" => {
                    let msg = self.game.sim.open_auction()?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "enter_auction_hall" => {
                    let msg = self.game.sim.furniture_action(
                        0,
                        sim_core::furniture::FurnitureAction::EnterAuctionHall,
                    )?;
                    self.game.generation += 1;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "exit_auction_hall" => {
                    let msg = self.game.sim.furniture_action(
                        0,
                        sim_core::furniture::FurnitureAction::ExitAuctionHall,
                    )?;
                    self.game.generation += 1;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "gu_pit_20" => {
                    let msg = self.game.sim.enter_gu_pit_match(20, false)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "gu_pit_spike" => {
                    let msg = self.game.sim.enter_gu_pit_match(30, true)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_ware_venom_larva" => {
                    let msg = self.game.sim.studio_buy_ghost_market_ware("venom_larva")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_ware_fox_mask" => {
                    let msg = self.game.sim.studio_buy_ghost_market_ware("fox_mask")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_ware_gu_jar" => {
                    let msg = self.game.sim.studio_buy_ghost_market_ware("gu_jar")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_ware_mirage_silk" => {
                    let msg = self.game.sim.studio_buy_ghost_market_ware("mirage_silk")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_barter_lifespan" => {
                    let msg = self.game.sim.ghost_market_weird_barter("lifespan_relic")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_barter_biaoju" => {
                    let msg = self.game.sim.ghost_market_weird_barter("biaoju_merit_mask")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_barter_shadow" => {
                    let msg = self.game.sim.ghost_market_weird_barter("mortgage_shadow")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_barter_chalice" => {
                    let msg = self.game.sim.ghost_market_weird_barter("mirage_chalice")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "auction_bid_min" => {
                    let msg = self.game.sim.auction_bid(false)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "auction_bid_jump" => {
                    let msg = self.game.sim.auction_bid(true)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "auction_intimidate" => {
                    let msg = self.game.sim.auction_intimidate()?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "auction_gross_out" => {
                    let msg = self.game.sim.auction_unmask_stench()?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "auction_pass" => {
                    let msg = self.game.sim.auction_pass()?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "auction_consign" => {
                    let sid = payload.get("sid").and_then(Value::as_u64).unwrap_or(0);
                    let item = find_entity_by_sid(self, sid).ok_or("Item not found in your pack.")?;
                    let msg = self.game.sim.auction_consign(item)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "auction_stalk" => {
                    let idx = payload.get("idx").and_then(Value::as_u64).unwrap_or(0) as u8;
                    let msg = self.game.sim.auction_stalk_winner(idx)?;
                    self.game.generation += 1;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "crack_estate_box" => {
                    let sid = payload.get("sid").and_then(Value::as_u64).unwrap_or(0);
                    let msg = self.game.sim.crack_estate_mystery_box(sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                _ => Err(format!("Unknown trade action '{act}'.")),
            }
        })();
        self.ui.revision = self.ui.revision.saturating_add(1);
        match res {
            Ok(msg) => json!({ "ok": true, "message": msg }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }

    /// Snapshot for the Mood-Reactive Conversational Dialogue Studio.
    pub fn dialogue_studio_json(&mut self, npc_sid: u64) -> String {
        let Some(player) = self.game.sim.controlled_creature() else {
            return json!({ "ok": false, "message": "No active protagonist." }).to_string();
        };
        let npc_opt = if npc_sid != 0 {
            find_entity_by_sid(self, npc_sid)
        } else {
            let ppos = self.game.sim.world().get::<GridPos>(player).copied();
            ppos.and_then(|pp| {
                self.game
                    .sim
                    .world()
                    .iter_entities()
                    .filter_map(|er| {
                        let e = er.id();
                        if e == player
                            || er.get::<Dead>().is_some()
                            || er.get::<HostileAi>().is_some()
                            || er.get::<Persona>().is_none()
                        {
                            return None;
                        }
                        let pos = er.get::<GridPos>()?;
                        let sid = er.get::<StableId>()?.0;
                        Some((pos.chebyshev(pp), e, sid))
                    })
                    .min_by_key(|(d, _, _)| *d)
                    .map(|(_, e, _)| e)
            })
        };
        let Some(npc) = npc_opt else {
            return json!({ "ok": false, "message": "No nearby person to speak with." }).to_string();
        };
        let actual_sid = self.game.sim.world().get::<StableId>(npc).map_or(0, |s| s.0);
        let mut topics: Vec<Value> = self
            .game
            .sim
            .dialogue_topics_for(npc)
            .into_iter()
            .map(|t| json!({ "id": t.id, "label": t.label, "tag": t.tag, "is_whisper": false }))
            .collect();
        // Phase 7 (`E7`): Intrusive crimson Heart-Demon whisper choices at HD >= 25 or Xinmo tier >= 3.
        if let Some(p_ent) = self.game.sim.player() {
            let hd = self.game.sim.world().get::<Cultivation>(p_ent).map_or(0, |c| c.heart_demon);
            let has_xinmo = self
                .game
                .sim
                .world()
                .get_resource::<sim_core::ascension_paths::AscensionPathsState>()
                .is_some_and(|a| a.soul.soul_tier >= 3);
            let is_xinmo_sp = self.game.sim.player_species() == sim_core::species::PlayableSpecies::HeartDemon;
            if hd >= 25 || has_xinmo || is_xinmo_sp {
                topics.push(json!({
                    "id": "whisper_0",
                    "label": "[Heart-Demon Whisper] \"Empty your sleeve before my shadow speaks twice.\"",
                    "tag": "Xinmo · Extort 18c",
                    "is_whisper": true,
                }));
                topics.push(json!({
                    "id": "whisper_1",
                    "label": "[Heart-Demon Whisper] \"I smell the regret curled behind your smile.\"",
                    "tag": "Xinmo · Probe Heart",
                    "is_whisper": true,
                }));
            }
        }

        let world = self.game.sim.world();
        let reg = self.game.sim.content();
        let name = world
            .get::<DisplayName>(npc)
            .map_or_else(|| "Wayfarer".to_string(), |d| d.0.clone());
        let kind = world
            .get::<CreatureKind>(npc)
            .map_or_else(String::new, |k| k.0.clone());
        let faction_id = world.get::<Faction>(npc).map(|f| f.0.as_str()).unwrap_or("");
        let faction_label = reg
            .factions
            .get(faction_id)
            .map_or_else(|| faction_id.replace('_', " "), |f| f.name.clone());
        let realm_id = world.get::<Cultivation>(npc).map(|c| c.realm.as_str()).unwrap_or("mortal");
        let realm_name = reg
            .realms
            .get(realm_id)
            .map_or_else(|| realm_id.to_string(), |r| r.name.clone());
        let op = opinion(world, npc, player);
        let mood = mood_toward(world, npc, player);
        let (mood_lbl, mood_pct) = mood_label_and_pct(mood, op);
        let traits_line = traits_of(world, npc)
            .into_iter()
            .map(|t| t.name)
            .collect::<Vec<_>>()
            .join(", ");
        let root_name = world
            .get::<SpiritRoot>(npc)
            .and_then(|r| reg.spirit_roots.get(&r.0).map(|d| d.name.clone()))
            .unwrap_or_default();
        let known_info = {
            let mut parts: Vec<String> = Vec::new();
            let nh_opt = world.get::<sim_core::species::NonHumanState>(npc);
            let hid_opt = world.get::<sim_core::non_human_world::HiddenNonHuman>(npc);
            if let Some(nh) = nh_opt {
                if let Some(h) = hid_opt {
                    if h.revealed {
                        parts.push(format!(
                            "True Form: {} [{}]",
                            nh.species.label(),
                            if h.secret_kept { "Secret Kept" } else { "Disguised" }
                        ));
                    }
                } else {
                    parts.push(format!("Open {}", nh.species.label()));
                }
            }
            if !traits_line.is_empty() {
                parts.push(format!("Traits: {traits_line}"));
            }
            if !root_name.is_empty() {
                parts.push(format!("Root: {root_name}"));
            }
            if parts.is_empty() {
                "No hidden traits probed yet, tap Probe Aura.".to_string()
            } else {
                parts.join(" · ")
            }
        };

        let mut role_badge = role_label_for(&kind, &name).to_string();
        let pol_snap = self.game.sim.sect_politics().clone();
        let examiner_fac = pol_snap.examiner_factions.get(&actual_sid).cloned();
        let recruiter_lead = pol_snap.recruiter_leads.get(&actual_sid).cloned();
        if examiner_fac.is_some() {
            role_badge = "Sect Trial Proctor".to_string();
        } else if recruiter_lead.is_some() {
            role_badge = "Sect Envoy Recruiter".to_string();
        } else if world.get::<sim_core::components::AuctionGuest>(npc).is_some() {
            role_badge = "Auction Guest".to_string();
        }
        let sig_comp_mark = world
            .get::<sim_core::components::SignatureCompanionMark>(npc)
            .map(|m| m.0);
        if let Some(cid) = sig_comp_mark {
            role_badge = format!("Signature Ally · {}", cid.epithet());
        }
        let mut greeting = match mood {
            Mood::Warm => format!("\"Ah, well met again! What brings you to {role_badge} today?\""),
            Mood::Cold => "\"Keep your voice low and state your business plainly.\"".to_string(),
            Mood::Neutral => format!("\"{name} nods cautiously. Speak what is on your mind.\""),
        };
        if let Some(cid) = sig_comp_mark
            && let Some(ms) = world.get_resource::<sim_core::main_saga::MainSagaState>()
            && let Some(cs) = ms.companions.get(&cid)
        {
            greeting = cid.stage_greeting(cs.arc_stage, cs.recruited).to_string();
        }
        if let Some(ref lead) = recruiter_lead {
            greeting = format!(
                "\"Seeking a mountain gate? {} lies at [{},{}]. Claim my Trial Invitation Writ and speak to the Gate Examiner there in person!\"",
                lead.sect_name, lead.x, lead.y
            );
        } else if let Some(ref ex_fac) = examiner_fac {
            if let Some(ref at) = pol_snap.active_trial
                && at.faction_id == *ex_fac
            {
                greeting = format!("\"{}\"", at.stage_instruction());
            } else if pol_snap.enrolled_faction.is_none() {
                let trad = sim_core::sect_trials::tradition_for_faction(world, ex_fac);
                greeting = format!(
                    "\"Step forth if you dare attempt our {}! Choose your preferred Peak below and register when ready.\"",
                    trad.label()
                );
            }
        }

        let mut chips: Vec<Value> = Vec::new();
        if let Some(ref lead) = recruiter_lead {
            chips.push(json!({
                "id": "claim_trial_writ",
                "label": format!("Claim Trial Writ ({})", lead.sect_name),
                "accent": true
            }));
        }
        if let Some(ref ex_fac) = examiner_fac
            && pol_snap.enrolled_faction.is_none()
        {
            match pol_snap.active_trial.as_ref() {
                None => {
                    let trad = sim_core::sect_trials::tradition_for_faction(world, ex_fac);
                    let (karma, demon) = world.get::<Cultivation>(player).map_or((0, 0), |c| (c.karma, c.heart_demon));
                    chips.push(json!({
                        "id": "trial_cycle_peak",
                        "label": format!("Peak: {} ↻", pol_snap.preferred_trial_peak.label()),
                        "accent": false
                    }));
                    chips.push(json!({ "id": "trial_start", "label": "Begin Entrance Trial", "accent": true }));
                    if trad == sim_core::sect_trials::SectTrialTradition::Orthodox && (karma < -15 || demon >= 45) {
                        chips.push(json!({ "id": "trial_start_conceal", "label": "Begin (Conceal Evil Heart)", "accent": true }));
                    }
                    chips.push(json!({ "id": "trial_start_sweeper", "label": "Sweeper Chores (35c)", "accent": false }));
                }
                Some(at) if at.examiner_sid == actual_sid => {
                    if at.ready_to_turn_in() {
                        chips.push(json!({ "id": "trial_turn_in", "label": "★ Report Trial Victory & Swear Gate Oath", "accent": true }));
                    } else {
                        let in_combat = matches!(
                            (at.tradition, at.stage),
                            (sim_core::sect_trials::SectTrialTradition::Orthodox, 2)
                                | (sim_core::sect_trials::SectTrialTradition::Demonic, 0)
                                | (sim_core::sect_trials::SectTrialTradition::Monastic, 1)
                                | (sim_core::sect_trials::SectTrialTradition::Beggars, 2)
                        );
                        if at.bout_awaiting_retry {
                            chips.push(json!({ "id": "trial_retry_bout", "label": "Re-Challenge Trial Bout", "accent": true }));
                        } else if in_combat {
                            chips.push(json!({ "id": "trial_yield_bout", "label": "Yield Trial Bout", "accent": false }));
                        }
                        chips.push(json!({ "id": "trial_abandon", "label": "Abandon Trial", "accent": false }));
                    }
                }
                Some(_) => {}
            }
        }
        if can_trade_entities(world, player, npc) && (in_trade_reach(world, player, npc) || matches!(kind.as_str(), "merchant" | "herbalist" | "blacksmith" | "shadow_broker")) {
            chips.push(json!({ "id": "open_trade", "label": "Open Trade Stall", "accent": true }));
        }
        if kind == "shadow_broker" {
            if self.game.sim.in_auction_hall() {
                chips.push(json!({ "id": "open_auction", "label": "3-Round Auction", "accent": true }));
                chips.push(json!({ "id": "exit_auction_hall", "label": "Leave Auction Hall", "accent": false }));
            } else {
                chips.push(json!({ "id": "enter_auction_hall", "label": "Step Into Auction Hall", "accent": true }));
                chips.push(json!({ "id": "open_auction", "label": "3-Round Auction", "accent": false }));
            }
            chips.push(json!({
                "id": "gu_pit_20",
                "label": "Gu-Pit Wager (20c)",
                "accent": false,
                "tooltip": "Enter your best active Gu (or Wild Bamboo Cricket) in the 3-round betting ring."
            }));
            chips.push(json!({
                "id": "gu_pit_spike",
                "label": "Gu-Pit: Liquor Spike (30c)",
                "accent": false,
                "tooltip": "Risk 25% DQ for a combat boost if carrying aged spirit wine or a Liquor Worm."
            }));
            if sim_core::ecology_phenomena::is_ghost_market_open_now(world) {
                chips.push(json!({
                    "id": "ghost_ware_venom_larva",
                    "label": "Ghost: Venom Larva (16c)",
                    "accent": true,
                    "tooltip": "Midnight Ghost Market reagent for Gu refining."
                }));
                chips.push(json!({
                    "id": "ghost_ware_fox_mask",
                    "label": "Ghost: Fox Mask (45c)",
                    "accent": true,
                    "tooltip": "Nocturnal porcelain mask for disguise & stealth."
                }));
                chips.push(json!({
                    "id": "ghost_ware_gu_jar",
                    "label": "Ghost: Gu Jar (50c)",
                    "accent": true,
                    "tooltip": "Hundred-Venom Gu Jar needed to refine aperture Gu worms."
                }));
                chips.push(json!({
                    "id": "ghost_ware_mirage_silk",
                    "label": "Ghost: Mirage Silk (95c)",
                    "accent": false,
                    "tooltip": "Face-Changing Mirage Silk worn to slip past hostile eyes."
                }));
                chips.push(json!({
                    "id": "ghost_barter_lifespan",
                    "label": "Barter: 3yr -> Ward Relic",
                    "accent": false,
                    "tooltip": "Trade 3 years of lifespan for a spectral ward relic."
                }));
                chips.push(json!({
                    "id": "ghost_barter_biaoju",
                    "label": "Barter: 15 Merit -> Silk",
                    "accent": false,
                    "tooltip": "Spend 15 Biaoju Escort Merit for Face-Changing Mirage Silk."
                }));
                chips.push(json!({
                    "id": "ghost_barter_shadow",
                    "label": "Barter: Pawn Shadow (+180c)",
                    "accent": false,
                    "tooltip": "Gain 180c and +20 stealth for 7 days; avoid Orthodox Heart-Mirrors."
                }));
                chips.push(json!({
                    "id": "ghost_barter_chalice",
                    "label": "Barter: Mirage Chalice (25c)",
                    "accent": false,
                    "tooltip": "Expires into sand at dawn unless flipped to mortals first."
                }));
            }
        }
        let emp = self.game.sim.mortal_empire();
        if name == "Vermilion Gate Warden" && !emp.city_gate_cleared && !emp.is_court_protected() {
            chips.push(json!({ "id": "gate_toll", "label": "Pay Toll (15c)", "accent": true }));
            chips.push(json!({ "id": "gate_rep", "label": "Show Rep / Seal", "accent": true }));
            chips.push(json!({ "id": "gate_bribe", "label": "Bribe (40c)", "accent": false }));
        } else if name == "Forbidden Palace Warden" && !emp.palace_gate_cleared && !emp.is_court_protected() {
            chips.push(json!({ "id": "palace_rep", "label": "Present Court Rank / Rep", "accent": true }));
            chips.push(json!({ "id": "palace_toll", "label": "Tribute (60c)", "accent": true }));
            chips.push(json!({ "id": "palace_bribe", "label": "Bribe (120c)", "accent": false }));
        }
        if kind == "sect_elder" && examiner_fac.is_none() {
            chips.push(json!({ "id": "sect_trial", "label": "Sect Hall (F6)", "accent": false }));
            chips.push(json!({ "id": "sect_merit", "label": "Merit Exchange", "accent": false }));
        } else if kind == "sect_elder" && pol_snap.enrolled_faction.is_some() {
            chips.push(json!({ "id": "sect_merit", "label": "Merit Exchange", "accent": false }));
        }
        if kind.contains("beggar") || name.contains("Beggar") || name.contains("Nine-Knots") {
            chips.push(json!({ "id": "beg_alms", "label": "Beg for Alms", "accent": false }));
            chips.push(json!({ "id": "eavesdrop", "label": "Eavesdrop Secrets", "accent": true }));
        }
        if world.get::<NeutralAi>(npc).is_some() {
            let nh_opt = world.get::<sim_core::species::NonHumanState>(npc);
            let hid_opt = world.get::<sim_core::non_human_world::HiddenNonHuman>(npc);
            if let Some(h) = hid_opt
                && !h.revealed
            {
                let can_sense = sim_core::non_human_world::can_sense_hidden_non_human(world, player, npc);
                chips.push(json!({ "id": "probe_true_form", "label": "Probe True Form (Divine Sense)", "accent": can_sense }));
            } else if nh_opt.is_some() {
                if let Some(h) = hid_opt
                    && !h.secret_kept
                {
                    chips.push(json!({ "id": "keep_secret", "label": "Keep Their Secret (+18 Bond)", "accent": true }));
                    chips.push(json!({ "id": "expose_non_human", "label": "Expose to Guards!", "accent": false }));
                }
                if world.get::<sim_core::components::Companion>(npc).is_none() {
                    chips.push(json!({ "id": "recruit_non_human", "label": "Recruit Non-Human Ally", "accent": true }));
                }
                if self.game.sim.sect_founded() && world.get::<sim_core::sect::ColonistAi>(npc).is_none() {
                    chips.push(json!({ "id": "invite_non_human_sect", "label": "Invite to My Sect", "accent": false }));
                }
            }
            if self.game.sim.player_species() == sim_core::species::PlayableSpecies::HeartDemon
                && world.get::<sim_core::dungeon::RealmGuardian>(npc).is_none()
                && world.get::<sim_core::components::Companion>(npc).is_none()
            {
                let seeded = self
                    .game
                    .sim
                    .ascension_paths()
                    .xinmo
                    .seeded_hosts
                    .iter()
                    .any(|s| s.sid == actual_sid);
                chips.push(json!({ "id": "xinmo_anchor_host", "label": "Slip Into Mind-Sea", "accent": true }));
                chips.push(json!({
                    "id": "xinmo_plant_seed",
                    "label": if seeded { "Seed Planted" } else { "Plant Demon-Seed" },
                    "accent": !seeded,
                }));
            }
            chips.push(json!({ "id": "learn_skill", "label": "Learn Skill", "accent": false }));
            chips.push(json!({ "id": "give_gift", "label": "Give Gift", "accent": false }));
            chips.push(json!({ "id": "spar", "label": "Friendly Spar", "accent": false }));
            chips.push(json!({ "id": "pickpocket", "label": "Case Pockets (Steal)", "accent": false }));
            chips.push(json!({ "id": "ply_wine", "label": "Ply Spirit Wine", "accent": false }));
            chips.push(json!({ "id": "oath_footwear", "label": "Oath: Footwear Clause", "accent": false }));
            if sim_core::persona_stats::is_foundation_or_higher(world, player) {
                if world.get::<sim_core::components::CagedCaptive>(npc).is_some()
                    || world.get::<sim_core::components::ImpostorState>(npc).is_some()
                {
                    chips.push(json!({ "id": "sculpt_patsy", "label": "Sculpt My Face (Patsy)", "accent": true }));
                } else {
                    chips.push(json!({ "id": "sculpt_clinic", "label": "Jade Visage Clinic", "accent": false }));
                }
            }
            if world
                .get_resource::<sim_core::oaths::ObsessionLedger>()
                .and_then(|l| l.0.get(&actual_sid))
                .is_some_and(|e| !e.stolen_keepsakes.is_empty() || e.obsession >= 45)
            {
                chips.push(json!({ "id": "keepsake_reclaim", "label": "Reclaim Keepsakes", "accent": false }));
                chips.push(json!({ "id": "keepsake_blackmail", "label": "Blackmail Shrine (+80c)", "accent": true }));
                chips.push(json!({ "id": "keepsake_sign", "label": "Sign Portrait (Ride-or-Die)", "accent": false }));
            }
            if world
                .get::<sim_core::persona_stats::PersonaStats>(player)
                .is_some_and(|p| p.sanity <= 35)
            {
                chips.push(json!({ "id": "unhinged_sermon", "label": "Unhinged Dao Sermon", "accent": true }));
            }
            if sim_core::crime_justice::is_underworld_fence(world, npc)
                && !sim_core::crime_justice::carried_stolen_items(world, player).is_empty()
            {
                chips.push(json!({ "id": "launder_all", "label": "Launder [Stolen] Goods", "accent": true }));
            }
            if sim_core::crime_justice::constable_tier_of(&kind) > 0
                && sim_core::crime_justice::active_local_heat(world) > 0
            {
                chips.push(json!({ "id": "settle_warrant", "label": "Settle Warrant / Surrender", "accent": true }));
            }
            if world.get::<sim_core::components::LandTaxCollector>(npc).is_some_and(|t| !t.paid) {
                chips.push(json!({ "id": "redirect_bailiff", "label": "Redirect Bailiff to Rival", "accent": true }));
            }
            if world.get::<sim_core::components::WildlifeAi>(npc).is_some()
                || matches!(kind.as_str(), "wild_boar" | "elder_spirit_boar" | "wolf" | "canal_koi" | "spirit_deer" | "crane")
            {
                chips.push(json!({ "id": "translate_beast", "label": "Translate Beast", "accent": true }));
            }
            if matches!(kind.as_str(), "vagrant_beggar_elder" | "beggar_disciple") {
                chips.push(json!({ "id": "beggar_scam_manual", "label": "Buy 'Peerless Manual' (10c)", "accent": true }));
            }
            if matches!(kind.as_str(), "sect_disciple" | "villager")
                && self.game.sim.wacky_mini().mlm_active
            {
                chips.push(json!({ "id": "mlm_pitch_npc", "label": "Pitch Downline Slip (10c)", "accent": true }));
            }
            if matches!(kind.as_str(), "merchant" | "villager")
                && sim_core::wacky_mini::is_rain_cartel_active(world)
                && world.get::<Inventory>(player).is_some_and(|inv| {
                    inv.items.iter().any(|&e| {
                        world
                            .get::<ItemKind>(e)
                            .is_some_and(|k| matches!(k.0.as_str(), "bamboo_hat" | "spirit_umbrella"))
                    })
                })
            {
                chips.push(json!({ "id": "hawk_rain_gear", "label": "Sell Rain Gear (300% Storm!)", "accent": true }));
            }
        }
        if let Some(cid) = sig_comp_mark
            && let Some(ms) = world.get_resource::<sim_core::main_saga::MainSagaState>()
            && let Some(cs) = ms.companions.get(&cid)
        {
            if !cs.recruited {
                chips.push(json!({
                    "id": "sig_comp_recruit",
                    "label": format!("Recruit {} (Signature Ally)", cid.name()),
                    "accent": true
                }));
            } else if cs.arc_stage < 3 {
                chips.push(json!({
                    "id": "sig_comp_advance",
                    "label": format!("Advance {} Arc ({}/3)", cid.name(), cs.arc_stage),
                    "accent": true
                }));
            }
        }
        if let Some(ms) = world.get_resource::<sim_core::main_saga::MainSagaState>()
            && ms.act != sim_core::main_saga::SagaAct::EpilogueComplete
            && (sig_comp_mark.is_some()
                || matches!(kind.as_str(), "village_elder" | "sect_elder" | "monastic_abbot"))
        {
            let lbl = if ms.act == sim_core::main_saga::SagaAct::Act2ThreeBrokenLintels
                && ms.lintels_visited.len() < 3
            {
                format!("Main Saga: Lintels {}/3", ms.lintels_visited.len())
            } else {
                format!("Main Saga: {}", ms.act.label())
            };
            chips.push(json!({
                "id": "saga_advance",
                "label": lbl,
                "accent": false
            }));
        }
        chips.push(json!({ "id": "probe", "label": "Probe Aura", "accent": false }));
        chips.push(json!({ "id": "quests", "label": "Quests (J)", "accent": false }));

        let title_epithet = sim_core::titles_epithets::format_title_epithet_badge(world, npc);
        json!({
            "ok": true,
            "npc_sid": actual_sid,
            "name": name,
            "role_badge": role_badge,
            "title_epithet": title_epithet,
            "faction_label": faction_label,
            "realm": realm_name,
            "opinion": op,
            "mood": mood_lbl,
            "mood_pct": mood_pct,
            "known_info": known_info,
            "greeting": greeting,
            "topics": topics,
            "chips": chips,
        })
        .to_string()
    }

    /// Execute a conversational topic or profession quick-action chip inside `DialogueStudioUI`.
    pub fn dialogue_studio_action(&mut self, npc_sid: u64, act: &str, arg: &str) -> String {
        let Some(npc) = find_entity_by_sid(self, npc_sid) else {
            return json!({ "ok": false, "message": "Person is no longer nearby." }).to_string();
        };
        let mut open_trade_tab: Option<&str> = None;
        let mut open_hub: Option<(&str, &str)> = None;
        let mut player_line = String::new();
        let res: Result<String, String> = (|| {
            match act {
                "topic" => {
                    if let Some(rest) = arg.strip_prefix("whisper_") {
                        let widx = rest.parse::<u8>().unwrap_or(0);
                        let (pl, reply) = self.game.sim.dialogue_heart_demon_whisper(npc_sid, widx)?;
                        player_line = pl;
                        self.game.revision += 1;
                        Ok(reply)
                    } else {
                        let (pl, reply) = self.game.sim.converse_npc_topic(npc_sid, arg)?;
                        player_line = pl;
                        self.game.revision += 1;
                        Ok(reply)
                    }
                }
                "open_trade" => {
                    open_trade_tab = Some("shop");
                    Ok("Opening Trade & Bargaining Studio...".to_string())
                }
                "open_auction" => {
                    let msg = self.game.sim.open_auction()?;
                    open_trade_tab = Some("auction");
                    self.game.revision += 1;
                    Ok(msg)
                }
                "enter_auction_hall" => {
                    let msg = self.game.sim.furniture_action(
                        0,
                        sim_core::furniture::FurnitureAction::EnterAuctionHall,
                    )?;
                    self.game.generation += 1;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "exit_auction_hall" => {
                    let msg = self.game.sim.furniture_action(
                        0,
                        sim_core::furniture::FurnitureAction::ExitAuctionHall,
                    )?;
                    self.game.generation += 1;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "gu_pit_20" => {
                    let msg = self.game.sim.enter_gu_pit_match(20, false)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "gu_pit_spike" => {
                    let msg = self.game.sim.enter_gu_pit_match(30, true)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_ware_venom_larva" => {
                    let msg = self.game.sim.studio_buy_ghost_market_ware("venom_larva")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_ware_fox_mask" => {
                    let msg = self.game.sim.studio_buy_ghost_market_ware("fox_mask")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_ware_gu_jar" => {
                    let msg = self.game.sim.studio_buy_ghost_market_ware("gu_jar")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_ware_mirage_silk" => {
                    let msg = self.game.sim.studio_buy_ghost_market_ware("mirage_silk")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_barter_lifespan" => {
                    let msg = self.game.sim.ghost_market_weird_barter("lifespan_relic")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_barter_biaoju" => {
                    let msg = self.game.sim.ghost_market_weird_barter("biaoju_merit_mask")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_barter_shadow" => {
                    let msg = self.game.sim.ghost_market_weird_barter("mortgage_shadow")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ghost_barter_chalice" => {
                    let msg = self.game.sim.ghost_market_weird_barter("mirage_chalice")?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "gate_toll" => {
                    let msg = self.game.sim.imperial_action(ImperialAction::ClearCapitalGate { inner_palace: false, choice: CapitalGateChoice::PayToll })?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "gate_rep" => {
                    let msg = self.game.sim.imperial_action(ImperialAction::ClearCapitalGate { inner_palace: false, choice: CapitalGateChoice::ShowReputation })?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "gate_bribe" => {
                    let msg = self.game.sim.imperial_action(ImperialAction::ClearCapitalGate { inner_palace: false, choice: CapitalGateChoice::BribeWarden })?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "palace_rep" => {
                    let msg = self.game.sim.imperial_action(ImperialAction::ClearCapitalGate { inner_palace: true, choice: CapitalGateChoice::ShowReputation })?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "palace_toll" => {
                    let msg = self.game.sim.imperial_action(ImperialAction::ClearCapitalGate { inner_palace: true, choice: CapitalGateChoice::PayToll })?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "palace_bribe" => {
                    let msg = self.game.sim.imperial_action(ImperialAction::ClearCapitalGate { inner_palace: true, choice: CapitalGateChoice::BribeWarden })?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "sect_trial" => {
                    open_hub = Some(("sect", "hall"));
                    Ok("Opened Sect Hall & Entrance Trials.".to_string())
                }
                "sect_merit" => {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenSectMerit);
                    Ok("Opened Sect Merit Exchange.".to_string())
                }
                "learn_skill" => {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenLearnSkills(npc));
                    Ok("Checking teachable skills...".to_string())
                }
                "give_gift" => {
                    execute(&mut self.game, &mut self.ui, MenuCommand::BeginGive(npc));
                    Ok("Select an item from your pack to offer as a gift.".to_string())
                }
                "spar" => {
                    self.game.act(Action::Spar(npc));
                    let msg = self
                        .game
                        .sim
                        .log()
                        .entries()
                        .last()
                        .map_or_else(|| "Sparring bout exchanged.".to_string(), |e| e.text.clone());
                    Ok(msg)
                }
                "probe" => {
                    self.game.act(Action::Probe(npc));
                    let msg = self
                        .game
                        .sim
                        .log()
                        .entries()
                        .last()
                        .map_or_else(|| "Divine Sense probes their aura.".to_string(), |e| e.text.clone());
                    Ok(msg)
                }
                "probe_true_form" => {
                    let msg = self.game.sim.probe_npc_true_form(npc_sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "keep_secret" => {
                    let msg = self.game.sim.keep_non_human_secret(npc_sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "expose_non_human" => {
                    let msg = self.game.sim.expose_non_human_npc(npc_sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "recruit_non_human" => {
                    let msg = self.game.sim.recruit_non_human_ally(npc_sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "invite_non_human_sect" => {
                    let msg = self.game.sim.invite_non_human_to_sect(npc_sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "xinmo_anchor_host" => {
                    let msg = self.game.sim.anchor_live_host_target(npc_sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "xinmo_plant_seed" => {
                    let msg = self.game.sim.plant_demon_seed_on(npc_sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "beg_alms" => {
                    let msg = self.game.sim.beg_for_alms()?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "eavesdrop" => {
                    let msg = self.game.sim.eavesdrop_crowd_secrets()?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "pickpocket" => {
                    self.game
                        .sim
                        .world_mut()
                        .resource_mut::<sim_core::crime_justice::CrimeJusticeState>()
                        .pending_ui_request = Some(format!("pocket:{npc_sid}"));
                    Ok("Opening Pocket-Casing inspector...".to_string())
                }
                "ply_wine" => {
                    let player = self.game.sim.player().ok_or("No active protagonist.")?;
                    let msg = sim_core::persona_stats::ply_npc_with_wine(self.game.sim.world_mut(), player, npc)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "oath_footwear" => {
                    let player = self.game.sim.player().ok_or("No active protagonist.")?;
                    let msg = sim_core::oaths::swear_oath_with_clause(
                        self.game.sim.world_mut(),
                        player,
                        npc,
                        sim_core::oaths::OathKind::NonAggression,
                        sim_core::oaths::OathClause::WhileWearingFootwear,
                    )?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "redirect_bailiff" => {
                    let msg = self.game.sim.redirect_bailiff_to_rival(npc_sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "translate_beast" => {
                    let msg = self.game.sim.translate_nearby_beast()?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "beggar_scam_manual" => {
                    let msg = self.game.sim.buy_old_beggar_manual(1)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "mlm_pitch_npc" => {
                    let msg = self.game.sim.mlm_recruit_disciple()?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "hawk_rain_gear" => {
                    let msg = self.game.sim.hawk_umbrellas_in_storm()?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "sig_comp_recruit" => {
                    let cid = self
                        .game
                        .sim
                        .world()
                        .get::<sim_core::components::SignatureCompanionMark>(npc)
                        .map(|m| m.0)
                        .ok_or("Not a signature companion.")?;
                    let msg = self.game.sim.recruit_signature_companion(cid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "sig_comp_advance" => {
                    let cid = self
                        .game
                        .sim
                        .world()
                        .get::<sim_core::components::SignatureCompanionMark>(npc)
                        .map(|m| m.0)
                        .ok_or("Not a signature companion.")?;
                    let msg = self.game.sim.trigger_companion_arc_beat(cid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "saga_advance" => {
                    let msg = self.game.sim.trigger_saga_beat()?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "sculpt_clinic" => {
                    let msg = self.game.sim.sculpt_npc_visage(npc_sid, false)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "sculpt_patsy" => {
                    let msg = self.game.sim.sculpt_npc_visage(npc_sid, true)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "keepsake_reclaim" => {
                    let player = self.game.sim.player().ok_or("No active protagonist.")?;
                    let msg = sim_core::oaths::resolve_keepsake_shrine(
                        self.game.sim.world_mut(),
                        player,
                        npc_sid,
                        sim_core::oaths::KeepsakeShrineChoice::ReclaimKeepsakes,
                    )?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "keepsake_blackmail" => {
                    let player = self.game.sim.player().ok_or("No active protagonist.")?;
                    let msg = sim_core::oaths::resolve_keepsake_shrine(
                        self.game.sim.world_mut(),
                        player,
                        npc_sid,
                        sim_core::oaths::KeepsakeShrineChoice::BlackmailAdmirer,
                    )?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "keepsake_sign" => {
                    let player = self.game.sim.player().ok_or("No active protagonist.")?;
                    let msg = sim_core::oaths::resolve_keepsake_shrine(
                        self.game.sim.world_mut(),
                        player,
                        npc_sid,
                        sim_core::oaths::KeepsakeShrineChoice::SignPortraitRideOrDie,
                    )?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "unhinged_sermon" => {
                    let msg = self.game.sim.deliver_unhinged_sermon()?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "launder_all" => {
                    let msg = self.game.sim.launder_stolen_items(npc_sid, &[])?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "settle_warrant" => {
                    let skey = sim_core::crime_justice::current_settlement_key(self.game.sim.world());
                    let fac = sim_core::crime_justice::current_settlement_faction(self.game.sim.world());
                    let gname = self.game.sim.world().get::<DisplayName>(npc).map_or_else(|| "Constable".to_string(), |d| d.0.clone());
                    let gtier = self.game.sim.world().get::<CreatureKind>(npc).map_or(2, |k| sim_core::crime_justice::constable_tier_of(&k.0).max(1));
                    sim_core::crime_justice::queue_arrest_confrontation(&mut self.game.sim, npc_sid, &gname, gtier, &fac, &skey, false);
                    Ok("Presenting yourself before the law...".to_string())
                }
                "trial_cycle_peak"
                | "trial_start"
                | "trial_start_conceal"
                | "trial_start_sweeper"
                | "trial_retry_bout"
                | "trial_yield_bout"
                | "trial_abandon"
                | "trial_turn_in"
                | "claim_trial_writ" => {
                    let msg = self.game.sim.sect_trial_dialog_act(npc_sid, act, arg)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "quests" => {
                    open_hub = Some(("quests", "active"));
                    Ok("Opened Quests & Commissions Hub.".to_string())
                }
                _ => Err(format!("Unknown dialogue action '{act}'.")),
            }
        })();
        self.ui.revision = self.ui.revision.saturating_add(1);
        match res {
            Ok(msg) => json!({
                "ok": true,
                "player_line": player_line,
                "message": msg,
                "open_trade_tab": open_trade_tab,
                "open_hub": open_hub.map(|(h, t)| json!({ "hub": h, "tab": t })),
            })
            .to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }

    /// Snapshot for the Consolidated 10-Studio Hubs (`quests`, `sect`, `jianghu`, `world`, `system`).
    pub fn hub_studio_json(&mut self, hub_id: &str, tab_id: &str) -> String {
        let (title, tabs, active_tab, kind_opt, actions): (&str, Vec<(&str, &str)>, &str, Option<PanelKind>, Vec<Value>) =
            match hub_id {
                "quests" => {
                    if self.game.sim.tutorial_state().active
                        && self.game.sim.tutorial_ui_milestone("social_panel")
                    {
                        self.ui.revision = self.ui.revision.saturating_add(1);
                    }
                    (
                        "Quests & Commissions Hub (J)",
                        vec![("active", "Active & Boards")],
                        "active",
                        Some(PanelKind::QuestLog),
                        vec![
                            json!({ "cmd": "open_world_atlas", "label": "Open Continental Atlas (Shift+M)" }),
                            json!({ "cmd": "trigger:quests", "label": "Full Quest Modal View" }),
                        ],
                    )
                }
                "sect" => {
                    if self.game.sim.tutorial_state().active {
                        let a = self.game.sim.tutorial_ui_milestone("social_panel");
                        let b = self.game.sim.tutorial_ui_milestone("sect_panel");
                        if a || b {
                            self.ui.revision = self.ui.revision.saturating_add(1);
                        }
                    }
                    let tab = if tab_id.is_empty() { "hall" } else { tab_id };
                    let (kind, acts) = match tab {
                        "wars" => (
                            Some(PanelKind::FactionDiplomacy),
                            vec![
                                json!({ "cmd": "trigger:sect", "label": "Sect War / Command Menu" }),
                                json!({ "cmd": "war_refresh", "label": "Open Faction War Board" }),
                            ],
                        ),
                        "arch" => (
                            None,
                            vec![
                                json!({ "cmd": "toggle_feng_shui", "label": if self.ui.feng_shui_overlay { "Feng Shui Overlay: ON (Hide)" } else { "Feng Shui Overlay: OFF (Show)" } }),
                                json!({ "cmd": "open_architect", "label": "Open Architect Build Brush (F9)" }),
                                json!({ "cmd": "open_sect_menu", "label": "Designate Sect Facilities" }),
                            ],
                        ),
                        _ => (
                            Some(PanelKind::SectOverview),
                            vec![
                                json!({ "cmd": "open_sect_politics", "label": "Entrance Trials & Sect Career" }),
                                json!({ "cmd": "open_sect_merit", "label": "Sect Merit Exchange" }),
                                json!({ "cmd": "found_sect", "label": "Found Sect (Foundation+, 100c)" }),
                                json!({ "cmd": "toggle_sect_ctrl", "label": "Toggle Colony Cursor Mode" }),
                            ],
                        ),
                    };
                    (
                        "Sect, Wars & Architect Hub (F6)",
                        vec![("hall", "Sect Hall & Trials"), ("wars", "Faction Wars (W)"), ("arch", "Architect & Feng Shui")],
                        tab,
                        kind,
                        acts,
                    )
                }
                "jianghu" => {
                    let tab = if tab_id.is_empty() { "tianji" } else { tab_id };
                    if self.game.sim.tutorial_state().active {
                        let changed = match tab {
                            "clan" => self.game.sim.tutorial_ui_milestone("clan_panel"),
                            "tianji" => self.game.sim.tutorial_ui_milestone("tianji_panel"),
                            "physician" => self.game.sim.tutorial_ui_milestone("dianxue_panel"),
                            _ => false,
                        };
                        if changed {
                            self.ui.revision = self.ui.revision.saturating_add(1);
                        }
                    }
                    let (kind, acts) = match tab {
                        "clan" => (
                            Some(PanelKind::FamilyTree),
                            vec![
                                json!({ "cmd": "open_succession", "label": "Succession & Heirs" }),
                                json!({ "cmd": "cycle_romance", "label": "Cycle Romance Preference" }),
                            ],
                        ),
                        "nemeses" => (
                            Some(PanelKind::NemesisBoard),
                            vec![json!({ "cmd": "trigger:nemeses", "label": "Refresh Nemesis Board" })],
                        ),
                        "physician" => (
                            Some(PanelKind::PhysicianArts),
                            vec![json!({ "cmd": "trigger:physician", "label": "Open Dianxue & Medicine View" })],
                        ),
                        "natal" => (
                            Some(PanelKind::AlchemyNatal),
                            vec![
                                json!({ "cmd": "open_crafting", "label": "Open Crafting Studio (R)" }),
                                json!({ "cmd": "trigger:natal", "label": "Open Full Fabao Modal" }),
                            ],
                        ),
                        _ => (
                            Some(PanelKind::TianjiScrolls),
                            vec![json!({ "cmd": "trigger:leaderboards", "label": "Refresh Tianji Scrolls" })],
                        ),
                    };
                    (
                        "Jianghu Hub (L)",
                        vec![
                            ("tianji", "Tianji Scrolls (L)"),
                            ("clan", "Clan & Lineage (t)"),
                            ("nemeses", "Nemeses (F8)"),
                            ("physician", "Physician (P)"),
                            ("natal", "Fabao & Alchemy (N)"),
                        ],
                        tab,
                        kind,
                        acts,
                    )
                }
                "world" => {
                    let tab = if tab_id.is_empty() { "empire" } else { tab_id };
                    if self.game.sim.tutorial_state().active
                        && self.game.sim.tutorial_ui_milestone("world_panel")
                    {
                        self.ui.revision = self.ui.revision.saturating_add(1);
                    }
                    let (kind, acts) = match tab {
                        "chronicles" => (
                            Some(PanelKind::Chronicles),
                            vec![
                                json!({ "cmd": "chron_tab:0", "label": "[1] Live Jianghu & Eras" }),
                                json!({ "cmd": "chron_tab:1", "label": "[2] Historical Figures" }),
                                json!({ "cmd": "chron_tab:2", "label": "[3] Wars & Scars" }),
                                json!({ "cmd": "chron_tab:3", "label": "[4] Fallen Sects" }),
                                json!({ "cmd": "chron_tab:4", "label": "[5] Relics & Manuals" }),
                            ],
                        ),
                        "ecology" => (
                            Some(PanelKind::EcologyDivination),
                            vec![json!({ "cmd": "open_world_atlas", "label": "Open Continental Atlas (Shift+M)" })],
                        ),
                        "heaven" => (
                            Some(PanelKind::CelestialDiyu),
                            vec![
                                json!({ "cmd": "open_court_menu", "label": "Heavenly Court & Realms (])" }),
                                json!({ "cmd": "open_heaven_panel", "label": "Heavenly Court Chronicle" }),
                            ],
                        ),
                        _ => (
                            Some(PanelKind::ImperialCourt),
                            vec![
                                json!({ "cmd": "open_world_atlas", "label": "View Capital on Atlas" }),
                                json!({ "cmd": "trigger:empire", "label": "Full Imperial Court Modal" }),
                            ],
                        ),
                    };
                    (
                        "World, Empire & Heaven Hub (E)",
                        vec![
                            ("empire", "Imperial Court"),
                            ("chronicles", "Chronicles (F7)"),
                            ("ecology", "Ecology (E)"),
                            ("heaven", "Heaven & Diyu (U)"),
                        ],
                        tab,
                        kind,
                        acts,
                    )
                }
                _ => (
                    "System Hub (Esc)",
                    vec![("system", "Saves & Tools")],
                    "system",
                    None,
                    vec![
                        json!({ "cmd": "quicksave", "label": "Quicksave Run (F2)" }),
                        json!({ "cmd": "open_save_manager", "label": "Load & Manage Saves" }),
                        json!({ "cmd": "open_retire_wizard", "label": "Retire Cultivator (New Char, Same World)" }),
                        json!({ "cmd": "open_settings", "label": "Settings & Touch Controls" }),
                        json!({ "cmd": "open_controls", "label": "Controls & Dao Compendium (?)" }),
                        json!({ "cmd": "open_mods", "label": "Mod Manager & Diagnostics ([)" }),
                        json!({ "cmd": "open_tutorials", "label": "Tutorial Academy" }),
                        json!({ "cmd": "return_title", "label": "Return to Title Screen" }),
                    ],
                ),
            };

        let mut lines: Vec<Value> = Vec::new();
        if let Some(kind) = kind_opt {
            let snap = build_modal_with_tab(&mut self.game, kind, self.ui.chronicles_tab);
            for (text, slot) in snap.lines {
                lines.push(json!({ "text": text, "slot": slot }));
            }
        } else if hub_id == "sect" && active_tab == "arch" {
            let rooms = self.game.sim.inspect_feng_shui_rooms();
            let hi = self.game.palette_roles().ui_highlight.0;
            let txt = self.game.palette_roles().ui_text.0;
            lines.push(json!({ "text": format!("Local Feng Shui Rooms Detected: {}", rooms.len()), "slot": hi }));
            lines.push(json!({ "text": format!("Overlay Status: {}", if self.ui.feng_shui_overlay { "ACTIVE" } else { "HIDDEN" }), "slot": txt }));
            for r in rooms.iter().take(18) {
                lines.push(json!({
                    "text": format!("  • {}, {} ({:+} pts)", r.report.room_role.label(), r.report.grade.label(), r.report.score),
                    "slot": txt
                }));
            }
        } else {
            let hi = self.game.palette_roles().ui_highlight.0;
            let txt = self.game.palette_roles().ui_text.0;
            lines.push(json!({ "text": "Xianlu v0.5.30, Unified System Hub", "slot": hi }));
            lines.push(json!({ "text": "Manage multi-slot protected [LOCKED] saves, cross-version migrations, display & mobile touch sliders, and the Tutorial Academy.", "slot": txt }));
        }

        let tab_json: Vec<Value> = tabs
            .into_iter()
            .map(|(id, label)| json!({ "id": id, "label": label }))
            .collect();
        json!({
            "ok": true,
            "hub_id": hub_id,
            "active_tab": active_tab,
            "title": title,
            "tabs": tab_json,
            "lines": lines,
            "actions": actions,
        })
        .to_string()
    }

    /// Execute an action button inside one of the Consolidated 10-Studio Hubs.
    pub fn hub_studio_action(&mut self, _hub_id: &str, _tab_id: &str, cmd: &str) -> String {
        let mut godot_action: Option<String> = None;
        let res: Result<String, String> = (|| match cmd {
            "open_sect_politics" => {
                execute(&mut self.game, &mut self.ui, MenuCommand::OpenSectPolitics);
                Ok("Opened Sect Politics & Entrance Trials.".to_string())
            }
            "open_sect_menu" => {
                execute(&mut self.game, &mut self.ui, MenuCommand::OpenSectMenu);
                Ok("Opened Sect Command menu.".to_string())
            }
            "open_sect_merit" => {
                execute(&mut self.game, &mut self.ui, MenuCommand::OpenSectMerit);
                Ok("Opened Sect Merit Exchange.".to_string())
            }
            "found_sect" => {
                let msg = self.game.sim.found_sect_midrun(None)?;
                self.game.revision += 1;
                Ok(msg)
            }
            "toggle_sect_ctrl" => {
                let msg = self.game.sim.toggle_sect_control()?;
                self.game.outcome = self.game.sim.advance_until_input();
                self.game.revision += 1;
                Ok(msg)
            }
            "toggle_feng_shui" => {
                execute(&mut self.game, &mut self.ui, MenuCommand::ToggleFengShuiOverlay);
                Ok(if self.ui.feng_shui_overlay {
                    "Feng Shui Overlay enabled on map.".to_string()
                } else {
                    "Feng Shui Overlay hidden.".to_string()
                })
            }
            "open_architect" => {
                execute(&mut self.game, &mut self.ui, MenuCommand::OpenArchitectMenu);
                Ok("Opened Architect Mode brush menu.".to_string())
            }
            "open_succession" => {
                execute(&mut self.game, &mut self.ui, MenuCommand::BeginSuccession);
                Ok("Opened Succession & Heirs picker.".to_string())
            }
            "cycle_romance" => {
                let msg = self.game.sim.cycle_romance_pref().unwrap_or_else(|| "Updated romance preference.".to_string());
                Ok(msg)
            }
            "open_court_menu" => {
                execute(&mut self.game, &mut self.ui, MenuCommand::OpenHeavenlyCourtMenu);
                Ok("Opened Heavenly Court menu.".to_string())
            }
            "open_heaven_panel" => {
                execute(&mut self.game, &mut self.ui, MenuCommand::OpenHeavenlyCourtPanel);
                Ok("Opened Heavenly Court chronicle.".to_string())
            }
            "open_world_atlas" => {
                godot_action = Some("world_atlas".to_string());
                Ok(String::new())
            }
            "open_crafting" => {
                godot_action = Some("crafting_open".to_string());
                Ok(String::new())
            }
            "quicksave" => {
                let msg = self.game.save().unwrap_or_else(|e| format!("Save failed: {e}"));
                Ok(msg)
            }
            "open_save_manager" | "open_retire_wizard" | "open_settings" | "open_controls" | "open_mods" | "open_tutorials" | "open_dev_sandbox" | "return_title" => {
                godot_action = Some(cmd.to_string());
                Ok(String::new())
            }
            other if other.starts_with("chron_tab:") => {
                if let Ok(idx) = other.trim_start_matches("chron_tab:").parse::<usize>() {
                    self.ui.chronicles_tab = idx.min(4);
                }
                Ok(format!("Switched Chronicles tab to #{}", self.ui.chronicles_tab + 1))
            }
            other if other.starts_with("trigger:") => {
                let act_name = other.trim_start_matches("trigger:");
                self.trigger_action(act_name);
                Ok(String::new())
            }
            "war_refresh" => {
                self.trigger_action("diplomacy");
                Ok(String::new())
            }
            _ => Err(format!("Unknown hub action '{cmd}'.")),
        })();
        self.ui.revision = self.ui.revision.saturating_add(1);
        match res {
            Ok(msg) => json!({ "ok": true, "message": msg, "godot_action": godot_action }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }

    /// Split-pane JSON snapshot for the visual Bulletin Board & *Biaoju* Contract Studio (`J`).
    pub fn bulletin_board_json(&mut self, filter_tab: &str) -> String {
        if self.game.sim.tutorial_state().active {
            self.game.sim.tutorial_ui_milestone("social_panel");
        }
        // If standing near in-world boards/desks/steles/rumor tables, discover unposted slips cleanly via replay-safe quest_board_action.
        if let Some(ppos) = self.game.sim.player_pos() {
            let cur_day = (self.game.sim.world().resource::<sim_core::systems::GameTime>().ticks
                / sim_core::systems::TICKS_PER_DAY) as u32
                + 1;
            let week = cur_day.saturating_sub(1) / 7;
            let cur_site = self.game.sim.world_state().current_site;
            let mut to_discover: Vec<&'static str> = Vec::new();
            for er in self.game.sim.world().iter_entities() {
                let (Some(pf), Some(gp)) = (
                    er.get::<sim_core::components::PlacedFurniture>(),
                    er.get::<GridPos>(),
                ) else {
                    continue;
                };
                if gp.chebyshev(ppos) > 3 {
                    continue;
                }
                let bk = match pf.def_id.as_str() {
                    "town_bulletin_board" => "town_board",
                    "sect_task_stele" => "sect_stele",
                    "teahouse_rumor_table" => "teahouse_rumor",
                    "biaoju_escort_desk" => "biaoju_desk",
                    _ => continue,
                };
                let key = format!("{cur_site}:{week}:{bk}");
                if !self.game.sim.quest_log().posted_keys.contains(&key)
                    && !to_discover.contains(&bk)
                {
                    to_discover.push(bk);
                }
            }
            for bk in to_discover {
                let _ = self.game.sim.quest_board_action("discover", 0, bk);
            }
        }

        let cur_day = (self.game.sim.world().resource::<sim_core::systems::GameTime>().ticks
            / sim_core::systems::TICKS_PER_DAY) as u32
            + 1;
        let bj = self.game.sim.biaoju_state();
        let rank = bj.rank();
        let biaoju_json = json!({
            "rank_label": rank.label(),
            "tally_merit": bj.tally_merit,
            "next_threshold": rank.next_threshold(),
            "escorts_completed": bj.escorts_completed,
            "escorts_failed": bj.escorts_failed,
            "active_escort": bj.active_escort.as_ref().map(|e| json!({
                "quest_id": e.quest_id,
                "dest_name": e.dest_name,
                "dest_x": e.dest_xy.0,
                "dest_y": e.dest_xy.1,
                "cart_hp": e.cart_hp,
                "cart_max_hp": e.cart_max_hp,
                "in_skirmish": e.in_skirmish,
                "ambush_resolved": e.ambush_resolved,
                "pristine_bonus": e.pristine_bonus,
                "wave": e.wave,
                "total_waves": e.total_waves,
            })),
        });

        let ql = self.game.sim.quest_log();
        let contracts: Vec<Value> = ql
            .quests
            .iter()
            .filter(|q| match filter_tab {
                "board" => q.status == sim_core::quests::QuestStatus::Available,
                "active" => q.status == sim_core::quests::QuestStatus::Active,
                "biaoju" => q.objective == sim_core::quests::QuestObjectiveKind::EscortBiaojuCaravan,
                "done" => matches!(
                    q.status,
                    sim_core::quests::QuestStatus::Completed | sim_core::quests::QuestStatus::Claimed
                ),
                _ => true,
            })
            .map(|q| {
                let st_s = match q.status {
                    sim_core::quests::QuestStatus::Available => "available",
                    sim_core::quests::QuestStatus::Active => "active",
                    sim_core::quests::QuestStatus::Completed => "completed",
                    sim_core::quests::QuestStatus::Claimed => "claimed",
                };
                let (has_coords, tx, ty) = match q.target_coords {
                    Some((x, y)) => (true, x, y),
                    None => (false, 0, 0),
                };
                let days_left = q.deadline_day.map(|d| d.saturating_sub(cur_day));
                json!({
                    "id": q.id,
                    "title": q.title,
                    "stream_label": q.stream.label(),
                    "source_board": q.source_board,
                    "issuer_label": q.issuer_faction.replace('_', " "),
                    "description": q.description,
                    "star_rating": q.star_rating,
                    "progress": q.progress,
                    "target_count": q.target_count,
                    "status": st_s,
                    "has_coords": has_coords,
                    "target_x": tx,
                    "target_y": ty,
                    "target_site_name": q.target_site_name.clone().unwrap_or_default(),
                    "deadline_day": q.deadline_day,
                    "days_left": days_left.unwrap_or(0),
                    "pinned_on_atlas": q.pinned_on_atlas,
                    "reward_copper": q.reward_copper,
                    "reward_stones": q.reward_stones,
                    "reward_merit": q.reward_merit,
                    "reward_rep": q.reward_rep,
                    "is_biaoju": q.objective == sim_core::quests::QuestObjectiveKind::EscortBiaojuCaravan,
                })
            })
            .collect();

        json!({
            "ok": true,
            "biaoju": biaoju_json,
            "contracts": contracts,
        })
        .to_string()
    }

    /// Execute an action inside `BulletinBoardUI` (`discover`, `accept`, `claim`, `toggle_pin`, `abandon`).
    pub fn bulletin_board_action(&mut self, act: &str, quest_id: u32, arg: &str) -> String {
        let res = self.game.sim.quest_board_action(act, quest_id, arg);
        self.game.revision += 1;
        self.ui.revision = self.ui.revision.saturating_add(1);
        match res {
            Ok(msg) => json!({ "ok": true, "message": msg }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }
}
