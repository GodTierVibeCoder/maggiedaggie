//! V0.5.12 Split-Pane Graphical Studio JSON snapshots & actions for:
//! - Keep-Open Inventory Drawer (stacked items, Spatial Rings, Auto-Bag, Lock, Gear Deltas, Quickbar Q1..Q4)
//! - Split-Pane Crafting & Refinement Studio (live workstations, wrapped recipes, Stage-2 material picker, batch)
//! - Split-Pane Cultivation & 14-Meridian Studio (meridian diagram, tribulation gauge, chunked meditation, Ti Xiu / Pure Soul)
//! - Drained UI notifications (Breakthrough / Sect Induction Scene Popups, Toasts, Floating Map Text)

use crate::input::Frontend;
use crate::ui::menus::{execute, finalize_open_menu};
use crate::ui::MenuCommand;
use serde_json::{Value, json};
use sim_core::ascension_paths::{AscensionPathAction, CrucibleHazard, soul_tier_required_exp};
use sim_core::components::{
    Body, Cultivation, Health, Inventory, ItemInstance, ItemKind, PartCondition, StableId,
};
use sim_core::content::{CraftDiscipline, ItemCategory};
use sim_core::crafts::{count_inventory_item, find_crafting_station, sorted_recipes};
use sim_core::scene_popups::ScenePopupQueue;
use sim_core::storage_stacking::{item_locked, spatial_ring_bonus};
use sim_core::{Action, Entity};
use std::collections::BTreeSet;

fn capitalize_word(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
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
        .find_map(|e| e.get::<StableId>().is_some_and(|s| s.0 == sid).then_some(e.id()))
}

fn item_def_id(fe: &Frontend, e: Entity) -> String {
    fe.game
        .sim
        .world()
        .get::<ItemKind>(e)
        .map_or_else(String::new, |k| k.0.clone())
}

fn item_category_bucket(cat: ItemCategory, is_container: bool, def_id: &str) -> &'static str {
    if is_container {
        return "bags";
    }
    match cat {
        ItemCategory::Weapon | ItemCategory::Armor | ItemCategory::Tool | ItemCategory::Trinket => "gear",
        ItemCategory::Pill | ItemCategory::Food | ItemCategory::Manual => "pills",
        ItemCategory::LiquidContainer
            if def_id.contains("bag")
                || def_id.contains("pouch")
                || def_id.contains("ring")
                || def_id.contains("gourd")
                || def_id.contains("satchel")
                || def_id.contains("box") =>
        {
            "bags"
        }
        _ => "mats",
    }
}

fn recipe_category(d: CraftDiscipline, out_id: &str) -> &'static str {
    if out_id.contains("bag")
        || out_id.contains("satchel")
        || out_id.contains("box")
        || out_id.contains("gourd")
        || out_id.contains("kit")
        || out_id.contains("furniture")
    {
        return "bags_kits";
    }
    if out_id.contains("pickaxe")
        || out_id.contains("axe")
        || out_id.contains("sickle")
        || out_id.contains("rod")
        || out_id.contains("hammer")
    {
        return "tools";
    }
    match d {
        CraftDiscipline::Alchemy => "alchemy",
        CraftDiscipline::Cooking => "cooking",
        CraftDiscipline::Forging | CraftDiscipline::Tailoring => "gear",
        CraftDiscipline::Carpentry
        | CraftDiscipline::Masonry
        | CraftDiscipline::Talisman
        | CraftDiscipline::Puppetry => "bags_kits",
    }
}

fn quality_rank(q: Option<&str>) -> u8 {
    match q.unwrap_or("") {
        "Divine" | "Immortal" => 6,
        "Peerless" | "Masterwork" => 5,
        "Flawless" | "Superior" => 4,
        "Fine" => 3,
        "Standard" | "Common" => 2,
        "Crude" | "Shoddy" => 1,
        _ => 0,
    }
}

/// Normalized `(x, y)` coordinates (`0..1` x `0..1`) for the 14 classic meridians + Lower Dantian silhouette.
fn meridian_chart_coords(idx: usize, name: &str, kind: &str) -> (f32, f32) {
    let low = name.to_lowercase();
    if kind == "dantian" || low.contains("dantian") {
        return (0.50, 0.56);
    }
    if low.contains("governing") || low.contains("du ") {
        return (0.50, 0.16);
    }
    if low.contains("conception") || low.contains("ren ") {
        return (0.50, 0.34);
    }
    if low.contains("belt") || low.contains("dai ") {
        return (0.50, 0.49);
    }
    if low.contains("thrusting") || low.contains("chong") {
        return (0.50, 0.42);
    }
    let presets: [(f32, f32); 14] = [
        (0.32, 0.25),
        (0.68, 0.25),
        (0.24, 0.37),
        (0.76, 0.37),
        (0.20, 0.50),
        (0.80, 0.50),
        (0.36, 0.42),
        (0.64, 0.42),
        (0.38, 0.66),
        (0.62, 0.66),
        (0.34, 0.78),
        (0.66, 0.78),
        (0.39, 0.89),
        (0.61, 0.89),
    ];
    presets[idx % presets.len()]
}

impl Frontend {
    /// Clear any quickbar slots (`Q1..Q4`) whose item count across pack, gear, and containers hit zero.
    pub fn prune_depleted_quickbar(&mut self) {
        let Some(player) = self.game.sim.controlled_creature() else { return };
        let world = self.game.sim.world();
        let mut owned: Vec<Entity> = world
            .get::<Inventory>(player)
            .map(|iv| iv.items.clone())
            .unwrap_or_default();
        if let Some(body) = world.get::<Body>(player) {
            owned.extend(body.equipped());
        }
        // Also walk any carried sub-container inventories (Herb Satchel, Pill Gourd, Spatial Ring).
        let mut idx = 0;
        while idx < owned.len() {
            let e = owned[idx];
            idx += 1;
            if let Some(sub) = world.get::<Inventory>(e) {
                owned.extend(sub.items.iter().copied());
            }
        }
        for slot in &mut self.ui.item_quickbar {
            if let Some(def_id) = slot.as_deref() {
                let remaining = owned
                    .iter()
                    .filter(|&&e| world.get::<ItemKind>(e).is_some_and(|k| k.0 == def_id))
                    .count();
                if remaining == 0 {
                    *slot = None;
                }
            }
        }
    }

    fn build_quickbar_values(&self, player: Entity) -> Vec<Value> {
        let mut quickbar = Vec::with_capacity(4);
        let world = self.game.sim.world();
        let items_reg = &self.game.sim.content().items;
        let inv_items = world.get::<Inventory>(player).map(|iv| iv.items.as_slice()).unwrap_or(&[]);
        for (slot_idx, slot_def) in self.ui.item_quickbar.iter().enumerate() {
            if let Some(def_id) = slot_def {
                let def = items_reg.get(def_id);
                let name = def.map_or_else(|| def_id.clone(), |d| d.name.clone());
                let sprite = def
                    .and_then(|d| d.sprite.clone())
                    .unwrap_or_else(|| def_id.clone());
                let sprite_tags = inv_items
                    .iter()
                    .find(|e| world.get::<ItemKind>(**e).is_some_and(|k| &k.0 == def_id))
                    .map(|e| {
                        sim_core::furniture::sprite_tags_for_material_item(
                            self.game.sim.content(),
                            world.get::<sim_core::components::ItemInstance>(*e),
                            def_id,
                        )
                        .join(",")
                    })
                    .unwrap_or_default();
                let count = inv_items
                    .iter()
                    .filter(|e| world.get::<ItemKind>(**e).is_some_and(|k| &k.0 == def_id))
                    .count();
                quickbar.push(json!({
                    "slot": slot_idx,
                    "def_id": def_id,
                    "name": name,
                    "count": count,
                    "sprite": sprite,
                    "sprite_tags": sprite_tags,
                }));
            } else {
                quickbar.push(json!({
                    "slot": slot_idx,
                    "def_id": "",
                    "name": "",
                    "count": 0,
                    "sprite": "",
                    "sprite_tags": "",
                }));
            }
        }
        quickbar
    }

    /// Lightweight 4-slot JSON array for the HUD Item Quickbar (`Q1..Q4`) without serializing the entire pack.
    pub fn item_quickbar_json(&mut self) -> String {
        self.prune_depleted_quickbar();
        let Some(player) = self.game.sim.controlled_creature() else {
            return "[]".to_string();
        };
        serde_json::to_string(&self.build_quickbar_values(player)).unwrap_or_else(|_| "[]".to_string())
    }

