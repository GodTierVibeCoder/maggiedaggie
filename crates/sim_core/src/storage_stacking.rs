//! V0.5.12 Item Locking, Exact-Variant Stacking, Spatial Storage Rings,
//! Auto-Sorting Sub-Containers, Gear Comparison Deltas & Lootable Elder Rings.

use crate::components::*;
use crate::content::{ContentRegistry, ItemCategory};
use crate::inventory_view::ItemView;
use crate::items;
use crate::rng::SimRng;
use crate::save::ReplayCommand;
use crate::sim::Simulation;
use crate::systems::{capitalize, push_log};
use bevy_ecs::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

/// Exact equivalence key for stacking carried or ground items.
/// Items ONLY stack when kind, grade, sub-grade, quality, material, refinement,
/// wear, enchantments, sockets, bindings, lock state, container, and provenance match.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StackKey {
    pub item_id: String,
    pub grade: String,
    pub sub_grade: u8,
    pub quality: String,
    pub material_id: Option<String>,
    pub refinement: u8,
    pub enchantments: Vec<String>,
    pub sockets: Vec<String>,
    pub bound_to: Option<u64>,
    pub spirit_id: Option<u64>,
    pub organ_unique: Option<u64>,
    pub inscribed_art: Option<String>,
    pub ring_soul_unique: Option<u64>,
    pub furniture_def: Option<String>,
    pub charges: Option<u32>,
    pub durability_state: Option<(u32, u32)>,
    pub locked: bool,
    pub container_sid: Option<u64>,
    pub unappraised: bool,
    pub stolen_from: Option<String>,
    pub counterfeit: bool,
    pub counterfeit_exposed: bool,
}

