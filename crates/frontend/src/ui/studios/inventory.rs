//! Quickbar pruning/snapshots and Keep-Open Inventory Studio JSON & actions.

use crate::input::Frontend;
use crate::ui::menus::{execute, finalize_open_menu};
use crate::ui::MenuCommand;
use serde_json::{Value, json};
use sim_core::components::{Body, Inventory, ItemInstance, ItemKind};
use sim_core::storage_stacking::{item_locked, spatial_ring_bonus};
use sim_core::{Action, Entity};
use super::*;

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
        if let Some(curio) = inst.and_then(|i| i.curio.as_ref()) {
            if unappraised {
                map.insert("has_curio".to_string(), json!(false));
                map.insert("curio_hidden".to_string(), json!(true));
            } else {
                map.insert("has_curio".to_string(), json!(true));
                map.insert("curio_hidden".to_string(), json!(false));
                map.insert("curio_epithet".to_string(), json!(curio.epithet));
                map.insert("curio_origin".to_string(), json!(curio.origin_tag));
                map.insert("curio_power".to_string(), json!(curio.power.label()));
                map.insert(
                    "curio_drawback".to_string(),
                    json!(curio.quirk_drawback.map(|d| d.label().to_string()).unwrap_or_default()),
                );
                map.insert("curio_revealed".to_string(), json!(curio.revealed));
            }
        } else {
            map.insert("has_curio".to_string(), json!(false));
            map.insert("curio_hidden".to_string(), json!(false));
        }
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
                let def_id = item_def_id(self, c.entity);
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
                    self.game.sim.world().get::<sim_core::components::ItemInstance>(c.entity),
                    &def_id,
                )
                .join(",");
                let is_equipped = self
                    .game
                    .sim
                    .world()
                    .get::<Body>(player)
                    .is_some_and(|b| b.equipped().any(|eq| eq == c.entity));
                json!({
                    "sid": c.stable_id,
                    "name": c.name,
                    "kind": c.kind,
                    "weight_mult": c.weight_mult,
                    "item_count": c.item_count,
                    "saved_weight": (c.saved_weight * 10.0).round() / 10.0,
                    "sprite": sprite,
                    "sprite_tags": sprite_tags,
                    "is_equipped": is_equipped,
                })
            })
            .collect();

        let (player_copper, player_low_stones) = self
            .game
            .sim
            .wallet(player)
            .map_or((0u64, 0u32), |w| (w.copper, w.low_stones));

        let nearby_chests: Vec<Value> = self
            .game
            .sim
            .nearby_openable_storage()
            .into_iter()
            .map(|(sid, name, sprite, item_count, trap_armed)| {
                json!({
                    "sid": sid,
                    "name": name,
                    "sprite": sprite,
                    "item_count": item_count,
                    "trap_armed": trap_armed,
                })
            })
            .collect();

        let active_chest_val: Value = if let Some(csid) = self.ui.active_storage_chest_sid {
            if let Some(view) = self.game.sim.world_storage_view(csid) {
                let mut c_items: Vec<Value> = Vec::with_capacity(view.items.len());
                for st in view.items {
                    let def_id = item_def_id(self, st.representative.entity);
                    let bucket = item_category_bucket(st.representative.category, st.is_container, &def_id);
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
                        "is_container": st.is_container,
                        "gear_delta": gear_delta,
                        "sprite": sprite,
                        "sprite_tags": sprite_tags,
                        "palette_index": st.representative.palette_index,
                        "armor": st.representative.armor,
                        "quality": st.representative.quality.clone().unwrap_or_default(),
                    });
                    let extra = self.item_inspect_fields(
                        st.representative.entity,
                        &st.representative,
                        st.unappraised,
                        Some(player),
                    );
                    if let Some(obj) = v.as_object_mut() {
                        obj.extend(extra);
                    }
                    c_items.push(v);
                }
                let is_stolen_risk = view.owner_faction.is_some();
                json!({
                    "sid": view.stable_id,
                    "def_id": view.def_id,
                    "name": view.name,
                    "sprite": view.sprite,
                    "material": view.material_id.unwrap_or_default(),
                    "owner_faction": view.owner_faction.unwrap_or_default(),
                    "is_stolen_risk": is_stolen_risk,
                    "copper": view.copper,
                    "low_stones": view.low_stones,
                    "total_items": view.total_items,
                    "total_weight": (view.total_weight * 10.0).round() / 10.0,
                    "items": c_items,
                })
            } else {
                self.ui.active_storage_chest_sid = None;
                Value::Null
            }
        } else {
            Value::Null
        };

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

        let ac_rules = self.game.sim.auto_collect_rules();
        let auto_collect_val = json!({
            "skip_crude_gear": ac_rules.min_quality.is_some(),
            "always_curios": ac_rules.always_collect_curios,
            "auto_bag_pickup": ac_rules.auto_bag_on_pickup,
            "min_value_per_weight": ac_rules.min_value_per_weight,
            "value_preset": if ac_rules.min_value_per_weight >= 10.0 {
                "high"
            } else if ac_rules.min_value_per_weight >= 2.0 {
                "balanced"
            } else {
                "all"
            },
        });

        json!({
            "ok": true,
            "weight": (inv.weight * 10.0).round() / 10.0,
            "capacity": (inv.capacity * 10.0).round() / 10.0,
            "spatial_ring_bonus": (ring_bonus * 10.0).round() / 10.0,
            "armor": inv.armor,
            "pouch": pouch,
            "player_copper": player_copper,
            "player_low_stones": player_low_stones,
            "containers": container_vals,
            "nearby_chests": nearby_chests,
            "active_chest": active_chest_val,
            "quickbar": quickbar,
            "equipped": equipped,
            "items": item_vals,
            "active_sets": active_sets_val,
            "gear_summary": gear_summary_val,
            "auto_collect": auto_collect_val,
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
                "set_auto_collect" => {
                    let mut rules = self.game.sim.auto_collect_rules().clone();
                    let label = match arg {
                        "skip_crude_gear" => {
                            if rules.min_quality.is_some() {
                                rules.min_quality = None;
                                "Auto-Loot: collecting all gear qualities.".to_string()
                            } else {
                                rules.min_quality = Some("fine".to_string());
                                "Auto-Loot: skipping Crude & Common gear.".to_string()
                            }
                        }
                        "always_curios" => {
                            rules.always_collect_curios = !rules.always_collect_curios;
                            format!(
                                "Auto-Loot: always grab [CURIO] relics = {}.",
                                if rules.always_collect_curios { "ON" } else { "OFF" }
                            )
                        }
                        "auto_bag_pickup" => {
                            rules.auto_bag_on_pickup = !rules.auto_bag_on_pickup;
                            format!(
                                "Auto-Loot: auto-bag on pickup = {}.",
                                if rules.auto_bag_on_pickup { "ON" } else { "OFF" }
                            )
                        }
                        "val_all" => {
                            rules.min_value_per_weight = 0.0;
                            "Auto-Loot value filter: All items.".to_string()
                        }
                        "val_balanced" => {
                            rules.min_value_per_weight = 2.0;
                            "Auto-Loot value filter: Balanced (2+ c/wt).".to_string()
                        }
                        "val_high" => {
                            rules.min_value_per_weight = 10.0;
                            "Auto-Loot value filter: High Value (10+ c/wt).".to_string()
                        }
                        other => return Err(format!("Unknown auto-loot filter '{other}'.")),
                    };
                    self.game.sim.set_auto_collect_rules(rules);
                    self.game.revision += 1;
                    Ok(label)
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
                "move_container_one" | "move_container_stack" => {
                    let whole_stack = act == "move_container_stack";
                    let target_opt = if arg.is_empty() || arg == "0" {
                        None
                    } else {
                        Some(arg.parse::<u64>().map_err(|_| "Invalid container id.")?)
                    };
                    let msg = self.game.sim.move_stack_to_container(sid, target_opt, whole_stack)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "open_chest" => {
                    let msg = self
                        .game
                        .sim
                        .furniture_action(sid, sim_core::furniture::FurnitureAction::InspectStorage)?;
                    self.ui.active_storage_chest_sid = Some(sid);
                    self.game.revision += 1;
                    Ok(msg)
                }
                "close_chest" => {
                    self.ui.active_storage_chest_sid = None;
                    Ok(String::new())
                }
                "chest_deposit_one" | "chest_deposit_stack" => {
                    let whole_stack = act == "chest_deposit_stack";
                    let chest_sid = arg.parse::<u64>().map_err(|_| "Invalid chest id.")?;
                    let msg = self.game.sim.deposit_to_world_storage(chest_sid, sid, whole_stack)?;
                    self.game.revision += 1;
                    self.prune_depleted_quickbar();
                    Ok(msg)
                }
                "chest_withdraw_one" | "chest_withdraw_stack" => {
                    let whole_stack = act == "chest_withdraw_stack";
                    let (chest_s, dest_s) = arg.split_once(':').unwrap_or((arg, ""));
                    let chest_sid = chest_s.parse::<u64>().map_err(|_| "Invalid chest id.")?;
                    let dest_opt = if dest_s.is_empty() || dest_s == "0" {
                        None
                    } else {
                        Some(dest_s.parse::<u64>().map_err(|_| "Invalid target container id.")?)
                    };
                    let msg = self
                        .game
                        .sim
                        .withdraw_from_world_storage(chest_sid, sid, whole_stack, dest_opt)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "chest_deposit_matching" => {
                    let msg = self.game.sim.deposit_matching_to_world_storage(sid)?;
                    self.game.revision += 1;
                    self.prune_depleted_quickbar();
                    Ok(msg)
                }
                "chest_take_all" => {
                    let dest_opt = if arg.is_empty() || arg == "0" {
                        None
                    } else {
                        Some(arg.parse::<u64>().map_err(|_| "Invalid target container id.")?)
                    };
                    let msg = self.game.sim.take_all_from_world_storage(sid, dest_opt)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "chest_coin" => {
                    let p_copper = self.game.sim.wallet(player).map_or(0u64, |w| w.copper);
                    let p_stones = self.game.sim.wallet(player).map_or(0u32, |w| w.low_stones);
                    let (c_copper, c_stones) = self
                        .game
                        .sim
                        .world_storage_view(sid)
                        .map_or((0u64, 0u32), |v| (v.copper, v.low_stones));
                    let (c_delta, s_delta) = match arg {
                        "dep_10c" => (10u64.min(p_copper) as i64, 0),
                        "dep_all_c" => (p_copper.min(i64::MAX as u64) as i64, 0),
                        "wdr_10c" => (-(10u64.min(c_copper) as i64), 0),
                        "wdr_all_c" => (-(c_copper.min(i64::MAX as u64) as i64), 0),
                        "dep_1s" => (0, 1u32.min(p_stones) as i32),
                        "dep_all_s" => (0, p_stones.min(i32::MAX as u32) as i32),
                        "wdr_1s" => (0, -(1u32.min(c_stones) as i32)),
                        "wdr_all_s" => (0, -(c_stones.min(i32::MAX as u32) as i32)),
                        "take_all_coin" => (
                            -(c_copper.min(i64::MAX as u64) as i64),
                            -(c_stones.min(i32::MAX as u32) as i32),
                        ),
                        other => return Err(format!("Unknown chest coin action '{other}'.")),
                    };
                    let msg = self.game.sim.transfer_world_storage_coin(sid, c_delta, s_delta)?;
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
                "mark_split" => {
                    if self.game.sim.tutorial_ui_milestone("split_storage") {
                        self.game.revision += 1;
                    }
                    Ok("Split Storage opened.".to_string())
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
        sim_core::tutorial::tick_tutorial(self.game.sim.world_mut());
        self.ui.revision = self.ui.revision.saturating_add(1);
        match result {
            Ok(msg) => json!({ "ok": true, "message": msg }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }
}