    fn item_inspect_fields(
        &self,
        entity: Entity,
        iv: &sim_core::ItemView,
        unappraised: bool,
        player_opt: Option<Entity>,
    ) -> serde_json::Map<String, Value> {
        let def_id = item_def_id(self, entity);
        let reg = self.game.sim.content();
        let def = reg.items.get(&def_id);
        let inst = self.game.sim.world().get::<ItemInstance>(entity);
        let description = if unappraised {
            "Unappraised relic. Appraise to reveal its true grade, craft, and inscriptions.".to_string()
        } else {
            def.map_or_else(String::new, |d| d.description.clone())
        };
        let grade = if unappraised {
            String::new()
        } else {
            iv.grade.as_ref().map_or_else(String::new, |(g, sg)| format!("{g} ({sg})"))
        };
        let quality = if unappraised {
            String::new()
        } else {
            iv.quality.clone().unwrap_or_default()
        };
        let damage = if unappraised {
            String::new()
        } else {
            iv.damage.map_or_else(String::new, |d| format!("{}-{}", d.min, d.max))
        };
        let thrown_damage = iv.thrown_damage.map_or_else(String::new, |d| format!("{}-{}", d.min, d.max));
        let equip_slot = iv.equip.clone().unwrap_or_default();
        let durability = iv.durability.map_or_else(String::new, |(cur, max)| format!("{cur}/{max}"));
        let refinement = if unappraised { 0 } else { iv.refinement };
        let value = def.map_or(0, |d| d.value);
        let material = inst
            .and_then(|i| i.material_id.as_deref())
            .and_then(|mid| reg.materials.get(mid).map(|m| m.name.clone()))
            .or_else(|| {
                def.map(|d| {
                    reg.materials
                        .get(&d.material)
                        .map_or_else(|| d.material.clone(), |m| m.name.clone())
                })
            })
            .unwrap_or_default();
        let enchantments: Vec<String> = if unappraised {
            Vec::new()
        } else {
            inst.map(|i| {
                i.enchantments
                    .iter()
                    .map(|eid| reg.enchantments.get(eid).map_or_else(|| eid.clone(), |ed| ed.name.clone()))
                    .collect()
            })
            .unwrap_or_default()
        };
        let sockets: Vec<String> = if unappraised {
            Vec::new()
        } else {
            inst.map(|i| {
                i.sockets
                    .iter()
                    .map(|sid| reg.items.get(sid).map_or_else(|| sid.clone(), |id| id.name.clone()))
                    .collect()
            })
            .unwrap_or_default()
        };
        let bound = inst.is_some_and(|i| i.bound_to.is_some());
        let spirit = inst.is_some_and(|i| i.spirit_id.is_some());
        let cracked = inst.is_some_and(|i| i.cracked);
        let charges = iv.charges.map(|c| c as i32).unwrap_or(-1);
        let unique_relic = !unappraised && def.is_some_and(|d| d.unique_relic);
        let resonance_pct = if unappraised {
            0
        } else {
            sim_core::gear::item_resonance_pct(self.game.sim.world(), entity, player_opt)
        };
        let gear_mods = if unappraised {
            String::new()
        } else {
            sim_core::gear::item_passive_summary(self.game.sim.world(), entity, player_opt)
        };
        let (set_name, set_count, set_bonuses) = if unappraised {
            (String::new(), 0u8, Vec::new())
        } else if let Some(p) = player_opt
            && let Some((sn, sc, sb)) = sim_core::gear::item_set_info(self.game.sim.world(), entity, p)
        {
            (sn, sc, sb)
        } else {
            (String::new(), 0u8, Vec::new())
        };

        let mut map = serde_json::Map::new();
        map.insert("description".to_string(), json!(description));
        map.insert("grade".to_string(), json!(grade));
        map.insert("quality".to_string(), json!(quality));
        map.insert("damage".to_string(), json!(damage));
        map.insert("thrown_damage".to_string(), json!(thrown_damage));
        map.insert("equip_slot".to_string(), json!(equip_slot));
        map.insert("durability".to_string(), json!(durability));
        map.insert("broken".to_string(), json!(iv.broken));
        map.insert("refinement".to_string(), json!(refinement));
        map.insert("value".to_string(), json!(value));
        map.insert("material".to_string(), json!(material));
        map.insert("enchantments".to_string(), json!(enchantments));
        map.insert("sockets".to_string(), json!(sockets));
        map.insert("bound".to_string(), json!(bound));
        map.insert("spirit".to_string(), json!(spirit));
        map.insert("cracked".to_string(), json!(cracked));
        map.insert("charges".to_string(), json!(charges));
        map.insert("unique_relic".to_string(), json!(unique_relic));
        map.insert("resonance_pct".to_string(), json!(resonance_pct));
        map.insert("gear_mods".to_string(), json!(gear_mods));
        map.insert("set_name".to_string(), json!(set_name));
        map.insert("set_count".to_string(), json!(set_count));
        map.insert("set_bonuses".to_string(), json!(set_bonuses));
        map
    }