impl StackKey {
    pub fn from_entity(world: &World, entity: Entity) -> Self {
        let sid = world.get::<StableId>(entity).map_or(0, |s| s.0);
        let item_id = world.get::<ItemKind>(entity).map(|k| k.0.clone()).unwrap_or_default();
        let inst = world.get::<ItemInstance>(entity);
        let charges = world.get::<Charges>(entity).map(|c| c.0);
        let (
            grade,
            sub_grade,
            quality,
            material_id,
            refinement,
            enchantments,
            sockets,
            bound_to,
            spirit_id,
            organ_unique,
            inscribed_art,
            ring_soul_unique,
            furniture_def,
            durability_state,
            locked,
            container_sid,
            unappraised,
            stolen_from,
            counterfeit,
            counterfeit_exposed,
        ) = match inst {
            Some(i) => {
                // Only full-durability unbroken items stack; worn/broken items stay separate.
                let dur = i.durability.and_then(|d| {
                    if d.current == d.max {
                        None
                    } else {
                        Some((d.current, d.max))
                    }
                });
                (
                    i.grade.clone(),
                    i.sub_grade,
                    i.quality.clone(),
                    i.material_id.clone(),
                    i.refinement,
                    i.enchantments.clone(),
                    i.sockets.clone(),
                    i.bound_to,
                    i.spirit_id,
                    i.organ.as_ref().map(|_| sid),
                    i.inscribed_art.clone(),
                    i.ring_soul.as_ref().map(|_| sid),
                    i.furniture_def.clone(),
                    dur,
                    i.locked,
                    i.container_sid,
                    i.unappraised,
                    i.stolen_from.clone(),
                    i.counterfeit,
                    i.counterfeit_exposed,
                )
            }
            None => (
                String::new(),
                0,
                String::new(),
                None,
                0,
                Vec::new(),
                Vec::new(),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                false,
                None,
                false,
                None,
                false,
                false,
            ),
        };
        let is_container = world
            .resource::<ContentRegistry>()
            .items
            .get(&item_id)
            .is_some_and(|d| d.container_kind.is_some());
        let container_unique = if is_container { Some(sid) } else { organ_unique };
        Self {
            item_id,
            grade,
            sub_grade,
            quality,
            material_id,
            refinement,
            enchantments,
            sockets,
            bound_to,
            spirit_id,
            organ_unique: container_unique,
            inscribed_art,
            ring_soul_unique,
            furniture_def,
            charges,
            durability_state,
            locked,
            container_sid,
            unappraised,
            stolen_from,
            counterfeit,
            counterfeit_exposed,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContainerSummaryView {
    pub entity: Entity,
    pub stable_id: u64,
    pub name: String,
    pub kind: String,
    pub weight_mult: f32,
    pub item_count: usize,
    pub saved_weight: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GearDeltaView {
    pub atk_delta: i32,
    pub def_delta: i32,
    pub wt_delta: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StackedItemView {
    pub representative: ItemView,
    pub entities: Vec<Entity>,
    pub stable_ids: Vec<u64>,
    pub count: usize,
    pub total_weight: f32,
    pub raw_total_weight: f32,
    pub locked: bool,
    pub unappraised: bool,
    pub container_sid: Option<u64>,
    pub container_name: Option<String>,
    pub is_container: bool,
    pub container_kind: Option<String>,
    pub gear_delta: Option<GearDeltaView>,
}

/// Owned container map: `stable_id -> (entity, kind, weight_mult, display_name)`.
pub fn owned_containers(world: &World, actor: Entity) -> BTreeMap<u64, (Entity, String, f32, String)> {
    let reg = world.resource::<ContentRegistry>();
    let mut out = BTreeMap::new();
    let carried = world.get::<Inventory>(actor).map(|i| i.items.clone()).unwrap_or_default();
    let worn: Vec<Entity> = world.get::<Body>(actor).map(|b| b.equipped().collect()).unwrap_or_default();
    for e in carried.into_iter().chain(worn) {
        if let (Some(sid), Some(kind)) = (world.get::<StableId>(e), world.get::<ItemKind>(e))
            && let Some(def) = reg.items.get(&kind.0)
            && let Some(ck) = &def.container_kind
        {
            let mult = def.container_weight_mult.unwrap_or(0.25).clamp(0.0, 1.0);
            out.insert(sid.0, (e, ck.clone(), mult, items::display_name(world, e)));
        }
    }
    out
}

/// Dynamic Realm + Divine-Sense bonus granted by carried/equipped spatial rings (`cosmos_storage_ring` / `jade_storage_ring`).
pub fn spatial_ring_bonus(world: &World, actor: Entity) -> f32 {
    let reg = world.resource::<ContentRegistry>();
    let realm_order = world
        .get::<Cultivation>(actor)
        .and_then(|c| reg.realms.get(&c.realm))
        .map_or(0, |r| r.order);
    let soul_stage = world.get::<ThreePaths>(actor).map_or(0, |p| p.soul_stage);
    let base_bonus = owned_containers(world, actor)
        .into_values()
        .filter_map(|(e, ck, _, _)| {
            if ck != "storage_ring" {
                return None;
            }
            match world.get::<ItemKind>(e).map(|k| k.0.as_str()) {
                Some("cosmos_storage_ring") => Some(24.0_f32),
                Some("jade_storage_ring") => Some(12.0_f32),
                _ => None,
            }
        })
        .fold(0.0_f32, f32::max);
    if base_bonus > 0.0 {
        base_bonus + realm_order as f32 * 18.0 + soul_stage as f32 * 10.0
    } else {
        0.0
    }
}

/// Effective weight of all carried & worn items after applying valid container weight multipliers.
pub fn effective_carried_weight(world: &World, actor: Entity) -> f32 {
    let containers = owned_containers(world, actor);
    let carried = world.get::<Inventory>(actor).map(|i| i.items.clone()).unwrap_or_default();
    let worn: Vec<Entity> = world.get::<Body>(actor).map(|b| b.equipped().collect()).unwrap_or_default();
    let mut sum = 0.0f32;
    for e in carried {
        let Some(def) = items::item_def(world, e) else { continue };
        let mult = world
            .get::<ItemInstance>(e)
            .and_then(|i| i.container_sid)
            .and_then(|cid| containers.get(&cid))
            .map_or(1.0, |(_, _, m, _)| *m);
        sum += def.weight * mult;
    }
    for e in worn {
        if let Some(def) = items::item_def(world, e) {
            sum += def.weight;
        }
    }
    sum
}

pub fn item_locked(world: &World, item: Entity) -> bool {
    world.get::<ItemInstance>(item).is_some_and(|i| i.locked)
}

/// Matching sub-container kind for an item category/id/tags.
pub fn preferred_container_kind(world: &World, item: Entity) -> Option<&'static str> {
    let def = items::item_def(world, item)?;
    if def.container_kind.is_some() {
        return None;
    }
    let id = def.id.as_str();
    if def.category == ItemCategory::Pill {
        return Some("pill_gourd");
    }
    if def.category == ItemCategory::Weapon {
        return Some("sword_box");
    }
    if matches!(id, "lingzhi" | "blood_ginseng" | "frost_lotus" | "dried_spirit_herb" | "spirit_herb_seed")
        || def.tags.iter().any(|t| t == "herb" || t == "plant")
    {
        return Some("herb_satchel");
    }
    if matches!(
        id,
        "beast_core" | "bloodline_essence" | "harvested_spirit_root" | "harvested_golden_core" | "captive_nascent_soul"
    ) || def.category == ItemCategory::Food
        || world.get::<ItemInstance>(item).is_some_and(|i| i.organ.is_some())
    {
        return Some("beast_bag");
    }
    Some("storage_ring")
}

/// Compute gear comparison deltas for an equippable carried weapon or armor piece.
pub fn gear_delta_for(world: &World, actor: Entity, item: Entity) -> Option<GearDeltaView> {
    let def = items::item_def(world, item)?;
    let kind = def.equip.as_deref()?;
    let body = world.get::<Body>(actor)?;
    let slot_idx = body.slot_for(kind)?;
    let cur_item = body.parts.get(slot_idx).and_then(|p| p.equipped);

    let innate_atk = crate::cultivation::innate_attack_bonus(world, actor);
    let nat_arm = world.get::<Combat>(actor).map_or(0, |c| c.armor);
    let item_res_atk = |e: Entity| -> i32 {
        let r = crate::gear::item_resonance_pct(world, e, Some(actor));
        let eff = match kind {
            "hand" => r,
            "waist" | "ring" | "arm" => r / 2,
            _ => 0,
        };
        (innate_atk as i64 * eff as i64 / 100) as i32
    };
    let item_res_def = |e: Entity| -> i32 {
        let r = crate::gear::item_resonance_pct(world, e, Some(actor));
        let eff = match kind {
            "hand" => 0,
            "waist" | "ring" | "arm" => r / 2,
            _ => r,
        };
        (nat_arm as i64 * eff as i64 / 100) as i32
    };

    let new_atk = items::effective_damage(world, item, Some(actor)).map_or(0, |d| (d.min + d.max) / 2) + item_res_atk(item);
    let new_def = items::effective_armor(world, item, Some(actor)) + item_res_def(item);
    let new_wt = def.weight;

    let (old_atk, old_def, old_wt) = match cur_item {
        Some(eq) => (
            items::effective_damage(world, eq, Some(actor)).map_or(0, |d| (d.min + d.max) / 2) + item_res_atk(eq),
            items::effective_armor(world, eq, Some(actor)) + item_res_def(eq),
            items::item_def(world, eq).map_or(0.0, |d| d.weight),
        ),
        None => (0, 0, 0.0),
    };
    if new_atk == 0 && old_atk == 0 && new_def == 0 && old_def == 0 {
        return None;
    }
    Some(GearDeltaView {
        atk_delta: new_atk - old_atk,
        def_delta: new_def - old_def,
        wt_delta: new_wt - old_wt,
    })
}

/// Seed a lootable Storage Ring (with 2–3 internal treasures) onto high-tier NPCs or Guardians.
pub fn seed_elder_storage_ring(world: &mut World, npc: Entity, tier: u8, rng: &mut SimRng) {
    seed_elder_storage_ring_inner(world, npc, tier, rng, false);
}

/// Guaranteed variant for pocket-casing high-tier Sect Elders / Abbots so they always carry a spatial ring.
pub fn seed_elder_storage_ring_guaranteed(world: &mut World, npc: Entity, tier: u8, rng: &mut SimRng) {
    seed_elder_storage_ring_inner(world, npc, tier, rng, true);
}

fn seed_elder_storage_ring_inner(world: &mut World, npc: Entity, tier: u8, rng: &mut SimRng, guaranteed: bool) {
    if world.get::<Inventory>(npc).is_none() || world.get::<DirectPlayerControl>(npc).is_some() {
        return;
    }
    if !guaranteed {
        let chance = if tier >= 2 { 50 } else { 30 };
        if !rng.chance(chance) {
            return;
        }
    }
    let ring_id = if tier >= 3 {
        "cosmos_storage_ring"
    } else if tier >= 2 || guaranteed {
        "jade_storage_ring"
    } else {
        "storage_pouch"
    };
    if !world.resource::<ContentRegistry>().items.contains_key(ring_id) {
        return;
    }
    let Some(ring_e) = items::spawn_standard_item(world, ring_id) else { return };
    let Some(ring_sid) = world.get::<StableId>(ring_e).map(|s| s.0) else { return };
    if let Some(mut inv) = world.get_mut::<Inventory>(npc) {
        inv.items.push(ring_e);
    }
    let loot_pool: &[&str] = match tier {
        3.. => &["high_spirit_stone", "blood_tempering_pill", "soul_cleansing_incense", "jade_pill_gourd", "spirit_iron_ore", "starfall_heaven_jian", "thunder_marrow_ring", "dragon_pearl_waist_jade"],
        2 => &["mid_spirit_stone", "qi_gathering_pill", "meridian_mending_pill", "spirit_iron_ore", "blood_ginseng", "sword_heart_jade_ring", "jade_clarity_pendant", "frost_jade_jian"],
        _ => &["spirit_stone", "qi_gathering_pill", "minor_healing_pill", "lingzhi", "raw_timber_log"],
    };
    let count = rng.range_inclusive(2, 3) as usize;
    for _ in 0..count {
        let pick = loot_pool[rng.below(loot_pool.len() as u32) as usize];
        if !world.resource::<ContentRegistry>().items.contains_key(pick) {
            continue;
        }
        if let Some(loot_e) = items::spawn_standard_item(world, pick) {
            if let Some(mut inst) = world.get_mut::<ItemInstance>(loot_e) {
                inst.container_sid = Some(ring_sid);
                if rng.chance(35) && !matches!(pick, "spirit_stone" | "mid_spirit_stone" | "high_spirit_stone") {
                    inst.unappraised = true;
                }
            }
            if let Some(mut inv) = world.get_mut::<Inventory>(npc) {
                inv.items.push(loot_e);
            }
        }
    }
}

/// Returns a deterministic list of stacked carried items + container summaries.
impl Simulation {
    pub fn container_summaries(&self, actor: Entity) -> Vec<ContainerSummaryView> {
        let world = self.world();
        let containers = owned_containers(world, actor);
        let carried = world.get::<Inventory>(actor).map(|i| i.items.clone()).unwrap_or_default();
        let mut counts: BTreeMap<u64, (usize, f32)> = BTreeMap::new();
        for e in carried {
            if let Some(cid) = world.get::<ItemInstance>(e).and_then(|i| i.container_sid)
                && let Some((_, _, mult, _)) = containers.get(&cid)
                && let Some(def) = items::item_def(world, e)
            {
                let entry = counts.entry(cid).or_insert((0, 0.0));
                entry.0 += 1;
                entry.1 += def.weight * (1.0 - *mult);
            }
        }
        containers
            .into_iter()
            .map(|(sid, (entity, kind, weight_mult, name))| {
                let (item_count, saved_weight) = counts.get(&sid).copied().unwrap_or((0, 0.0));
                ContainerSummaryView {
                    entity,
                    stable_id: sid,
                    name,
                    kind,
                    weight_mult,
                    item_count,
                    saved_weight,
                }
            })
            .collect()
    }

    pub fn stacked_carried_items(&self, actor: Entity) -> Vec<StackedItemView> {
        let world = self.world();
        let containers = owned_containers(world, actor);
        let carried = world.get::<Inventory>(actor).map(|i| i.items.clone()).unwrap_or_default();
        let mut order: Vec<StackKey> = Vec::new();
        let mut groups: BTreeMap<StackKey, Vec<Entity>> = BTreeMap::new();
        for e in carried {
            if items::item_def(world, e).is_none() {
                continue;
            }
            let key = StackKey::from_entity(world, e);
            if !groups.contains_key(&key) {
                order.push(key.clone());
            }
            groups.entry(key).or_default().push(e);
        }
        let mut out = Vec::with_capacity(order.len());
        for key in order {
            let Some(ents) = groups.remove(&key) else { continue };
            let rep_e = ents[0];
            let Some(rep_view) = self.item_view(rep_e) else { continue };
            let sids: Vec<u64> = ents.iter().filter_map(|e| world.get::<StableId>(*e).map(|s| s.0)).collect();
            let raw_total_weight = rep_view.weight * ents.len() as f32;
            let valid_container = key.container_sid.filter(|cid| containers.contains_key(cid));
            let mult = valid_container
                .and_then(|cid| containers.get(&cid))
                .map_or(1.0, |(_, _, m, _)| *m);
            let cname = valid_container
                .and_then(|cid| containers.get(&cid))
                .map(|(_, _, _, n)| n.clone());
            let def = items::item_def(world, rep_e);
            out.push(StackedItemView {
                representative: rep_view,
                count: ents.len(),
                entities: ents,
                stable_ids: sids,
                total_weight: raw_total_weight * mult,
                raw_total_weight,
                locked: key.locked,
                unappraised: key.unappraised,
                container_sid: valid_container,
                container_name: cname,
                is_container: def.is_some_and(|d| d.container_kind.is_some()),
                container_kind: def.and_then(|d| d.container_kind.clone()),
                gear_delta: gear_delta_for(world, actor, rep_e),
            });
        }
        out
    }

    pub fn toggle_item_lock(&mut self, item_sid: u64) -> Result<String, String> {
        self.toggle_item_lock_inner(item_sid, true)
    }

    pub(crate) fn toggle_item_lock_inner(&mut self, item_sid: u64, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let item_e = find_owned_by_sid(self.world(), player, item_sid).ok_or("Item not found in inventory.")?;
        if self.world().get::<ItemInstance>(item_e).is_none() {
            return Err("That item cannot be locked.".to_string());
        }
        let now_locked = {
            let mut inst = self.world_mut().get_mut::<ItemInstance>(item_e).unwrap();
            inst.locked = !inst.locked;
            inst.locked
        };
        let nm = items::display_name(self.world(), item_e);
        if record {
            self.push_replay(ReplayCommand::ToggleItemLock(item_sid));
        }
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_AUTO_BAG_OR_LOCK);
        let msg = if now_locked {
            format!("Locked {nm} (protected from drop, sell, throw & crafting).")
        } else {
            format!("Unlocked {nm}.")
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn toggle_store_in_container(&mut self, item_sid: u64, target_container_sid: Option<u64>) -> Result<String, String> {
        self.toggle_store_in_container_inner(item_sid, target_container_sid, true)
    }

    pub(crate) fn toggle_store_in_container_inner(
        &mut self,
        item_sid: u64,
        target_container_sid: Option<u64>,
        record: bool,
    ) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let item_e = self
            .world()
            .get::<Inventory>(player)
            .and_then(|inv| inv.items.iter().copied().find(|e| self.world().get::<StableId>(*e).is_some_and(|s| s.0 == item_sid)))
            .ok_or("Unequip the item before moving it into a container.")?;
        if items::item_def(self.world(), item_e).is_some_and(|d| d.container_kind.is_some()) {
            return Err("Cannot nest a storage container inside another container.".to_string());
        }
        let containers = owned_containers(self.world(), player);
        let chosen: Option<u64> = match target_container_sid {
            Some(cid) => {
                if !containers.contains_key(&cid) {
                    return Err("That container is no longer in your possession.".to_string());
                }
                Some(cid)
            }
            None => {
                let cur = self.world().get::<ItemInstance>(item_e).and_then(|i| i.container_sid);
                if cur.is_some() {
                    None
                } else {
                    let pref = preferred_container_kind(self.world(), item_e);
                    containers
                        .iter()
                        .find(|(_, (_, ck, _, _))| pref == Some(ck.as_str()))
                        .or_else(|| containers.iter().find(|(_, (_, ck, _, _))| ck == "storage_ring"))
                        .map(|(cid, _)| *cid)
                        .ok_or("You carry no Storage Ring or Sub-Container.")?
                        .into()
                }
            }
        };
        if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(item_e) {
            inst.container_sid = chosen;
        }
        let nm = items::display_name(self.world(), item_e);
        if record {
            self.push_replay(ReplayCommand::StoreItemInContainer {
                item: item_sid,
                container: chosen,
            });
        }
        let msg = match chosen.and_then(|cid| containers.get(&cid)) {
            Some((_, _, _, cname)) => format!("Stored {nm} inside {cname}."),
            None => format!("Removed {nm} back to main pack."),
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn auto_sort_containers(&mut self) -> Result<String, String> {
        self.auto_sort_containers_inner(true)
    }

    pub(crate) fn auto_sort_containers_inner(&mut self, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let before_wt = items::carried_weight(self.world(), player);
        let containers = owned_containers(self.world(), player);
        if containers.is_empty() {
            return Err("Acquire a Storage Pouch, Spatial Ring, Herb Satchel, Pill Gourd, or Sword Box first.".to_string());
        }
        let carried = self.world().get::<Inventory>(player).map(|i| i.items.clone()).unwrap_or_default();
        let mut sorted = 0usize;
        let mut used_names = BTreeSet::new();
        for e in carried {
            if items::item_def(self.world(), e).is_some_and(|d| d.container_kind.is_some()) {
                continue;
            }
            if item_locked(self.world(), e) {
                continue;
            }
            let pref = preferred_container_kind(self.world(), e);
            let target = containers
                .iter()
                .find(|(_, (_, ck, _, _))| pref == Some(ck.as_str()))
                .or_else(|| containers.iter().find(|(_, (_, ck, _, _))| ck == "storage_ring"))
                .map(|(cid, (_, _, _, n))| (*cid, n.clone()));
            if let Some((cid, cname)) = target {
                let changed = self.world().get::<ItemInstance>(e).is_some_and(|i| i.container_sid != Some(cid));
                if changed && let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(e) {
                    inst.container_sid = Some(cid);
                    sorted += 1;
                    used_names.insert(cname);
                }
            }
        }
        let after_wt = items::carried_weight(self.world(), player);
        let saved = (before_wt - after_wt).max(0.0);
        if record {
            self.push_replay(ReplayCommand::AutoSortContainers);
        }
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_AUTO_BAG_OR_LOCK);
        let msg = if sorted == 0 {
            "Everything unlocked is already sorted into its best container.".to_string()
        } else {
            let names: Vec<String> = used_names.into_iter().collect();
            format!("Sorted {sorted} item(s) into {} (-{saved:.1} wt)!", names.join(", "))
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn appraise_item(&mut self, item_sid: u64) -> Result<String, String> {
        self.appraise_item_inner(item_sid, true)
    }

    pub(crate) fn appraise_item_inner(&mut self, item_sid: u64, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let item_e = find_owned_by_sid(self.world(), player, item_sid).ok_or("Item not found in inventory.")?;
        let skill_lv = crate::skills::skill_level(self.world(), player, crate::skills::SkillId::Appraisal);
        let skill_pwr = crate::skills::effective_skill_power(skill_lv);
        crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::Appraisal, 3);

        let was_unappraised = self.world().get::<ItemInstance>(item_e).is_some_and(|i| i.unappraised);
        let mut upgraded = false;
        if was_unappraised {
            let reg = self.content().clone();
            let roll = self.world_mut().resource_mut::<SimRng>().range_inclusive(1, 100);
            if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(item_e) {
                inst.unappraised = false;
                if roll <= 20 + skill_pwr * 3 {
                    let mut qs: Vec<_> = reg.qualities.values().collect();
                    qs.sort_by_key(|q| q.order);
                    if let Some(pos) = qs.iter().position(|q| q.id == inst.quality)
                        && pos + 1 < qs.len()
                    {
                        inst.quality = qs[pos + 1].id.clone();
                        upgraded = true;
                    }
                }
            }
        }
        let nm = items::display_name(self.world(), item_e);
        let base_val = items::item_def(self.world(), item_e).map_or(0, |d| d.value);
        let pct = items::stat_percent(self.world(), item_e, Some(player));
        let est_val = ((base_val as u64 * pct as u64) / 100).max(1);
        let hist = self
            .world()
            .get::<ItemInstance>(item_e)
            .and_then(|i| i.history.as_ref())
            .map(|h| format!(" | Forged by {} ({})", h.creator, h.era_name))
            .unwrap_or_default();
        if record {
            self.push_replay(ReplayCommand::AppraiseItem(item_sid));
        }
        let prefix = if upgraded {
            "Keen Appraisal reveals hidden craftsmanship! "
        } else if was_unappraised {
            "Appraised mystery relic! "
        } else {
            ""
        };
        let msg = format!("{prefix}{}, est. {est_val}c ({pct}% potency){hist}.", capitalize(&nm));
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}

fn find_owned_by_sid(world: &World, actor: Entity, sid: u64) -> Option<Entity> {
    let carried = world.get::<Inventory>(actor).map(|i| i.items.clone()).unwrap_or_default();
    let worn: Vec<Entity> = world.get::<Body>(actor).map(|b| b.equipped().collect()).unwrap_or_default();
    carried
        .into_iter()
        .chain(worn)
        .find(|e| world.get::<StableId>(*e).is_some_and(|s| s.0 == sid))
}
