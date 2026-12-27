//! Split-pane Crafting & Refinement Studio JSON & actions.

use crate::input::Frontend;
use serde_json::{Value, json};
use sim_core::components::{Cultivation, Health, Inventory, ItemInstance, ItemKind, StableId};
use sim_core::content::ItemCategory;
use sim_core::crafts::{
    SPIRIT_COMMUNE_COOLDOWN_TICKS, count_craft_material, count_inventory_item,
    eligible_nearby_craft_chests, find_crafting_station, format_enchantment_summary,
    has_nearby_forge_station, sorted_enchantments, sorted_recipes,
};
use sim_core::storage_stacking::item_locked;
use sim_core::Action;
use std::collections::BTreeSet;
use super::*;

impl Frontend {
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
                let (pack_have, chest_have) = count_craft_material(self.game.sim.world(), player, &inp.item);
                let have = pack_have.saturating_add(chest_have);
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
                    "pack_have": pack_have,
                    "chest_have": chest_have,
                    "need": inp.count,
                    "ok": ok,
                    "sprite": inp_sprite,
                }));
            }
            let ready = blocked_reason.is_empty() && max_batch >= 1;

            // Gather distinct unlocked material choices for Stage-2 inheritance previews (pack + eligible nearby chests).
            let mut mat_choices = Vec::new();
            if r.inherit_material {
                let mut seen = BTreeSet::new();
                let input_ids: BTreeSet<&str> = r.inputs.iter().map(|i| i.item.as_str()).collect();
                let mut scan_items = inv_items.clone();
                for ce in eligible_nearby_craft_chests(self.game.sim.world(), player) {
                    if let Some(cinv) = self.game.sim.world().get::<Inventory>(ce) {
                        scan_items.extend(cinv.items.iter().copied());
                    }
                }
                for ie in &scan_items {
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
                "pinned": self.ui.pinned_recipes.contains(&r.id),
                "ingredients": ing_vals,
                "material_choices": mat_choices,
            }));
        }
        // Sort pinned favorite recipes cleanly to the front while preserving order.
        recipes_json.sort_by_key(|v| !v.get("pinned").and_then(|x| x.as_bool()).unwrap_or(false));

        // Full Treasure Forge gear list (all Weapon/Armor/Trinket/Tool, including +9).
        let player_sid = self
            .game
            .sim
            .world()
            .get::<StableId>(player)
            .map_or(0, |s| s.0);
        let now_ticks = self
            .game
            .sim
            .world()
            .resource::<sim_core::systems::GameTime>()
            .ticks;
        let has_forge_station = has_nearby_forge_station(self.game.sim.world_mut(), player);
        let mut refine_catalysts = 0u32;
        for cid in ["spirit_stone", "spirit_iron_ore", "mid_spirit_stone"] {
            let (p, c) = count_craft_material(self.game.sim.world(), player, cid);
            refine_catalysts = refine_catalysts.saturating_add(p.saturating_add(c));
        }

        let mut upgradable = Vec::new();
        let build_gear_entry = |sim: &sim_core::Simulation, it: &sim_core::inventory_view::ItemView, equipped: bool, slot_name: &str| -> Value {
            let world = sim.world();
            let e = it.entity;
            let inst = world.get::<ItemInstance>(e);
            let def = sim_core::items::item_def(world, e);
            let def_id = def.map_or("", |d| d.id.as_str());
            let sprite = def.and_then(|d| d.sprite.as_deref()).unwrap_or(def_id);
            let grade_name = inst
                .and_then(|i| reg.grades.get(&i.grade).map(|g| g.name.clone()))
                .unwrap_or_else(|| "Mortal".to_string());
            let quality_name = inst
                .and_then(|i| reg.qualities.get(&i.quality).map(|q| q.name.clone()))
                .unwrap_or_else(|| "Common".to_string());
            let mat_def = inst
                .and_then(|i| i.material_id.as_deref())
                .and_then(|mid| reg.materials.get(mid));
            let material_name = mat_def.map_or_else(String::new, |m| m.name.clone());
            let material_element = mat_def
                .and_then(|m| m.element)
                .map_or_else(String::new, |el| format!("{el:?}"));
            let elemental_harmony = inst
                .and_then(|i| sim_core::gear::item_elemental_harmony(&reg, i))
                .unwrap_or_default();
            let damage_str = it
                .damage
                .map_or_else(String::new, |d| format!("{}-{}", d.min, d.max));
            let res_pct = sim_core::gear::item_resonance_pct(world, e, Some(player));
            let passive_summary = sim_core::gear::item_passive_summary(world, e, Some(player));
            let locked = item_locked(world, e);
            let mut ench_list = Vec::new();
            let mut sock_list = Vec::new();
            let mut bound_to_player = false;
            let mut bound_to_other = false;
            let mut can_awaken_spirit = false;
            let mut spirit_val = Value::Null;
            if let Some(i) = inst {
                for (si, eid) in i.enchantments.iter().enumerate() {
                    if let Some(ed) = reg.enchantments.get(eid) {
                        ench_list.push(json!({
                            "slot_idx": si,
                            "id": ed.id,
                            "name": ed.name,
                            "element": ed.element.map_or_else(String::new, |el| format!("{el:?}")),
                            "summary": format_enchantment_summary(ed),
                        }));
                    }
                }
                for (si, gid) in i.sockets.iter().enumerate() {
                    let gd = reg.items.get(gid);
                    let mut sparts = Vec::new();
                    if let Some(d) = gd {
                        if d.socket_bonus_damage != 0 { sparts.push(format!("{:+} dmg", d.socket_bonus_damage)); }
                        if d.socket_bonus_armor != 0 { sparts.push(format!("{:+} arm", d.socket_bonus_armor)); }
                        if d.socket_resonance_pct != 0 { sparts.push(format!("{:+}% Res", d.socket_resonance_pct)); }
                    }
                    sock_list.push(json!({
                        "slot_idx": si,
                        "id": gid,
                        "name": gd.map_or(gid.as_str(), |d| d.name.as_str()),
                        "sprite": gd.and_then(|d| d.sprite.as_deref()).unwrap_or(gid.as_str()),
                        "summary": sparts.join(", "),
                    }));
                }
                bound_to_player = i.bound_to == Some(player_sid) && player_sid > 0;
                bound_to_other = i.bound_to.is_some() && !bound_to_player;
                can_awaken_spirit = i.grade != "mortal" || i.refinement >= 4;
                if let Some(sp_sid) = i.spirit_id {
                    let sp_name = world
                        .resource::<sim_core::social::SocialGraph>()
                        .names
                        .get(&sp_sid)
                        .cloned()
                        .unwrap_or_else(|| "Artifact Spirit".to_string());
                    let op = sim_core::gear::artifact_spirit_opinion(world, sp_sid, player);
                    let tier = sim_core::gear::artifact_spirit_tier(op);
                    let cd_left = i.last_spirit_commune_tick.map_or(0, |prev| {
                        SPIRIT_COMMUNE_COOLDOWN_TICKS.saturating_sub(now_ticks.saturating_sub(prev))
                    });
                    spirit_val = json!({
                        "name": sp_name,
                        "opinion": op,
                        "tier_label": tier.label,
                        "res_mult_pct": tier.res_mult_pct,
                        "flat_bonus": tier.flat_bonus,
                        "crit_chance": tier.crit_chance,
                        "qi_on_hit": tier.qi_on_hit,
                        "next_opinion": tier.next_opinion,
                        "cooldown_left": cd_left,
                    });
                }
            }
            json!({
                "sid": it.id.0,
                "def_id": def_id,
                "sprite": sprite,
                "sprite_tags": "",
                "display_name": it.display_name,
                "equipped": equipped,
                "slot_name": slot_name,
                "grade_name": grade_name,
                "quality_name": quality_name,
                "refinement": it.refinement,
                "can_refine": it.refinement < 9,
                "locked": locked,
                "damage_str": damage_str,
                "armor": it.armor,
                "resonance_pct": res_pct,
                "passive_summary": passive_summary,
                "material_name": material_name,
                "material_element": material_element,
                "elemental_harmony": elemental_harmony,
                "enchantments": ench_list,
                "sockets": sock_list,
                "bound_to_player": bound_to_player,
                "bound_to_other": bound_to_other,
                "can_awaken_spirit": can_awaken_spirit,
                "spirit": spirit_val,
            })
        };
        if let Some(inv) = self.game.sim.inventory(player) {
            for slot in &inv.equipped {
                if let Some(it) = &slot.item
                    && matches!(it.category, ItemCategory::Weapon | ItemCategory::Armor | ItemCategory::Trinket | ItemCategory::Tool)
                {
                    upgradable.push(build_gear_entry(&self.game.sim, it, true, &slot.part_name));
                }
            }
            for it in &inv.carried {
                if matches!(it.category, ItemCategory::Weapon | ItemCategory::Armor | ItemCategory::Trinket | ItemCategory::Tool)
                {
                    upgradable.push(build_gear_entry(&self.game.sim, it, false, "Bag"));
                }
            }
        }

        // Full Enchantments catalog with live pack+pouch+chest catalyst counts.
        let enchantments_catalog: Vec<Value> = sorted_enchantments(&reg)
            .into_iter()
            .enumerate()
            .map(|(i, e)| {
                let (pack, chest) = count_craft_material(self.game.sim.world(), player, &e.catalyst);
                let have = pack.saturating_add(chest);
                let cdef = reg.items.get(&e.catalyst);
                json!({
                    "index": i,
                    "id": e.id,
                    "name": e.name,
                    "description": e.description,
                    "element": e.element.map_or_else(String::new, |el| format!("{el:?}")),
                    "catalyst_id": e.catalyst,
                    "catalyst_name": cdef.map_or(e.catalyst.as_str(), |d| d.name.as_str()),
                    "catalyst_sprite": cdef.and_then(|d| d.sprite.as_deref()).unwrap_or(e.catalyst.as_str()),
                    "have": have,
                    "chest_have": chest,
                    "summary": format_enchantment_summary(e),
                    "resonance_pct": e.resonance_pct,
                    "ready": have >= 1,
                })
            })
            .collect();

        // Owned socketable spirit stones & beast cores across bag, pouch, and nearby chests.
        let mut gem_rows: Vec<(i32, i32, Value)> = Vec::new();
        for def in reg.items.values() {
            if def.socket_bonus_damage <= 0 && def.socket_bonus_armor <= 0 && def.socket_resonance_pct <= 0 {
                continue;
            }
            let (pack, chest) = count_craft_material(self.game.sim.world(), player, &def.id);
            let have = pack.saturating_add(chest);
            if have == 0 {
                continue;
            }
            let mut sparts = Vec::new();
            if def.socket_bonus_damage != 0 { sparts.push(format!("{:+} dmg", def.socket_bonus_damage)); }
            if def.socket_bonus_armor != 0 { sparts.push(format!("{:+} arm", def.socket_bonus_armor)); }
            if def.socket_resonance_pct != 0 { sparts.push(format!("{:+}% Res", def.socket_resonance_pct)); }
            gem_rows.push((
                def.socket_resonance_pct,
                def.socket_bonus_damage + def.socket_bonus_armor,
                json!({
                    "item_id": def.id,
                    "name": def.name,
                    "sprite": def.sprite.as_deref().unwrap_or(def.id.as_str()),
                    "have": have,
                    "chest_have": chest,
                    "bonus_damage": def.socket_bonus_damage,
                    "bonus_armor": def.socket_bonus_armor,
                    "resonance_pct": def.socket_resonance_pct,
                    "summary": sparts.join(", "),
                }),
            ));
        }
        gem_rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        let socket_gems_catalog: Vec<Value> = gem_rows.into_iter().map(|(_, _, v)| v).collect();

        json!({
            "ok": true,
            "workstations": workstations,
            "recipes": recipes_json,
            "upgradable": upgradable,
            "enchantments_catalog": enchantments_catalog,
            "socket_gems_catalog": socket_gems_catalog,
            "has_forge_station": has_forge_station,
            "refine_catalysts": refine_catalysts,
            "spirit_stones": count_inventory_item(self.game.sim.world(), player, "spirit_stone"),
            "last_recipe": self.ui.last_craft_recipe,
            "last_material": self.ui.last_craft_material,
            "pinned_recipes": self.ui.pinned_recipes.iter().cloned().collect::<Vec<_>>(),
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
                    let cur_ref = self
                        .game
                        .sim
                        .world()
                        .get::<ItemInstance>(e)
                        .ok_or("That item cannot be refined.")?
                        .refinement;
                    if cur_ref >= 9 {
                        return Err("That treasure is already refined to +9.".to_string());
                    }
                    let mut have_cat = 0u32;
                    for cid in ["spirit_stone", "spirit_iron_ore", "mid_spirit_stone"] {
                        let (p, c) = count_craft_material(self.game.sim.world(), player, cid);
                        have_cat = have_cat.saturating_add(p.saturating_add(c));
                    }
                    if have_cat == 0 {
                        return Err("Need a low/mid spirit stone or spirit-iron ore to refine.".to_string());
                    }
                    self.game.sim.submit(Action::RefineItem(e));
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    let new_ref = self
                        .game
                        .sim
                        .world()
                        .get::<ItemInstance>(e)
                        .map_or(cur_ref, |i| i.refinement);
                    let name = self
                        .game
                        .sim
                        .item_view(e)
                        .map_or_else(|| "item".to_string(), |v| v.display_name);
                    if new_ref > cur_ref {
                        Ok(format!("Refined to +{new_ref}: {name}"))
                    } else {
                        Err(format!("Could not refine {name}."))
                    }
                }
                "inscribe" => {
                    let sid: u64 = target.parse().map_err(|_| "Invalid gear id.")?;
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found.")?;
                    let reg = self.game.sim.content().clone();
                    let encs = sorted_enchantments(&reg);
                    let (enc_idx, enc_def) = if !material_id.is_empty() {
                        encs.iter()
                            .enumerate()
                            .find(|(_, d)| d.id == material_id)
                            .map(|(i, d)| (i as u16, (*d).clone()))
                            .ok_or("Unknown inscription.")?
                    } else {
                        let i = batch.max(0) as usize;
                        let d = encs.get(i).copied().cloned().ok_or("Unknown inscription.")?;
                        (i as u16, d)
                    };
                    let inst = self
                        .game
                        .sim
                        .world()
                        .get::<ItemInstance>(e)
                        .ok_or("Cannot inscribe that item.")?;
                    if inst.enchantments.contains(&enc_def.id) {
                        return Err(format!("It already bears the {}.", enc_def.name));
                    }
                    if inst.enchantments.len() >= 2 {
                        return Err("An item can hold at most two inscriptions.".to_string());
                    }
                    let (p, c) = count_craft_material(self.game.sim.world(), player, &enc_def.catalyst);
                    if p.saturating_add(c) == 0 {
                        let cname = reg
                            .items
                            .get(&enc_def.catalyst)
                            .map_or(enc_def.catalyst.as_str(), |d| d.name.as_str());
                        return Err(format!("Inscribing {} requires a {cname}.", enc_def.name));
                    }
                    self.game.sim.submit(Action::InscribeItem(e, enc_idx));
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    let item_name = self
                        .game
                        .sim
                        .item_view(e)
                        .map_or_else(|| "item".to_string(), |v| v.display_name);
                    Ok(format!("Inscribed {} onto {item_name}!", enc_def.name))
                }
                "erase_inscription" => {
                    let sid: u64 = target.parse().map_err(|_| "Invalid gear id.")?;
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found.")?;
                    let msg = self.game.sim.erase_inscription(e, batch.max(0) as usize)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "socket_gem" => {
                    let sid: u64 = target.parse().map_err(|_| "Invalid gear id.")?;
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found.")?;
                    let msg = self.game.sim.socket_item_by_kind(e, material_id)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "unsocket_gem" => {
                    let sid: u64 = target.parse().map_err(|_| "Invalid gear id.")?;
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found.")?;
                    let msg = self.game.sim.unsocket_gem(e, batch.max(0) as usize)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "blood_bind" => {
                    let sid: u64 = target.parse().map_err(|_| "Invalid gear id.")?;
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found.")?;
                    let player_sid = self.game.sim.world().get::<StableId>(player).map_or(0, |s| s.0);
                    let hp = self.game.sim.world().get::<Health>(player).map_or(0, |h| h.current);
                    if hp <= 4 {
                        return Err("You are too weak to spare 4 HP for blood-refinement.".to_string());
                    }
                    let (already_bound, can_awaken, had_spirit) = {
                        let inst = self
                            .game
                            .sim
                            .world()
                            .get::<ItemInstance>(e)
                            .ok_or("That item cannot be blood-refined.")?;
                        (inst.bound_to == Some(player_sid) && player_sid > 0, inst.grade != "mortal" || inst.refinement >= 4, inst.spirit_id)
                    };
                    if already_bound && had_spirit.is_some() {
                        return Err("This treasure is already blood-bound with its awakened spirit.".to_string());
                    }
                    if already_bound && !can_awaken {
                        return Err("Already blood-bound. Refine to +4+ to awaken an Artifact Spirit.".to_string());
                    }
                    self.game.sim.submit(Action::BloodBind(e));
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    let item_name = self
                        .game
                        .sim
                        .item_view(e)
                        .map_or_else(|| "item".to_string(), |v| v.display_name);
                    let sp_id = self
                        .game
                        .sim
                        .world()
                        .get::<ItemInstance>(e)
                        .and_then(|i| i.spirit_id);
                    if let Some(sp) = sp_id {
                        let sp_name = self
                            .game
                            .sim
                            .world()
                            .resource::<sim_core::social::SocialGraph>()
                            .names
                            .get(&sp)
                            .cloned()
                            .unwrap_or_else(|| "Artifact Spirit".to_string());
                        Ok(format!("Awakened Artifact Spirit {sp_name}!"))
                    } else {
                        Ok(format!("Blood-bound {item_name} (+15% Resonance)!"))
                    }
                }
                "commune_spirit" => {
                    let sid: u64 = target.parse().map_err(|_| "Invalid gear id.")?;
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found.")?;
                    let (sp_sid, last_tick) = {
                        let inst = self
                            .game
                            .sim
                            .world()
                            .get::<ItemInstance>(e)
                            .ok_or("No artifact spirit found.")?;
                        (
                            inst.spirit_id.ok_or("No awakened Artifact Spirit on this item yet.")?,
                            inst.last_spirit_commune_tick,
                        )
                    };
                    let now_ticks = self
                        .game
                        .sim
                        .world()
                        .resource::<sim_core::systems::GameTime>()
                        .ticks;
                    let sp_name = self
                        .game
                        .sim
                        .world()
                        .resource::<sim_core::social::SocialGraph>()
                        .names
                        .get(&sp_sid)
                        .cloned()
                        .unwrap_or_else(|| "Artifact Spirit".to_string());
                    if let Some(prev) = last_tick
                        && now_ticks.saturating_sub(prev) < SPIRIT_COMMUNE_COOLDOWN_TICKS
                    {
                        let left = SPIRIT_COMMUNE_COOLDOWN_TICKS - now_ticks.saturating_sub(prev);
                        return Err(format!("{sp_name} is resting ({left} turns left)."));
                    }
                    self.game.sim.submit(Action::CommuneSpirit(e));
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    let op = sim_core::gear::artifact_spirit_opinion(self.game.sim.world(), sp_sid, player);
                    let tier = sim_core::gear::artifact_spirit_tier(op);
                    Ok(format!("Communed with {sp_name} ({}, Opinion {op}/100)!", tier.label))
                }
                "salvage_junk" => {
                    let msg = self.game.sim.salvage_unlocked_junk()?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "toggle_pin_recipe" => {
                    if target.is_empty() {
                        return Err("Select a recipe first.".to_string());
                    }
                    let pinned = if self.ui.pinned_recipes.contains(target) {
                        self.ui.pinned_recipes.remove(target);
                        false
                    } else {
                        self.ui.pinned_recipes.insert(target.to_string());
                        true
                    };
                    Ok(if pinned {
                        "Pinned recipe to top of Crafting list.".to_string()
                    } else {
                        "Unpinned recipe.".to_string()
                    })
                }
                "repeat_last_craft" => {
                    let last = self.ui.last_craft_recipe.clone();
                    let lmat = self.ui.last_craft_material.clone();
                    if last.is_empty() {
                        return Err("No recent recipe to repeat yet.".to_string());
                    }
                    let out = self.crafting_studio_action("craft", &last, batch.clamp(1, 20), &lmat);
                    if let Ok(v) = serde_json::from_str::<Value>(&out) {
                        let ok = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false);
                        let m = v.get("message").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        return if ok { Ok(m) } else { Err(m) };
                    }
                    Err("Repeat craft failed.".to_string())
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
                        let (pack, chest) = count_craft_material(self.game.sim.world(), player, &inp.item);
                        let have = pack.saturating_add(chest);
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
                            let (pack, chest) = count_craft_material(self.game.sim.world(), player, &inp.item);
                            pack.saturating_add(chest) >= inp.count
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
                    } else {
                        self.ui.last_craft_recipe = recipe.id.clone();
                        self.ui.last_craft_material = material_id.to_string();
                        if done == 1 {
                            Ok(format!("Crafted {}.", recipe.name))
                        } else {
                            Ok(format!("Crafted {done}× {}.", recipe.name))
                        }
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
}