    /// Rich JSON payload for the non-blocking Keep-Open Inventory Drawer (`godot/xianlu/inventory_bar_ui.gd`).
    pub fn inventory_studio_json(&mut self, tab: &str, sort: &str) -> String {
        self.prune_depleted_quickbar();
        let Some(player) = self.game.sim.controlled_creature() else {
            return json!({ "ok": false, "items": [], "equipped": [], "quickbar": [] }).to_string();
        };
        let Some(inv) = self.game.sim.inventory(player) else {
            return json!({ "ok": false, "items": [], "equipped": [], "quickbar": [] }).to_string();
        };
        let ring_bonus = spatial_ring_bonus(self.game.sim.world(), player);
        let containers = self.game.sim.container_summaries(player);
        let pouch = self
            .game
            .sim
            .wallet(player)
            .map_or_else(|| "0c".to_string(), |w| w.short_label());
        let stacked = self.game.sim.stacked_carried_items(player);
        let quickbar = self.build_quickbar_values(player);

        let equipped: Vec<Value> = inv
            .equipped
            .iter()
            .filter_map(|s| {
                let it = s.item.as_ref()?;
                let def_id = item_def_id(self, it.entity);
                let locked = item_locked(self.game.sim.world(), it.entity);
                let sprite = self
                    .game
                    .sim
                    .content()
                    .items
                    .get(&def_id)
                    .and_then(|d| d.sprite.clone())
                    .unwrap_or_else(|| def_id.clone());
                let sprite_tags = sim_core::furniture::sprite_tags_for_material_item(
                    self.game.sim.content(),
                    self.game.sim.world().get::<sim_core::components::ItemInstance>(it.entity),
                    &def_id,
                )
                .join(",");
                let mut v = json!({
                    "part_name": s.part_name,
                    "sid": it.id.0,
                    "def_id": def_id,
                    "display_name": it.display_name,
                    "weight": it.weight,
                    "armor": it.armor,
                    "locked": locked,
                    "palette_index": it.palette_index,
                    "sprite": sprite,
                    "sprite_tags": sprite_tags,
                });
                let extra = self.item_inspect_fields(it.entity, it, false, Some(player));
                if let Some(obj) = v.as_object_mut() {
                    obj.extend(extra);
                }
                Some(v)
            })
            .collect();

        let tab_low = tab.to_lowercase();
        let mut items: Vec<(u8, f32, String, Value)> = Vec::new();
        for st in stacked {
            let def_id = item_def_id(self, st.representative.entity);
            let bucket = item_category_bucket(st.representative.category, st.is_container, &def_id);
            if tab_low != "all" && !tab_low.is_empty() && tab_low != bucket {
                continue;
            }
            let pinned_slot = self
                .ui
                .item_quickbar
                .iter()
                .position(|x| x.as_deref() == Some(def_id.as_str()))
                .map(|i| i as i32)
                .unwrap_or(-1);
            let sprite = self
                .game
                .sim
                .content()
                .items
                .get(&def_id)
                .and_then(|d| d.sprite.clone())
                .unwrap_or_else(|| def_id.clone());
            let sprite_tags = sim_core::furniture::sprite_tags_for_material_item(
                self.game.sim.content(),
                self.game.sim.world().get::<sim_core::components::ItemInstance>(st.representative.entity),
                &def_id,
            )
            .join(",");
            let gear_delta = st.gear_delta.as_ref().map(|gd| {
                json!({
                    "atk": gd.atk_delta,
                    "def": gd.def_delta,
                    "wt": gd.wt_delta,
                })
            });
            let can_use = st.representative.use_verb.is_some();
            let can_equip = st.representative.equip.is_some();
            let q_rank = quality_rank(st.representative.quality.as_deref());
            let mut v = json!({
                "rep_sid": st.representative.id.0,
                "def_id": def_id,
                "display_name": st.representative.display_name,
                "count": st.count,
                "total_weight": (st.total_weight * 10.0).round() / 10.0,
                "raw_weight": (st.raw_total_weight * 10.0).round() / 10.0,
                "category": bucket,
                "locked": st.locked,
                "unappraised": st.unappraised,
                "stolen": st.representative.stolen_from.is_some(),
                "stolen_from": st.representative.stolen_from.clone().unwrap_or_default(),
                "counterfeit": st.representative.counterfeit,
                "counterfeit_exposed": st.representative.counterfeit_exposed,
                "container_sid": st.container_sid.unwrap_or(0),
                "container_name": st.container_name.unwrap_or_default(),
                "is_container": st.is_container,
                "gear_delta": gear_delta,
                "pinned_slot": pinned_slot,
                "can_use": can_use,
                "can_equip": can_equip,
                "use_verb": st.representative.use_verb.clone().unwrap_or_default(),
                "sprite": sprite,
                "sprite_tags": sprite_tags,
                "palette_index": st.representative.palette_index,
                "armor": st.representative.armor,
                "quality": st.representative.quality.clone().unwrap_or_default(),
            });
            let extra = self.item_inspect_fields(st.representative.entity, &st.representative, st.unappraised, Some(player));
            if let Some(obj) = v.as_object_mut() {
                obj.extend(extra);
            }
            items.push((
                q_rank,
                st.total_weight,
                st.representative.display_name.clone(),
                v,
            ));
        }

        match sort {
            "quality" => items.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.cmp(&b.2))),
            "weight" => items.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.2.cmp(&b.2))),
            "name" => items.sort_by(|a, b| a.2.cmp(&b.2)),
            _ => items.sort_by(|a, b| {
                a.3["category"]
                    .as_str()
                    .cmp(&b.3["category"].as_str())
                    .then_with(|| a.2.cmp(&b.2))
            }),
        }
        let item_vals: Vec<Value> = items.into_iter().map(|(_, _, _, v)| v).collect();

        let container_vals: Vec<Value> = containers
            .into_iter()
            .map(|c| {
                json!({
                    "sid": c.stable_id,
                    "name": c.name,
                    "kind": c.kind,
                    "weight_mult": c.weight_mult,
                    "item_count": c.item_count,
                    "saved_weight": (c.saved_weight * 10.0).round() / 10.0,
                })
            })
            .collect();

        let gsum = sim_core::gear::equipped_gear_summary(self.game.sim.world(), player);
        let active_sets_val: Vec<Value> = gsum
            .active_sets
            .iter()
            .map(|s| json!({ "id": s.id, "name": s.name, "count": s.count, "bonuses": s.active_summaries }))
            .collect();
        let gear_summary_val = json!({
            "atk_res": gsum.atk_resonance_pct,
            "def_res": gsum.def_resonance_pct,
            "hp_pct": gsum.hp_pct,
            "qi_pct": gsum.qi_pct,
            "crit": gsum.crit_chance,
            "lifesteal": gsum.lifesteal_pct,
            "qi_on_hit": gsum.qi_on_hit,
            "rend": gsum.armor_rend_pct,
            "trib_ward": gsum.tribulation_ward_pct,
            "weiya_pierce": gsum.weiya_pierce,
        });

        json!({
            "ok": true,
            "weight": (inv.weight * 10.0).round() / 10.0,
            "capacity": (inv.capacity * 10.0).round() / 10.0,
            "spatial_ring_bonus": (ring_bonus * 10.0).round() / 10.0,
            "armor": inv.armor,
            "pouch": pouch,
            "containers": container_vals,
            "quickbar": quickbar,
            "equipped": equipped,
            "items": item_vals,
            "active_sets": active_sets_val,
            "gear_summary": gear_summary_val,
            "has_rubbing": self.game.sim.player_has_stele_rubbing(),
            "total_entities": inv.carried.len(),
        })
        .to_string()
    }

    /// Perform an action inside the non-blocking Inventory Drawer (`use_or_equip`, `toggle_lock`, `auto_bag`, `pin_quickbar`, etc.).
    pub fn inventory_studio_action(&mut self, act: &str, sid: u64, arg: &str) -> String {
        let result: Result<String, String> = (|| {
            let player = self.game.sim.controlled_creature().ok_or("No active protagonist.")?;
            match act {
                "auto_bag" => {
                    let msg = self.game.sim.auto_sort_containers()?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "unpin_quickbar" => {
                    let idx: usize = arg.parse().map_err(|_| "Invalid quickbar slot.")?;
                    if idx >= 4 {
                        return Err("Quickbar slot out of range (0..3).".to_string());
                    }
                    self.ui.item_quickbar[idx] = None;
                    Ok(format!("Cleared quickbar slot Q{}.", idx + 1))
                }
                "use_quickbar" => {
                    let idx: usize = arg.parse().map_err(|_| "Invalid quickbar slot.")?;
                    if idx >= 4 {
                        return Err("Quickbar slot out of range (0..3).".to_string());
                    }
                    let def_id = self.ui.item_quickbar[idx]
                        .clone()
                        .ok_or_else(|| format!("Quickbar Q{} is empty.", idx + 1))?;
                    let found = self
                        .game
                        .sim
                        .world()
                        .get::<Inventory>(player)
                        .and_then(|iv| {
                            iv.items.iter().copied().find(|e| {
                                self.game.sim.world().get::<ItemKind>(*e).is_some_and(|k| k.0 == def_id)
                            })
                        })
                        .ok_or_else(|| format!("No [{def_id}] remaining in inventory."))?;
                    let iv = self.game.sim.item_view(found).ok_or("Item unavailable.")?;
                    let action = if iv.use_verb.is_some() {
                        Action::Use(found)
                    } else if iv.equip.is_some() {
                        Action::Equip(found)
                    } else {
                        return Err(format!("Cannot quick-use {}.", iv.display_name));
                    };
                    let dname = iv.display_name;
                    self.game.sim.submit(action);
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    self.prune_depleted_quickbar();
                    Ok(format!("Used Q{}: {dname}.", idx + 1))
                }
                "toggle_lock" => {
                    let msg = self.game.sim.toggle_item_lock(sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "appraise" => {
                    let msg = self.game.sim.appraise_any_item(sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "forge_counterfeit" => {
                    let msg = self.game.sim.forge_counterfeit_relic(sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "toggle_container" => {
                    let target_opt = if arg.is_empty() || arg == "0" {
                        None
                    } else {
                        arg.parse::<u64>().ok()
                    };
                    let msg = self.game.sim.toggle_store_in_container(sid, target_opt)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "pin_quickbar" => {
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found.")?;
                    let def_id = item_def_id(self, e);
                    let dname = self
                        .game
                        .sim
                        .item_view(e)
                        .map_or_else(|| def_id.clone(), |v| v.display_name);
                    let slot = if arg == "auto" || arg.is_empty() {
                        self.ui
                            .item_quickbar
                            .iter()
                            .position(|x| x.as_deref() == Some(def_id.as_str()))
                            .or_else(|| self.ui.item_quickbar.iter().position(Option::is_none))
                            .unwrap_or(0)
                    } else {
                        arg.parse::<usize>().map_err(|_| "Invalid slot.")?.min(3)
                    };
                    self.ui.item_quickbar[slot] = Some(def_id);
                    Ok(format!("Pinned {dname} to Quickbar Q{}.", slot + 1))
                }
                "use_or_equip" => {
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found.")?;
                    let iv = self.game.sim.item_view(e).ok_or("Item unavailable.")?;
                    let dname = iv.display_name.clone();
                    let is_equipped = self
                        .game
                        .sim
                        .world()
                        .get::<Body>(player)
                        .is_some_and(|b| b.parts.iter().any(|p| p.equipped == Some(e)));
                    let action = if is_equipped {
                        Action::Unequip(e)
                    } else if iv.use_verb.is_some() {
                        Action::Use(e)
                    } else if iv.equip.is_some() {
                        Action::Equip(e)
                    } else {
                        return Err(format!("{dname} cannot be directly used or equipped."));
                    };
                    self.game.sim.submit(action);
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    self.prune_depleted_quickbar();
                    Ok(if is_equipped {
                        format!("Unequipped {dname}.")
                    } else if iv.use_verb.is_some() {
                        format!("Used {dname}.")
                    } else {
                        format!("Equipped {dname}.")
                    })
                }
                "equip" => {
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found.")?;
                    let iv = self.game.sim.item_view(e).ok_or("Item unavailable.")?;
                    if iv.equip.is_none() {
                        return Err(format!("{} cannot be equipped.", iv.display_name));
                    }
                    let dname = iv.display_name;
                    self.game.sim.submit(Action::Equip(e));
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    Ok(format!("Equipped {dname}."))
                }
                "unequip" => {
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found.")?;
                    let dname = self
                        .game
                        .sim
                        .item_view(e)
                        .map_or_else(|| "item".to_string(), |v| v.display_name);
                    self.game.sim.submit(Action::Unequip(e));
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    Ok(format!("Unequipped {dname}."))
                }
                "drop_one" => {
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found.")?;
                    if item_locked(self.game.sim.world(), e) {
                        return Err("Item is locked! Unlock it before dropping.".to_string());
                    }
                    let dname = self
                        .game
                        .sim
                        .item_view(e)
                        .map_or_else(|| "item".to_string(), |v| v.display_name);
                    self.game.sim.submit(Action::Drop(e));
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    self.prune_depleted_quickbar();
                    Ok(format!("Dropped {dname}."))
                }
                "drop_stack" => {
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found.")?;
                    if item_locked(self.game.sim.world(), e) {
                        return Err("Stack is locked! Unlock before dropping.".to_string());
                    }
                    let stacked = self.game.sim.stacked_carried_items(player);
                    let Some(group) = stacked.into_iter().find(|g| g.entities.contains(&e)) else {
                        return Err("Stack no longer in bag.".to_string());
                    };
                    let mut dropped = 0usize;
                    for ent in group.entities {
                        if item_locked(self.game.sim.world(), ent) {
                            continue;
                        }
                        self.game.sim.submit(Action::Drop(ent));
                        self.game.outcome = self.game.sim.advance_until_input();
                        dropped += 1;
                    }
                    self.game.revision += 1;
                    Ok(format!("Dropped {dropped}× {}.", group.representative.display_name))
                }
                "open_item_menu" => {
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found.")?;
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenItemMenu(e));
                    finalize_open_menu(&self.game, &mut self.ui);
                    Ok(String::new())
                }
                _ => Err(format!("Unknown inventory action '{act}'.")),
            }
        })();
        self.ui.revision = self.ui.revision.saturating_add(1);
        match result {
            Ok(msg) => json!({ "ok": true, "message": msg }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }

    /// Rich JSON payload for the split-pane Crafting & Refinement Studio (`godot/xianlu/crafting_studio_ui.gd`).
    pub fn crafting_studio_json(&mut self) -> String {
        let Some(player) = self.game.sim.controlled_creature() else {
            return json!({ "ok": false, "workstations": [], "recipes": [], "upgradable": [] }).to_string();
        };
        let reg = self.game.sim.content().clone();
        let station_defs = [
            ("smithing_anvil", "Anvil"),
            ("carpentry_bench", "Carpentry"),
            ("smelting_furnace", "Furnace"),
            ("spirit_loom", "Loom"),
            ("bronze_pill_furnace", "Cauldron"),
            ("cooking_hearth", "Hearth"),
            ("inscription_desk", "Desk"),
        ];
        let mut workstations = Vec::with_capacity(station_defs.len());
        for (st_id, label) in station_defs {
            let (present, bonus, fee, full_name) =
                find_crafting_station(self.game.sim.world_mut(), player, st_id);
            workstations.push(json!({
                "id": st_id,
                "label": label,
                "full_name": full_name,
                "present": present,
                "bonus": bonus,
                "fee": fee,
            }));
        }

        let actor_ord = self
            .game
            .sim
            .world()
            .get::<Cultivation>(player)
            .and_then(|c| reg.realms.get(&c.realm))
            .map_or(0, |r| r.order);

        let inv_items = self
            .game
            .sim
            .world()
            .get::<Inventory>(player)
            .map(|iv| iv.items.clone())
            .unwrap_or_default();

        let mut recipes_json = Vec::new();
        for (idx, r) in sorted_recipes(&reg).into_iter().enumerate() {
            let realm_ok = r
                .min_realm
                .as_ref()
                .and_then(|id| reg.realms.get(id))
                .is_none_or(|need| actor_ord >= need.order);
            let (station_ok, station_label, station_fee) = if let Some(st) = &r.station {
                let (ok, _, fee, sname) = find_crafting_station(self.game.sim.world_mut(), player, st);
                (ok, sname, fee)
            } else {
                (true, "By Hand".to_string(), 0)
            };
            let mut ing_vals = Vec::with_capacity(r.inputs.len());
            let mut max_batch: u32 = 20;
            let mut blocked_reason = String::new();
            if !realm_ok {
                let rname = r
                    .min_realm
                    .as_ref()
                    .and_then(|id| reg.realms.get(id))
                    .map_or("higher realm", |x| x.name.as_str());
                blocked_reason = format!("Requires {rname}");
                max_batch = 0;
            }
            if blocked_reason.is_empty() && !station_ok {
                blocked_reason = format!("Needs {station_label}");
                max_batch = 0;
            }
            for inp in &r.inputs {
                let have = count_inventory_item(self.game.sim.world(), player, &inp.item);
                let ok = have >= inp.count;
                let iname = reg
                    .items
                    .get(&inp.item)
                    .map_or_else(|| inp.item.clone(), |d| d.name.clone());
                let possible = have.checked_div(inp.count).unwrap_or(20);
                max_batch = max_batch.min(possible);
                if blocked_reason.is_empty() && !ok {
                    blocked_reason = format!("Missing {}× {iname} ({have}/{})", inp.count - have, inp.count);
                }
                let inp_sprite = reg
                    .items
                    .get(&inp.item)
                    .and_then(|d| d.sprite.clone())
                    .unwrap_or_else(|| inp.item.clone());
                ing_vals.push(json!({
                    "item_id": inp.item,
                    "name": iname,
                    "have": have,
                    "need": inp.count,
                    "ok": ok,
                    "sprite": inp_sprite,
                }));
            }
            let ready = blocked_reason.is_empty() && max_batch >= 1;

            // Gather distinct unlocked material choices for Stage-2 inheritance previews.
            let mut mat_choices = Vec::new();
            if r.inherit_material {
                let mut seen = BTreeSet::new();
                let input_ids: BTreeSet<&str> = r.inputs.iter().map(|i| i.item.as_str()).collect();
                for ie in &inv_items {
                    if item_locked(self.game.sim.world(), *ie) {
                        continue;
                    }
                    let Some(k) = self.game.sim.world().get::<ItemKind>(*ie) else { continue };
                    if !input_ids.contains(k.0.as_str()) {
                        continue;
                    }
                    let Some(mat_id) = self
                        .game
                        .sim
                        .world()
                        .get::<ItemInstance>(*ie)
                        .and_then(|inst| inst.material_id.clone())
                    else {
                        continue;
                    };
                    if seen.insert(mat_id.clone())
                        && let Some(mdef) = reg.materials.get(&mat_id)
                    {
                        mat_choices.push(json!({
                            "id": mdef.id,
                            "name": mdef.name,
                            "element": mdef.element.map_or("None".to_string(), |e| format!("{e:?}")),
                            "hardness": mdef.hardness,
                        }));
                    }
                }
            }

            let out_sprite = reg
                .items
                .get(&r.output)
                .and_then(|d| d.sprite.clone())
                .unwrap_or_else(|| r.output.clone());
            recipes_json.push(json!({
                "index": idx,
                "id": r.id,
                "name": r.name,
                "discipline": r.discipline.label(),
                "category": recipe_category(r.discipline, &r.output),
                "description": r.description,
                "sprite": out_sprite,
                "sprite_tags": "",
                "station_label": station_label,
                "station_ok": station_ok,
                "station_fee": station_fee,
                "realm_ok": realm_ok,
                "ready": ready,
                "blocked_reason": blocked_reason,
                "max_batch": max_batch.min(20),
                "output_count": r.output_count.unwrap_or(1),
                "inherit_material": r.inherit_material,
                "ingredients": ing_vals,
                "material_choices": mat_choices,
            }));
        }

        // Upgradable gear list (`RefineItem` +1..+9).
        let mut upgradable = Vec::new();
        if let Some(inv) = self.game.sim.inventory(player) {
            for slot in &inv.equipped {
                if let Some(it) = &slot.item
                    && matches!(it.category, ItemCategory::Weapon | ItemCategory::Armor | ItemCategory::Trinket | ItemCategory::Tool)
                    && it.refinement < 9
                {
                    upgradable.push(json!({
                        "sid": it.id.0,
                        "display_name": it.display_name,
                        "equipped": true,
                        "slot_name": slot.part_name,
                        "refinement": it.refinement,
                    }));
                }
            }
            for it in &inv.carried {
                if matches!(it.category, ItemCategory::Weapon | ItemCategory::Armor | ItemCategory::Trinket | ItemCategory::Tool)
                    && it.refinement < 9
                {
                    upgradable.push(json!({
                        "sid": it.id.0,
                        "display_name": it.display_name,
                        "equipped": false,
                        "slot_name": "Bag",
                        "refinement": it.refinement,
                    }));
                }
            }
        }

        json!({
            "ok": true,
            "workstations": workstations,
            "recipes": recipes_json,
            "upgradable": upgradable,
            "spirit_stones": count_inventory_item(self.game.sim.world(), player, "spirit_stone"),
        })
        .to_string()
    }

    /// Execute a crafting batch or gear refinement WITHOUT closing the studio window.
    pub fn crafting_studio_action(&mut self, act: &str, target: &str, batch: i32, material_id: &str) -> String {
        let res: Result<String, String> = (|| {
            let player = self.game.sim.controlled_creature().ok_or("No active protagonist.")?;
            match act {
                "refine" => {
                    let sid: u64 = target.parse().map_err(|_| "Invalid gear id.")?;
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found.")?;
                    let name = self
                        .game
                        .sim
                        .item_view(e)
                        .map_or_else(|| "item".to_string(), |v| v.display_name);
                    self.game.sim.submit(Action::RefineItem(e));
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    Ok(format!("Attempted spirit refinement on {name}."))
                }
                "craft" => {
                    let reg = self.game.sim.content().clone();
                    let recipes = sorted_recipes(&reg);
                    let (idx, recipe) = recipes
                        .iter()
                        .enumerate()
                        .find(|(i, r)| r.id == target || i.to_string() == target)
                        .map(|(i, r)| (i, (*r).clone()))
                        .ok_or_else(|| format!("Unknown recipe '{target}'."))?;
                    // Check readiness before crafting so missing mats return a crisp warning!
                    if let Some(min_r) = &recipe.min_realm
                        && let Some(need) = reg.realms.get(min_r)
                    {
                        let actor_ord = self
                            .game
                            .sim
                            .world()
                            .get::<Cultivation>(player)
                            .and_then(|c| reg.realms.get(&c.realm))
                            .map_or(0, |r| r.order);
                        if actor_ord < need.order {
                            return Err(format!("Requires {} realm.", need.name));
                        }
                    }
                    if let Some(st) = &recipe.station {
                        let (ok, _, _, sname) =
                            find_crafting_station(self.game.sim.world_mut(), player, st);
                        if !ok {
                            return Err(format!("Needs nearby {sname}."));
                        }
                    }
                    for inp in &recipe.inputs {
                        let have = count_inventory_item(self.game.sim.world(), player, &inp.item);
                        if have < inp.count {
                            let iname = reg.items.get(&inp.item).map_or(inp.item.as_str(), |d| d.name.as_str());
                            return Err(format!("Missing {}× {iname} ({have}/{}).", inp.count - have, inp.count));
                        }
                    }
                    // Prioritize requested material_id at front of Inventory.items so crafts inherit it.
                    if !material_id.is_empty() {
                        let items_copy = self
                            .game
                            .sim
                            .world()
                            .get::<Inventory>(player)
                            .map(|iv| iv.items.clone())
                            .unwrap_or_default();
                        let mut matching = Vec::new();
                        let mut rest = Vec::new();
                        for e in items_copy {
                            let is_match = self
                                .game
                                .sim
                                .world()
                                .get::<ItemInstance>(e)
                                .is_some_and(|inst| inst.material_id.as_deref() == Some(material_id))
                                && !item_locked(self.game.sim.world(), e);
                            if is_match {
                                matching.push(e);
                            } else {
                                rest.push(e);
                            }
                        }
                        if let Some(mut inv) = self.game.sim.world_mut().get_mut::<Inventory>(player) {
                            inv.items = matching;
                            inv.items.extend(rest);
                        }
                    }
                    let want = batch.clamp(1, 20) as u32;
                    let mut done = 0u32;
                    for _ in 0..want {
                        let still_ok = recipe.inputs.iter().all(|inp| {
                            count_inventory_item(self.game.sim.world(), player, &inp.item) >= inp.count
                        });
                        if !still_ok {
                            break;
                        }
                        self.game.sim.submit(Action::Craft(idx as u16));
                        self.game.outcome = self.game.sim.advance_until_input();
                        done += 1;
                    }
                    self.game.revision += 1;
                    if done == 0 {
                        Err(format!("Could not craft {}.", recipe.name))
                    } else if done == 1 {
                        Ok(format!("Crafted {}.", recipe.name))
                    } else {
                        Ok(format!("Crafted {done}× {}.", recipe.name))
                    }
                }
                _ => Err(format!("Unknown crafting action '{act}'.")),
            }
        })();
        self.ui.revision = self.ui.revision.saturating_add(1);
        match res {
            Ok(msg) => json!({ "ok": true, "message": msg }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }

    /// Rich JSON payload for the split-pane Cultivation & 14-Meridian Studio (`godot/xianlu/cultivation_studio_ui.gd`).
    pub fn cultivation_studio_json(&mut self) -> String {
        let Some(player) = self.game.sim.controlled_creature() else {
            return json!({ "ok": false }).to_string();
        };
        let cv = self.game.sim.cultivation(player);
        let prof = self.game.sim.profile(player);
        let qi_cap_pct = sim_core::meridians::qi_capacity_percent(self.game.sim.world(), player);
        let mut meridians = Vec::new();
        if let Some(body) = self.game.sim.world().get::<Body>(player) {
            for (idx, p) in body.parts.iter().filter(|p| p.internal).enumerate() {
                let (nx, ny) = meridian_chart_coords(idx, &p.name, &p.kind);
                let cond = match p.condition {
                    PartCondition::Healthy => "healthy",
                    PartCondition::Blocked => "blocked",
                    PartCondition::Damaged => "damaged",
                    PartCondition::Severed => "severed",
                };
                meridians.push(json!({
                    "id": p.id,
                    "name": p.name,
                    "kind": p.kind,
                    "condition": cond,
                    "x": nx,
                    "y": ny,
                }));
            }
        }
        // Tribulation readiness heuristic.
        let (hp_cur, hp_max) = self
            .game
            .sim
            .world()
            .get::<Health>(player)
            .map_or((1, 1), |h| (h.current, h.max.max(1)));
        let armor = self.game.sim.inventory(player).map_or(0, |i| i.armor);
        let pills = count_inventory_item(self.game.sim.world(), player, "foundation_pill")
            + count_inventory_item(self.game.sim.world(), player, "qi_gathering_pill");
        let trib_ready = ((hp_cur * 55 / hp_max) + (qi_cap_pct as i32 * 30 / 100) + armor.min(10) + (pills as i32 * 5).min(15)).clamp(5, 100);

        // Carried method manuals / scriptures.
        let mut manuals = Vec::new();
        if let Some(inv) = self.game.sim.inventory(player) {
            for it in &inv.carried {
                if it.category == ItemCategory::Manual {
                    manuals.push(json!({
                        "sid": it.id.0,
                        "name": it.display_name,
                        "def_id": item_def_id(self, it.entity),
                    }));
                }
            }
        }

        // Ti Xiu & Pure Soul status + unlocked catalyst counts.
        let now_tick = self.game.sim.world().resource::<sim_core::systems::GameTime>().ticks;
        let ap = self.game.sim.ascension_paths();
        let temper_cd = ap.tixiu.last_temper_tick.saturating_add(80).saturating_sub(now_tick);
        let refine_cd = ap.soul.last_refine_tick.saturating_add(120).saturating_sub(now_tick);
        let sanity = self
            .game
            .sim
            .world()
            .get::<sim_core::persona_stats::PersonaStats>(player)
            .map_or(100, |p| p.sanity);
        let is_xinmo = self.game.sim.player_species() == sim_core::species::PlayableSpecies::HeartDemon;
        let body_req = if ap.tixiu.realm == sim_core::ascension_paths::BodyTemperingRealm::ShatterVoidBodyGod {
            sim_core::ascension_paths::unbound_required_crucible(ap.tixiu.unbound_flesh_tier)
        } else {
            ap.tixiu.realm.required_crucible()
        };
        let body_can_bt = ap.tixiu.realm.tier() < 9 && ap.tixiu.crucible_progress >= body_req;
        let is_rootless = sim_core::ascension_paths::is_pure_rootless(self.game.sim.world(), player);
        let unbound_tier = ap.tixiu.unbound_flesh_tier;
        let unbound_req = sim_core::ascension_paths::unbound_required_crucible(unbound_tier);
        let can_shatter_ceiling = ap.tixiu.realm == sim_core::ascension_paths::BodyTemperingRealm::ShatterVoidBodyGod
            && is_rootless
            && unbound_tier < sim_core::ascension_paths::UNBOUND_MAX_TIER
            && ap.tixiu.crucible_progress >= unbound_req;
        let anti_qi_pct = sim_core::ascension_paths::unbound_anti_qi_reduction_pct(self.game.sim.world(), player);
        let dantian_shattered = sim_core::meridians::is_dantian_shattered(self.game.sim.world(), player);
        let can_patron_miracle = {
            let silver = self.game.sim.world().get::<sim_core::components::Wallet>(player).map_or(0, |w| w.total_copper_value());
            let pol = self.game.sim.world().resource::<sim_core::sect_politics::SectPoliticsState>();
            let founded = self.game.sim.world().resource::<sim_core::sect::SectState>().founded;
            let emp = self.game.sim.world().resource::<sim_core::mortal_empire::MortalEmpireState>();
            let sect_ok = (founded || pol.enrolled_faction.is_some()) && (pol.merit >= 80 || pol.rank >= sim_core::sect::SectRank::CoreDisciple);
            let emp_ok = emp.imperial_merit >= 60 || emp.is_state_preceptor || emp.player_is_emperor;
            dantian_shattered && silver >= 150 && (sect_ok || emp_ok)
        };
        let patron_status = {
            let silver = self.game.sim.world().get::<sim_core::components::Wallet>(player).map_or(0, |w| w.total_copper_value());
            let pol = self.game.sim.world().resource::<sim_core::sect_politics::SectPoliticsState>();
            let emp = self.game.sim.world().resource::<sim_core::mortal_empire::MortalEmpireState>();
            format!("Need 150c ({silver}/150) + Sect Merit {}/80 or Imperial {}/60", pol.merit, emp.imperial_merit)
        };
        let find_unlocked_sid = |ids: &[&str]| -> u64 {
            let w = self.game.sim.world();
            let Some(inv) = w.get::<Inventory>(player) else { return 0 };
            for &it in &inv.items {
                if sim_core::storage_stacking::item_locked(w, it) {
                    continue;
                }
                if let Some(k) = w.get::<ItemKind>(it)
                    && ids.contains(&k.0.as_str())
                {
                    return w.get::<StableId>(it).map_or(0, |s| s.0);
                }
            }
            0
        };
        let nirvana_pill_sid = find_unlocked_sid(&["nine_turn_nirvana_pill"]);
        let usurper_sid = find_unlocked_sid(&["crimson_dantian_usurper_pill", "harvested_golden_core"]);
        let body_can_punch = ap.tixiu.realm.tier() >= 8;
        let beast_food = ["beast_core", "ginseng_beast_broth", "braised_spirit_carp", "blood_tempering_pill", "spirit_carp", "lingzhi", "meat_bun"]
            .iter()
            .map(|id| count_inventory_item(self.game.sim.world(), player, id))
            .sum::<u32>();
        let bath_cats = ["yao_blood_tub_essence", "blood_tempering_pill", "beast_core"]
            .iter()
            .map(|id| count_inventory_item(self.game.sim.world(), player, id))
            .sum::<u32>();
        let soul_cats = ["soul_cleansing_incense", "spirit_stone"]
            .iter()
            .map(|id| count_inventory_item(self.game.sim.world(), player, id))
            .sum::<u32>();
        let soul_req = soul_tier_required_exp(ap.soul.soul_tier);
        let soul_can_bt = ap.soul.soul_tier < 6 && ap.soul.soul_exp >= soul_req;

        let techniques: Vec<Value> = cv
            .as_ref()
            .map(|c| {
                c.techniques
                    .iter()
                    .map(|t| {
                        json!({
                            "slot": t.slot,
                            "name": t.name,
                            "qi_cost": t.qi_cost,
                            "mastery": t.mastery_label,
                            "exp": t.exp,
                            "next_exp": t.next_exp,
                            "description": t.description,
                            "zero_qi": t.qi_cost == 0,
                            "unbound_enhanced": t.qi_cost == 0 && unbound_tier >= 1,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let ppos = self.game.sim.player_pos().unwrap_or_default();
        let has_severed_limb = self
            .game
            .sim
            .world()
            .get::<sim_core::components::Body>(player)
            .is_some_and(|b| {
                b.parts
                    .iter()
                    .any(|p| !p.internal && p.condition == sim_core::components::PartCondition::Severed)
            });
        let (wild_lava, wild_frost, wild_grav) = {
            let w_mut = self.game.sim.world_mut();
            (
                sim_core::crucible_soul_depth::nearby_crucible_source(
                    w_mut,
                    ppos,
                    sim_core::ascension_paths::CrucibleHazard::LavaCrucible,
                )
                .map(|(_, _, lbl)| lbl.to_string())
                .unwrap_or_default(),
                sim_core::crucible_soul_depth::nearby_crucible_source(
                    w_mut,
                    ppos,
                    sim_core::ascension_paths::CrucibleHazard::GlacierAbyss,
                )
                .map(|(_, _, lbl)| lbl.to_string())
                .unwrap_or_default(),
                sim_core::crucible_soul_depth::nearby_crucible_source(
                    w_mut,
                    ppos,
                    sim_core::ascension_paths::CrucibleHazard::TitanGravity,
                )
                .map(|(_, _, lbl)| lbl.to_string())
                .unwrap_or_default(),
            )
        };
        let carried_weapons: Vec<Value> = self
            .game
            .sim
            .inventory(player)
            .map(|inv| {
                inv.carried
                    .iter()
                    .filter(|it| it.category == ItemCategory::Weapon)
                    .map(|it| {
                        json!({
                            "sid": it.id.0,
                            "name": it.display_name,
                            "bound": self.game.sim.ascension_paths().soul.bound_blade_sids.contains(&it.id.0),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let ts = self.game.sim.world().resource::<sim_core::cultivation::TribulationState>();
        let imm = self.game.sim.world().resource::<sim_core::immortal::ImmortalState>();
        let ap = self.game.sim.ascension_paths();
        let trib_phase8_json = json!({
            "active": ts.active.is_some(),
            "waves_left": ts.active.as_ref().map_or(0, |a| a.waves_left),
            "waves_done": ts.active.as_ref().map_or(0, |a| a.waves_done),
            "ascension_storm": ts.ascension_storm,
            "fist_shatter_stance": ts.fist_shatter_stance,
            "bolts_punched": ts.bolts_punched,
            "bolts_severed": ts.bolts_severed,
            "celestial_gate_open": imm.celestial_gate_open,
            "earth_bound_sovereign": imm.earth_bound_sovereign,
            "steles_count": imm.ascension_steles.len(),
            "can_summon_ascension": cv.as_ref().is_some_and(|c| c.realm == "tribulation_transcendence")
                || ap.tixiu.realm == sim_core::ascension_paths::BodyTemperingRealm::ShatterVoidBodyGod
                || ap.soul.soul_tier >= 6,
        });
        let totem_key = match ap.tixiu.dharma_totem {
            sim_core::ascension_paths::YaoDharmaTotem::None => "none",
            sim_core::ascension_paths::YaoDharmaTotem::DragonElephant => "dragon_elephant",
            sim_core::ascension_paths::YaoDharmaTotem::VajraApe => "vajra_ape",
            sim_core::ascension_paths::YaoDharmaTotem::WhiteTiger => "white_tiger",
            sim_core::ascension_paths::YaoDharmaTotem::BasaltTortoise => "basalt_tortoise",
        };
        let tixiu_json = json!({
            "realm": ap.tixiu.realm.label(),
            "tier": ap.tixiu.realm.tier(),
            "crucible": ap.tixiu.crucible_progress,
            "required": body_req,
            "vitality": ap.tixiu.blood_vitality,
            "max_vitality": ap.tixiu.max_blood_vitality,
            "shackles": ap.tixiu.shackles_worn,
            "burst_turns": ap.tixiu.unlatched_burst_turns,
            "can_breakthrough": body_can_bt,
            "can_punch_thunder": body_can_punch,
            "temper_cd": if ap.tixiu.last_temper_tick > 0 { temper_cd } else { 0 },
            "food_count": beast_food,
            "bath_count": bath_cats,
            "unbound_tier": unbound_tier,
            "unbound_label": sim_core::ascension_paths::unbound_tier_label(unbound_tier),
            "unbound_next_label": sim_core::ascension_paths::unbound_tier_label((unbound_tier + 1).min(4)),
            "unbound_required": unbound_req,
            "can_shatter_ceiling": can_shatter_ceiling,
            "anti_qi_pct": anti_qi_pct,
            "hybrid_scar": ap.tixiu.hybrid_graft_scar,
            "shattered_vow": ap.tixiu.shattered_dantian_vow,
            "region_tiers": ap.tixiu.region_tiers,
            "region_exp": ap.tixiu.region_exp,
            "over_temper_streak": ap.tixiu.over_temper_streak,
            "overdrive_turns": ap.tixiu.overdrive_turns,
            "exhaustion_turns": ap.tixiu.exhaustion_turns,
            "dharma_totem": totem_key,
            "dharma_totem_label": ap.tixiu.dharma_totem.label(),
            "has_severed_limb": has_severed_limb,
            "nearby_lava": wild_lava,
            "nearby_frost": wild_frost,
            "nearby_gravity": wild_grav,
        });
        let dantian_fork_json = json!({
            "shattered": dantian_shattered,
            "vow_active": ap.tixiu.shattered_dantian_vow,
            "can_patron_miracle": can_patron_miracle,
            "patron_status": patron_status,
            "nirvana_pill_sid": nirvana_pill_sid,
            "usurper_sid": usurper_sid,
        });
        let soul_json = json!({
            "tier": ap.soul.soul_tier,
            "exp": ap.soul.soul_exp,
            "required": soul_req,
            "force": ap.soul.soul_force,
            "max_force": ap.soul.max_soul_force,
            "blades": ap.soul.telekinetic_blades,
            "astral_turns": ap.soul.astral_projection_turns,
            "illusion_turns": ap.soul.illusion_domain_turns,
            "can_breakthrough": soul_can_bt,
            "refine_cd": if ap.soul.last_refine_tick > 0 { refine_cd } else { 0 },
            "catalyst_count": soul_cats,
            "severings": ap.soul.severings,
            "active_severing_trial": ap.soul.active_severing_trial,
            "severing_choice": match ap.soul.active_severing_choice {
                Some(sim_core::ascension_paths::SoulSeveringChoice::RuthlessWangQing) => "wang_qing",
                Some(sim_core::ascension_paths::SoulSeveringChoice::PassionateYouQing) => "you_qing",
                None => "",
            },
            "fenshen_alive": ap.soul.fenshen_sid.is_some(),
            "fenshen_guard_mode": ap.soul.fenshen_guard_mode,
            "bound_blade_sids": ap.soul.bound_blade_sids,
            "carried_weapons": carried_weapons,
            "yin_soul_turns": ap.soul.yin_soul_turns,
            "decoy_count": ap.soul.decoy_sids.len(),
        });
        let xinmo_json = json!({
            "host_name": ap.xinmo.host_name,
            "host_realm": ap.xinmo.host_realm,
            "obsession": ap.xinmo.host_obsession,
            "erosion": ap.xinmo.erosion,
            "seized_body": ap.xinmo.seized_body,
            "masquerade": ap.xinmo.masquerade,
            "demon_seeds": ap.xinmo.demon_seeds,
            "in_mind_sea": ap.xinmo.in_mind_sea,
        });
        let aura_stance_json = self
            .game
            .sim
            .player()
            .map(|p| {
                let s = sim_core::weiya::aura_stance_of(self.game.sim.world(), p);
                json!({
                    "key": s.key(),
                    "label": s.label(),
                    "description": s.description(),
                })
            })
            .unwrap_or_else(|| json!({ "key": "unleashed", "label": "Unleashed", "description": "" }));

        let custom_arts_forge_json = {
            use sim_core::dao_creation::{
                CustomArtKind, CustomArtsRegistry, domain_comprehension_score, grade_for_score,
                predicted_flaw_count,
            };
            let (can_forge_martial, can_forge_method) = self.game.sim.custom_art_realm_gates();
            let qi_cur = cv.as_ref().map_or(0, |c| c.qi);
            let blank_slips = count_inventory_item(self.game.sim.world(), player, "blank_jade_slip");
            let active_method_id = self
                .game
                .sim
                .world()
                .get::<Cultivation>(player)
                .and_then(|c| c.method.clone())
                .unwrap_or_default();
            let player_daos = self
                .game
                .sim
                .world()
                .get::<sim_core::components::DaoMastery>(player)
                .map(|dm| dm.daos.clone())
                .unwrap_or_default();
            let mut dao_entries: Vec<(u32, String, Value)> = self
                .game
                .sim
                .content()
                .daos
                .iter()
                .map(|(id, def)| {
                    let pts = player_daos.get(id).copied().unwrap_or(0);
                    let base_score = domain_comprehension_score(
                        self.game.sim.world(),
                        player,
                        id,
                        CustomArtKind::MartialStrike,
                    );
                    let (base_grade, base_perfection) = grade_for_score(base_score);
                    let base_flaws = predicted_flaw_count(base_score);
                    let leap_score = domain_comprehension_score(
                        self.game.sim.world(),
                        player,
                        id,
                        CustomArtKind::FootworkLeap,
                    );
                    let (leap_grade, leap_perfection) = grade_for_score(leap_score);
                    let leap_flaws = predicted_flaw_count(leap_score);
                    let short_label = capitalize_word(id);
                    let default_element = def.element.map_or("", |e| e.label());
                    (
                        pts,
                        id.clone(),
                        json!({
                            "id": id,
                            "name": def.name,
                            "short_label": short_label,
                            "points": pts,
                            "default_element": default_element,
                            "base_score": base_score,
                            "base_grade": base_grade,
                            "base_perfection": base_perfection,
                            "base_flaws": base_flaws,
                            "leap_score": leap_score,
                            "leap_grade": leap_grade,
                            "leap_perfection": leap_perfection,
                            "leap_flaws": leap_flaws,
                        }),
                    )
                })
                .collect();
            dao_entries.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            let daos_json: Vec<Value> = dao_entries.into_iter().map(|(_, _, v)| v).collect();

            let art_kinds_json = json!([
                {
                    "id": "martial_strike",
                    "label": "Martial Strike",
                    "requires_core": false,
                    "summary": "Close-range strike infused with Dao intent.",
                },
                {
                    "id": "qi_bolt",
                    "label": "Qi Projection",
                    "requires_core": false,
                    "summary": "Ranged qi projectile scaling with comprehension.",
                },
                {
                    "id": "footwork_leap",
                    "label": "Footwork Art",
                    "requires_core": false,
                    "summary": "Movement leap art scaling with lightness & Dao.",
                },
                {
                    "id": "guard_heal",
                    "label": "Breathing Recovery",
                    "requires_core": false,
                    "summary": "Self-restoration circulation technique.",
                },
                {
                    "id": "cultivation_method",
                    "label": "Cultivation Scripture",
                    "requires_core": true,
                    "summary": "Original breathing scripture for idle cultivation.",
                },
            ]);
            let elements_json = json!([
                { "id": "auto", "label": "Auto (Dao)" },
                { "id": "wood", "label": "Wood" },
                { "id": "fire", "label": "Fire" },
                { "id": "earth", "label": "Earth" },
                { "id": "metal", "label": "Metal" },
                { "id": "water", "label": "Water" },
            ]);
            let mut founded: Vec<Value> = Vec::new();
            if let Some(reg) = self.game.sim.world().get_resource::<CustomArtsRegistry>() {
                for t in reg.techniques.values() {
                    let flaws: Vec<String> = t.flaws.iter().map(|f| f.label().to_string()).collect();
                    founded.push(json!({
                        "id": t.id,
                        "name": t.name,
                        "is_method": false,
                        "is_active_method": false,
                        "kind_label": format!("{:?}", t.effect),
                        "grade": t.grade,
                        "perfection": t.perfection,
                        "revisions": t.revisions,
                        "flaws": flaws,
                        "summary": format!(
                            "{} · Cost {} Qi · Rev {}",
                            capitalize_word(t.dao.as_deref().unwrap_or("qi")),
                            t.to_technique_def().qi_cost,
                            t.revisions
                        ),
                    }));
                }
                for m in reg.methods.values() {
                    let flaws: Vec<String> = m.flaws.iter().map(|f| f.label().to_string()).collect();
                    let is_act = active_method_id == m.id;
                    founded.push(json!({
                        "id": m.id,
                        "name": m.name,
                        "is_method": true,
                        "is_active_method": is_act,
                        "kind_label": "Scripture",
                        "grade": m.grade,
                        "perfection": m.perfection,
                        "revisions": m.revisions,
                        "flaws": flaws,
                        "summary": format!(
                            "{} · {}% speed · +{} Qi · Rev {}",
                            m.element.label(),
                            m.progress_percent,
                            m.qi_bonus,
                            m.revisions
                        ),
                    }));
                }
            }
            json!({
                "can_forge_martial": can_forge_martial,
                "can_forge_method": can_forge_method,
                "qi_cur": qi_cur,
                "forge_cost": 6,
                "revise_cost": 5,
                "blank_slips": blank_slips,
                "active_method_id": active_method_id,
                "art_kinds": art_kinds_json,
                "elements": elements_json,
                "daos": daos_json,
                "founded": founded,
            })
        };

        json!({
            "ok": true,
            "stage_label": cv.as_ref().map_or("Mortal".to_string(), |c| c.stage_label.clone()),
            "realm": cv.as_ref().map_or("mortal".to_string(), |c| c.realm.clone()),
            "qi": cv.as_ref().map_or(0, |c| c.qi),
            "max_qi": cv.as_ref().map_or(0, |c| c.max_qi),
            "progress": cv.as_ref().map_or(0, |c| c.progress),
            "progress_required": cv.as_ref().map_or(1, |c| c.progress_required.max(1)),
            "method": cv.as_ref().and_then(|c| c.method.clone()).unwrap_or_else(|| "None".to_string()),
            "element": cv.as_ref().and_then(|c| c.element.clone()).unwrap_or_default(),
            "breakthrough_chance": cv.as_ref().and_then(|c| c.breakthrough_chance).unwrap_or(0),
            "breakthrough_blocked": cv.as_ref().and_then(|c| c.breakthrough_blocked.clone()).unwrap_or_default(),
            "can_breakthrough": cv.as_ref().is_some_and(|c| c.breakthrough_chance.is_some()),
            "heart_demon": cv.as_ref().map_or(0, |c| c.heart_demon),
            "karma": cv.as_ref().map_or(0, |c| c.karma),
            "sanity": sanity,
            "is_xinmo": is_xinmo,
            "spirit_root": prof.as_ref().and_then(|p| p.spirit_root.as_ref().map(|(n, pct)| format!("{n} ({pct}%)"))).unwrap_or_else(|| "Unknown".to_string()),
            "golden_core": prof.as_ref().and_then(|p| p.golden_core.clone()).unwrap_or_default(),
            "physiques": prof.as_ref().map(|p| p.physiques.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()).unwrap_or_default(),
            "qi_capacity_pct": qi_cap_pct,
            "tribulation_readiness": trib_ready,
            "meridians": meridians,
            "manuals": manuals,
            "techniques": techniques,
            "tixiu": tixiu_json,
            "is_rootless": is_rootless,
            "dantian_shattered": dantian_shattered,
            "dantian_fork": dantian_fork_json,
            "soul": soul_json,
            "xinmo": xinmo_json,
            "tribulation": trib_phase8_json,
            "hp": hp_cur,
            "max_hp": hp_max,
            "aura_stance": aura_stance_json,
            "custom_arts_forge": custom_arts_forge_json,
        })
        .to_string()
    }

    /// Execute an action from the Cultivation & 14-Meridian Studio.
    pub fn cultivation_studio_action(&mut self, act: &str, arg_str: &str, arg_i: i32) -> String {
        let res: Result<String, String> = (|| {
            match act {
                "meditate_chunk" => {
                    let turns = arg_i.clamp(1, 2500) as u32;
                    let msg = self.game.sim.meditate_chunk(turns)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "cultivate_body_chunk" => {
                    let turns = arg_i.clamp(1, 2500) as u32;
                    let msg = self.game.sim.cultivate_body_chunk(turns)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "cultivate_soul_chunk" => {
                    let turns = arg_i.clamp(1, 2500) as u32;
                    let msg = self.game.sim.cultivate_soul_chunk(turns)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "breakthrough" => {
                    self.game.sim.submit(Action::Breakthrough);
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    Ok("Attempted realm breakthrough!".to_string())
                }
                "use_manual" => {
                    let sid: u64 = arg_str.parse().map_err(|_| "Invalid manual id.")?;
                    let e = find_entity_by_sid(self, sid).ok_or("Manual not found.")?;
                    let dname = self
                        .game
                        .sim
                        .item_view(e)
                        .map_or_else(|| "scripture".to_string(), |v| v.display_name);
                    self.game.sim.submit(Action::Use(e));
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    Ok(format!("Studied {dname}."))
                }
                "ascension_act" => {
                    let mapped = match arg_str {
                        "FeastBeastMeat" => AscensionPathAction::FeastBeastMeat,
                        "BoilingYaoBloodBath" => AscensionPathAction::BoilingYaoBloodBath,
                        "ToggleWeightedShackles" => AscensionPathAction::ToggleWeightedShackles,
                        "LavaCrucible" => AscensionPathAction::TemperInHazard(CrucibleHazard::LavaCrucible),
                        "GlacierAbyss" => AscensionPathAction::TemperInHazard(CrucibleHazard::GlacierAbyss),
                        "TitanGravity" => AscensionPathAction::TemperInHazard(CrucibleHazard::TitanGravity),
                        "BreakthroughBodyRealm" => AscensionPathAction::BreakthroughBodyRealm,
                        "ShatterRootlessCeiling" => AscensionPathAction::ShatterRootlessCeiling,
                        "EmbraceShatteredDantianTiXiu" => AscensionPathAction::EmbraceShatteredDantianTiXiu,
                        "PatronMiracleDantianRestore" => AscensionPathAction::PatronMiracleDantianRestore,
                        "PunchAscensionThunder" => AscensionPathAction::PunchAscensionThunder,
                        "RefineSoulSense" => AscensionPathAction::RefineSoulSense,
                        "BreakthroughSoulTier" => AscensionPathAction::BreakthroughSoulTier,
                        "AstralNightProjection" => AscensionPathAction::AstralNightProjection,
                        "CastIllusionDomain" => AscensionPathAction::CastIllusionDomain,
                        "FormTelekineticBladeArray" => AscensionPathAction::FormTelekineticBladeArray,
                        "WhisperHostFlaw" => AscensionPathAction::WhisperHostFlaw,
                        "EnterMindSea" => AscensionPathAction::EnterMindSea,
                        "ConquerOrExitMindSea" => AscensionPathAction::ConquerOrExitMindSea,
                        "MaintainMasquerade" => AscensionPathAction::MaintainMasquerade,
                        "PlantDemonSeed" => AscensionPathAction::PlantDemonSeed,
                        "BodyHopDemonSeed" => AscensionPathAction::BodyHopDemonSeed,
                        "ContinueAsHeartDemon" => AscensionPathAction::ContinueAsHeartDemon,
                        _ => return Err(format!("Unknown ascension action '{arg_str}'.")),
                    };
                    let msg = self.game.sim.ascension_path_action(mapped)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "open_custom_arts" => {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenCustomArtMenu);
                    finalize_open_menu(&self.game, &mut self.ui);
                    Ok(String::new())
                }
                "create_custom_art" => {
                    use sim_core::content::Element;
                    use sim_core::dao_creation::{CustomArtKind, CustomArtSpec};
                    let mut parts = arg_str.splitn(4, '|');
                    let kind_s = parts.next().unwrap_or("");
                    let dao_s = parts.next().unwrap_or("");
                    let elem_s = parts.next().unwrap_or("");
                    let name_s = parts.next().unwrap_or("");
                    let kind = match kind_s {
                        "martial_strike" => CustomArtKind::MartialStrike,
                        "qi_bolt" => CustomArtKind::QiBolt,
                        "footwork_leap" => CustomArtKind::FootworkLeap,
                        "guard_heal" => CustomArtKind::GuardHeal,
                        "cultivation_method" => CustomArtKind::CultivationMethod,
                        _ => return Err(format!("Unknown art form '{kind_s}'.")),
                    };
                    if !self.game.sim.content().daos.contains_key(dao_s) {
                        return Err(format!("Unknown Dao path '{dao_s}'."));
                    }
                    let element = match elem_s {
                        "" | "auto" => None,
                        "wood" => Some(Element::Wood),
                        "fire" => Some(Element::Fire),
                        "earth" => Some(Element::Earth),
                        "metal" => Some(Element::Metal),
                        "water" => Some(Element::Water),
                        _ => return Err(format!("Unknown element '{elem_s}'.")),
                    };
                    let msg = self.game.sim.create_custom_art(CustomArtSpec {
                        name: name_s.trim().to_string(),
                        kind,
                        dao: dao_s.to_string(),
                        element,
                    })?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "revise_custom_art" => {
                    let msg = self.game.sim.revise_custom_art(arg_str)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "transcribe_custom_art" => {
                    self.game.sim.transcribe_art_manual(arg_str)?;
                    self.game.revision += 1;
                    Ok("Inscribed Jade Slip created in your bag.".to_string())
                }
                "adopt_custom_method" => {
                    let msg = self.game.sim.adopt_custom_method(arg_str)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "use_dantian_item" => {
                    let sid: u64 = arg_str.parse().map_err(|_| "Invalid item id.")?;
                    if sid == 0 {
                        return Err("You do not carry that reconstruction elixir or stolen core yet.".to_string());
                    }
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found in inventory.")?;
                    let dname = self
                        .game
                        .sim
                        .item_view(e)
                        .map_or_else(|| "elixir".to_string(), |v| v.display_name);
                    self.game.sim.submit(Action::Use(e));
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    Ok(format!("Used {dname} to reconstruct your shattered lower dantian!"))
                }
                "phase8_act" => {
                    use sim_core::crucible_soul_depth::Phase8CultivationAction as P8;
                    let mapped = match arg_str {
                        "LavaCrucible" => P8::StudioTemperPhysicalCrucible(CrucibleHazard::LavaCrucible),
                        "GlacierAbyss" => P8::StudioTemperPhysicalCrucible(CrucibleHazard::GlacierAbyss),
                        "TitanGravity" => P8::StudioTemperPhysicalCrucible(CrucibleHazard::TitanGravity),
                        "ToggleBloodFurnaceOverdrive" => P8::ToggleBloodFurnaceOverdrive,
                        "TotemNone" => P8::ImprintYaoTotem(sim_core::ascension_paths::YaoDharmaTotem::None),
                        "TotemDragonElephant" => P8::ImprintYaoTotem(sim_core::ascension_paths::YaoDharmaTotem::DragonElephant),
                        "TotemVajraApe" => P8::ImprintYaoTotem(sim_core::ascension_paths::YaoDharmaTotem::VajraApe),
                        "TotemWhiteTiger" => P8::ImprintYaoTotem(sim_core::ascension_paths::YaoDharmaTotem::WhiteTiger),
                        "TotemBasaltTortoise" => P8::ImprintYaoTotem(sim_core::ascension_paths::YaoDharmaTotem::BasaltTortoise),
                        "RegrowSeveredLimb" => P8::RegrowSeveredLimb,
                        "BeginSevering" => P8::BeginSoulSeveringTrial(arg_i.clamp(1, 3) as u8),
                        "ResolveSevering1" => P8::ResolveSoulSeveringTrial { stage: 1, choice: None },
                        "ResolveSevering2Wang" => P8::ResolveSoulSeveringTrial {
                            stage: 2,
                            choice: Some(sim_core::ascension_paths::SoulSeveringChoice::RuthlessWangQing),
                        },
                        "ResolveSevering2You" => P8::ResolveSoulSeveringTrial {
                            stage: 2,
                            choice: Some(sim_core::ascension_paths::SoulSeveringChoice::PassionateYouQing),
                        },
                        "ResolveSevering3" => P8::ResolveSoulSeveringTrial { stage: 3, choice: None },
                        "ToggleFenshenOrder" => P8::ToggleFenshenOrder,
                        "BindSpiritBlade" => P8::BindSpiritBlade(arg_i.max(0) as u64),
                        "UnbindSpiritBlade" => P8::UnbindSpiritBlade(arg_i.max(0) as u64),
                        "ToggleOutOfBodyYinSoul" => P8::ToggleOutOfBodyYinSoul,
                        "SpawnMirrorLotusDecoys" => P8::SpawnMirrorLotusDecoys,
                        "SummonNineHeavensAscension" => P8::SummonNineHeavensAscension,
                        "ToggleFistShatterThunderStance" => P8::ToggleFistShatterThunderStance,
                        "StepThroughCelestialGate" => P8::StepThroughCelestialGate,
                        "DefyCelestialGateEarthBound" => P8::DefyCelestialGateEarthBound,
                        _ => return Err(format!("Unknown phase8 action '{arg_str}'.")),
                    };
                    let msg = self.game.sim.phase8_action(mapped)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "set_aura_stance" => {
                    let player = self.game.sim.player().ok_or("No active protagonist.")?;
                    let stance = sim_core::components::AuraStance::from_key(arg_str)
                        .ok_or_else(|| format!("Unknown aura stance '{arg_str}'."))?;
                    sim_core::weiya::set_aura_stance(self.game.sim.world_mut(), player, stance);
                    self.game.revision += 1;
                    Ok(format!("Aura Stance: {}, {}", stance.label(), stance.description()))
                }
                _ => Err(format!("Unknown cultivation action '{act}'.")),
            }
        })();
        self.ui.revision = self.ui.revision.saturating_add(1);
        match res {
            Ok(msg) => json!({ "ok": true, "message": msg }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }

    /// Drain queued Breakthrough/Sect Induction scene popups, toast notices, floating map labels,
    /// and Phase 5 Trade/Dialogue Studio open requests.
    pub fn drain_ui_notifications_json(&mut self) -> String {
        let (scene, toasts, floating) = self
            .game
            .sim
            .world_mut()
            .resource_mut::<ScenePopupQueue>()
            .drain_all();
        let mut open_trade = self
            .ui
            .pending_trade_open
            .take()
            .map(|(sid, tab)| json!({ "sid": sid, "tab": tab }));
        let mut open_dialogue_sid = self.ui.pending_dialogue_sid.take();
        let mut open_poi_finder = false;
        let mut open_bulletin_board: Option<String> = None;
        let mut open_vanity_mirror = false;
        if let Some(trig) = self.game.sim.drain_arrival_ui_trigger() {
            match trig {
                sim_core::poi_directory::ArrivalUiTrigger::OpenDialogue(sid) => {
                    open_dialogue_sid = Some(sid);
                }
                sim_core::poi_directory::ArrivalUiTrigger::OpenTrade(sid) => {
                    open_trade = Some(json!({ "sid": sid, "tab": "shop" }));
                }
                sim_core::poi_directory::ArrivalUiTrigger::OpenPoiFinder => {
                    open_poi_finder = true;
                }
                sim_core::poi_directory::ArrivalUiTrigger::OpenBulletinBoard(kind) => {
                    open_bulletin_board = Some(kind);
                }
                sim_core::poi_directory::ArrivalUiTrigger::OpenVanityMirror => {
                    open_vanity_mirror = true;
                }
            }
        }
        json!({
            "scene": scene,
            "toasts": toasts,
            "floating": floating,
            "open_trade": open_trade,
            "open_dialogue_sid": open_dialogue_sid,
            "open_poi_finder": open_poi_finder,
            "open_bulletin_board": open_bulletin_board,
            "open_vanity_mirror": open_vanity_mirror,
        })
        .to_string()
    }

    /// JSON snapshot of the fog-gated local POI Directory (`Backspace` / `Find`).
    pub fn poi_directory_json(&mut self) -> String {
        let entries = self.game.sim.list_known_pois();
        let dir = self.game.sim.poi_directory_state();
        let ds_rad = self.game.sim.active_divine_sense_radius();
        json!({
            "revealed": dir.current_floor_revealed,
            "divine_sense": ds_rad.unwrap_or(0),
            "zone_name": self.game.sim.zone_name(),
            "entries": entries,
        })
        .to_string()
    }

    /// Start a local POI auto-walk / dynamic pursuit action from the Finder panel.
    pub fn poi_directory_action(&mut self, action: &str, sid: u64, x: i32, y: i32) -> String {
        use sim_core::poi_directory::{PursuitArrivalAction, TravelTarget};
        use sim_core::GridPos;
        let target = match action {
            "go_talk" => TravelTarget::Entity { sid, on_arrival: PursuitArrivalAction::Talk },
            "go_trade" => {
                if sid > 0 {
                    TravelTarget::Entity { sid, on_arrival: PursuitArrivalAction::Trade }
                } else {
                    TravelTarget::Tile { pos: GridPos::new(x, y), interact_prop_sid: None, arrival: PursuitArrivalAction::Trade }
                }
            }
            "read_sign" => TravelTarget::Tile {
                pos: GridPos::new(x, y),
                interact_prop_sid: (sid > 0).then_some(sid),
                arrival: PursuitArrivalAction::ReadSignpost,
            },
            "open_board" => TravelTarget::Tile {
                pos: GridPos::new(x, y),
                interact_prop_sid: (sid > 0).then_some(sid),
                arrival: PursuitArrivalAction::OpenBoard,
            },
            "go_prop" => TravelTarget::Tile {
                pos: GridPos::new(x, y),
                interact_prop_sid: (sid > 0).then_some(sid),
                arrival: PursuitArrivalAction::None,
            },
            _ => {
                if sid > 0 {
                    // Check if sid matches a living creature vs static prop.
                    let is_creature = self
                        .game
                        .sim
                        .world()
                        .iter_entities()
                        .any(|er| er.get::<sim_core::components::StableId>().is_some_and(|s| s.0 == sid) && er.contains::<sim_core::components::CreatureKind>());
                    if is_creature {
                        TravelTarget::Entity { sid, on_arrival: PursuitArrivalAction::None }
                    } else {
                        TravelTarget::Tile { pos: GridPos::new(x, y), interact_prop_sid: Some(sid), arrival: PursuitArrivalAction::None }
                    }
                } else {
                    TravelTarget::Tile { pos: GridPos::new(x, y), interact_prop_sid: None, arrival: PursuitArrivalAction::None }
                }
            }
        };
        let res = self.game.sim.start_poi_pursuit(target);
        if self.game.sim.is_auto_running() {
            self.game.outcome = sim_core::AdvanceOutcome::AutoStepping;
        } else {
            self.game.outcome = sim_core::AdvanceOutcome::AwaitingInput;
        }
        self.game.revision += 1;
        self.ui.revision = self.ui.revision.saturating_add(1);
        match res {
            Ok(msg) => json!({ "ok": true, "message": msg }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }

    /// JSON list of Overworld waypoints for World Atlas "Chart Route".
    pub fn atlas_waypoints_json(&self) -> String {
        let pinned = self.game.sim.poi_directory_state().charted_atlas_route;
        let waypoints = self.game.sim.known_atlas_waypoints();
        json!({
            "pinned": pinned.map(|p| json!({ "x": p.x, "y": p.y })),
            "waypoints": waypoints,
        })
        .to_string()
    }

    /// Pin an Overworld waypoint on the World Atlas.
    pub fn atlas_chart_route(&mut self, x: i32, y: i32) -> String {
        let pos = sim_core::GridPos::new(x, y);
        self.game.sim.set_charted_atlas_route(Some(pos));
        self.ui.revision = self.ui.revision.saturating_add(1);
        format!("Pinned route waypoint at [{x},{y}].")
    }
}
