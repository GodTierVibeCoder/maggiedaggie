//! Items: pickup, drop, equip/unequip, carried weight, and equipment-derived combat stats.
//!
//! Item entities on the ground have a `GridPos`. Carried items have no `GridPos` and are
//! referenced from the carrier's [`Inventory`] or from a [`BodyPart`](crate::components::BodyPart).

use crate::components::*;
use crate::content::{ContentRegistry, IntRange, ItemDef};
use crate::events::{EventQueue, SimEvent};
use crate::grid::{Direction, GridPos, TileMap};
use crate::systems::{CurrentActor, TurnOutcome, capitalize, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;

/// Content definition of an item entity.
pub fn item_def(world: &World, item: Entity) -> Option<&ItemDef> {
    let kind = world.get::<ItemKind>(item)?;
    world.resource::<ContentRegistry>().items.get(&kind.0)
}

/// Which currency tier this item entity represents, if any.
pub fn currency_kind_of(world: &World, item: Entity) -> Option<CurrencyKind> {
    let kind = world.get::<ItemKind>(item)?;
    CurrencyKind::from_item_id(&kind.0)
}

/// Build standard-quality `ItemInstance` for a spawned item.
pub(crate) fn build_standard_instance(reg: &ContentRegistry, def: &ItemDef) -> Option<ItemInstance> {
    let grade = reg.grade_of(def)?;
    let quality = reg.standard_quality()?;
    let durability = def.durability.map(|base| {
        let max = ((base as u64 * quality.durability_percent as u64) / 100).max(1) as u32;
        Durability { current: max, max }
    });
    Some(ItemInstance {
        grade: grade.id.clone(),
        sub_grade: 0,
        quality: quality.id.clone(),
        durability,
        refinement: 0,
        enchantments: Vec::new(),
        sockets: Vec::new(),
        bound_to: None,
        spirit_id: None,
        last_spirit_commune_tick: None,
        organ: None,
        inscribed_art: None,
        ring_soul: None,
        history: None,
        material_id: None,
        furniture_def: None,
        locked: false,
        container_sid: None,
        unappraised: false,
        stolen_from: None,
        counterfeit: false,
        counterfeit_exposed: false,
        cracked: false,
        nether_glazed: false,
        mirage_expires_day: None,
        curio: None,
    })
}

/// Spawn one standard-quality item entity (unpositioned).
pub(crate) fn spawn_standard_item(world: &mut World, item_id: &str) -> Option<Entity> {
    let (def, instance) = {
        let reg = world.resource::<ContentRegistry>();
        let def = reg.items.get(item_id)?.clone();
        let instance = build_standard_instance(reg, &def);
        (def, instance)
    };
    let id = {
        let mut next = world.resource_mut::<crate::sim::NextStableId>();
        next.0 += 1;
        StableId(next.0)
    };
    let mut e = world.spawn((
        id,
        ItemKind(def.id.clone()),
        DisplayName(def.name.clone()),
        Appearance { glyph: def.glyph, palette_index: def.palette_index.0, sprite: def.sprite.clone() },
    ));
    if let Some(inst) = instance {
        e.insert(inst);
    }
    if let Some(charges) = def.charges {
        e.insert(Charges(charges));
    }
    Some(e.id())
}

/// Automatically sweep any loose currency items on `pos` into `actor`'s weightless [`Wallet`].
pub fn absorb_ground_currency(world: &mut World, actor: Entity, pos: GridPos) {
    if world.get::<Wallet>(actor).is_none() || world.get::<Dead>(actor).is_some() {
        return;
    }
    let found: Vec<(Entity, CurrencyKind)> = {
        let mut q = world.query::<(Entity, &GridPos, &ItemKind)>();
        q.iter(world)
            .filter(|(_, p, _)| **p == pos)
            .filter_map(|(e, _, k)| CurrencyKind::from_item_id(&k.0).map(|ck| (e, ck)))
            .collect()
    };
    if found.is_empty() {
        return;
    }
    let mut counts: [u32; 5] = [0; 5];
    for (e, ck) in found {
        if let Some(mut w) = world.get_mut::<Wallet>(actor) {
            w.add(ck, 1);
        }
        let idx = CurrencyKind::ALL.iter().position(|c| *c == ck).unwrap_or(0);
        counts[idx] += 1;
        if let Ok(ent) = world.get_entity_mut(e) {
            ent.despawn();
        }
    }
    let parts: Vec<String> = CurrencyKind::ALL
        .iter()
        .enumerate()
        .filter(|(i, _)| counts[*i] > 0)
        .map(|(i, ck)| format!("{} {}", counts[i], ck.label()))
        .collect();
    let (who, is_player) = label(world, actor);
    let verb_s = if is_player { "sweep" } else { "sweeps" };
    let poss = if is_player { "your" } else { "their" };
    push_log_seen(world, &[actor], format!("{} {verb_s} {} into {poss} pouch.", capitalize(&who), parts.join(", ")));
}

fn item_name(world: &World, item: Entity) -> String {
    display_name(world, item)
}

/// Name with quality prefix, enchantment prefix, refinement, broken state, and binding/spirit markers.
pub fn display_name(world: &World, item: Entity) -> String {
    let base = world.get::<DisplayName>(item).map_or_else(|| "something".to_string(), |n| n.0.clone());
    let Some(inst) = world.get::<ItemInstance>(item) else { return base };
    let reg = world.resource::<ContentRegistry>();
    let mut name = String::new();
    if inst.is_broken() {
        name.push_str("broken ");
    }
    if let Some(q) = reg.qualities.get(&inst.quality).filter(|q| q.show_in_name) {
        name.push_str(&q.name);
        name.push(' ');
    }
    if let Some(enc) = inst.enchantments.first().and_then(|eid| reg.enchantments.get(eid)) {
        name.push_str(&enc.prefix);
        name.push(' ');
    }
    name.push_str(&base);
    if inst.refinement > 0 {
        name.push_str(&format!(" +{}", inst.refinement));
    }
    if inst.cracked {
        name.push_str(" [Cracked]");
    }
    if item_def(world, item).is_some_and(|d| d.unique_relic) {
        name.push_str(" [Unique]");
    }
    if inst.spirit_id.is_some() {
        name.push_str(" [Spirit]");
    } else if inst.bound_to.is_some() {
        name.push_str(" [Bound]");
    }
    if let Some(org) = &inst.organ {
        name.push_str(&format!(" [{} of {}]", org.kind.label(), org.donor_name));
    }
    if let Some(curio) = &inst.curio {
        name.push_str(&format!(" [Curio: {}]", curio.epithet));
    }
    name
}

/// Effective stat percent of an item: grade, sub-grade, quality, refinement, binding & artifact spirit.
pub fn stat_percent(world: &World, item: Entity, wielder: Option<Entity>) -> u32 {
    let Some(inst) = world.get::<ItemInstance>(item) else { return 100 };
    let reg = world.resource::<ContentRegistry>();
    let grade = reg.grades.get(&inst.grade);
    let quality = reg.qualities.get(&inst.quality);
    let mut pct = grade.map_or(100, |g| g.stat_percent + inst.sub_grade as u32 * g.sub_grade_step) as i64
        + quality.map_or(0, |q| q.stat_percent as i64 - 100)
        + reg.rules.refinement_percent as i64 * inst.refinement as i64;
    if let (Some(wielder), Some(required)) = (wielder, grade.and_then(|g| g.wield_realm.as_ref())) {
        let have = world.get::<Cultivation>(wielder).and_then(|c| reg.realms.get(&c.realm)).map_or(0, |r| r.order);
        let need = reg.realms.get(required).map_or(0, |r| r.order);
        if have < need {
            pct = pct * reg.rules.underleveled_wield_percent as i64 / 100;
        }
    }
    if let Some(owner) = inst.bound_to {
        let wid = wielder.and_then(|w| world.get::<StableId>(w).map(|s| s.0));
        if wid == Some(owner) {
            pct += 15;
        } else if wid.is_some() {
            pct = pct * 50 / 100;
        }
    }
    if let (Some(sid), Some(w)) = (inst.spirit_id, wielder) {
        let tier = crate::gear::artifact_spirit_tier(crate::gear::artifact_spirit_opinion(world, sid, w));
        pct += tier.stat_pct_bonus;
    }
    if inst.cracked {
        pct = (pct / 2).max(10);
    }
    pct.max(0) as u32
}

fn scale(value: i32, pct: u32) -> i32 {
    ((value as i64 * pct as i64 + 50) / 100) as i32
}

/// Weapon damage after grade/quality/refinement + enchantments/sockets; `None` if not a weapon or broken.
pub fn effective_damage(world: &World, item: Entity, wielder: Option<Entity>) -> Option<IntRange> {
    if world.get::<ItemInstance>(item).is_some_and(|i| i.is_broken()) {
        return None;
    }
    let def = item_def(world, item)?;
    let (dmg_bonus, _) = material_gear_bonuses(world, item);
    let base = def.damage?;
    let pct = stat_percent(world, item, wielder);
    let (enc_dmg, _) = crate::crafts::instance_gear_bonuses(world.resource::<ContentRegistry>(), world.get::<ItemInstance>(item));
    let spirit_flat = wielder
        .zip(world.get::<ItemInstance>(item).and_then(|i| i.spirit_id))
        .map_or(0, |(w, sid)| crate::gear::artifact_spirit_tier(crate::gear::artifact_spirit_opinion(world, sid, w)).flat_bonus);
    let min = scale(base.min, pct) + enc_dmg + dmg_bonus + spirit_flat;
    Some(IntRange { min, max: (scale(base.max, pct) + enc_dmg + dmg_bonus + spirit_flat).max(min) })
}

/// Armor after grade/quality/refinement + enchantments/sockets; 0 if broken.
pub fn effective_armor(world: &World, item: Entity, wielder: Option<Entity>) -> i32 {
    if world.get::<ItemInstance>(item).is_some_and(|i| i.is_broken()) {
        return 0;
    }
    let def = item_def(world, item);
    let base = def.map_or(0, |d| d.armor);
    if base == 0 && !def.is_some_and(|d| d.category == crate::content::ItemCategory::Armor) {
        return 0;
    }
    let (_, arm_bonus) = material_gear_bonuses(world, item);
    let (_, enc_arm) = crate::crafts::instance_gear_bonuses(world.resource::<ContentRegistry>(), world.get::<ItemInstance>(item));
    let spirit_flat = wielder
        .zip(world.get::<ItemInstance>(item).and_then(|i| i.spirit_id))
        .map_or(0, |(w, sid)| crate::gear::artifact_spirit_tier(crate::gear::artifact_spirit_opinion(world, sid, w)).flat_bonus);
    scale(base, stat_percent(world, item, wielder)) + enc_arm + arm_bonus + spirit_flat
}

fn material_gear_bonuses(world: &World, item: Entity) -> (i32, i32) {
    let Some(mat_id) = world.get::<ItemInstance>(item).and_then(|i| i.material_id.as_deref()) else {
        return (0, 0);
    };
    let hardness = world
        .resource::<ContentRegistry>()
        .materials
        .get(mat_id)
        .map_or(100, |m| m.hardness);
    if hardness >= 135 {
        ((hardness - 100) / 40, (hardness - 100) / 45)
    } else {
        (0, 0)
    }
}

/// Reduce durability; returns true if this wear broke the item.
pub fn wear(world: &mut World, item: Entity, amount: u32) -> bool {
    let Some(mut inst) = world.get_mut::<ItemInstance>(item) else { return false };
    let Some(d) = inst.durability.as_mut() else { return false };
    if d.current == 0 {
        return false;
    }
    d.current = d.current.saturating_sub(amount);
    d.current == 0
}

/// Wear an item from use and announce if it breaks.
pub fn wear_and_report(world: &mut World, owner: Entity, item: Entity) {
    let name = world.get::<DisplayName>(item).map_or_else(|| "gear".to_string(), |n| n.0.clone());
    if wear(world, item, 1) {
        let (who, is_player) = label(world, owner);
        let text = if is_player { format!("Your {name} breaks!") } else { format!("{}'s {name} breaks!", capitalize(&who)) };
        push_log_seen(world, &[owner], text);
        crate::cultivation::recompute_stats_preserve_vitals(world, owner);
    }
}

/// Total weight of everything `actor` carries or wears (respecting Spatial Rings & Sub-Containers).
pub fn carried_weight(world: &World, actor: Entity) -> f32 {
    crate::storage_stacking::effective_carried_weight(world, actor)
}

/// First equipped working item with `damage`, in body-part order: `(weapon entity, name, damage)`.
pub fn wielded_weapon(world: &World, actor: Entity) -> Option<(Entity, String, IntRange)> {
    wielded_weapons(world, actor).into_iter().next()
}

/// All equipped working weapons on non-severed parts in body-part order.
pub fn wielded_weapons(world: &World, actor: Entity) -> Vec<(Entity, String, IntRange)> {
    let Some(body) = world.get::<Body>(actor) else { return Vec::new() };
    body.parts
        .iter()
        .filter(|p| !p.internal && p.condition != PartCondition::Severed)
        .filter_map(|p| p.equipped)
        .filter_map(|item| effective_damage(world, item, Some(actor)).map(|dmg| (item, display_name(world, item), dmg)))
        .collect()
}

/// Total carry capacity including spatial storage pouches, sub-containers, Weightlifting, and realm-scaling jade rings.
pub fn effective_capacity(world: &World, actor: Entity) -> f32 {
    let base = world.get::<Inventory>(actor).map_or(0.0, |i| i.capacity);
    let carried = world.get::<Inventory>(actor).map(|i| i.items.clone()).unwrap_or_default();
    let worn: Vec<Entity> = world.get::<Body>(actor).map(|b| b.equipped().collect()).unwrap_or_default();
    let bonus: f32 = carried.into_iter().chain(worn).filter_map(|e| item_def(world, e)).map(|d| d.carry_bonus).sum();
    let lift_bonus = crate::skills::effective_skill_power(crate::skills::skill_level(world, actor, crate::skills::SkillId::Weightlifting)) as f32 * 1.8;
    base + bonus + lift_bonus + crate::storage_stacking::spatial_ring_bonus(world, actor)
}

/// Natural armor + Body Tempering + Defensive Ward formation + armor of every equipped item.
pub fn total_armor(world: &World, actor: Entity) -> i32 {
    let natural = world.get::<Combat>(actor).map_or(0, |c| c.armor);
    let body_bonus = world.get::<ThreePaths>(actor).map_or(0, |p| p.body_stage as i32);
    let (_, ward_armor) = crate::crafts::formation_bonuses_at(world, actor);
    let sect_armor = crate::sect::sect_ward_armor(world, actor);
    let (_, war_armor) = crate::mortal_empire::war_formation_combat_bonus(world, actor);
    let (_, _, path_armor, _) = crate::ascension_paths::tixiu_and_soul_bonuses(world, actor);
    let (_, fabao_armor) = crate::natal_alchemy::natal_fabao_combat_bonus(world, actor);
    let worn: i32 =
        world.get::<Body>(actor).map(|b| b.equipped().map(|e| effective_armor(world, e, Some(actor))).sum()).unwrap_or(0);
    let gear_def_res = crate::gear::equipped_gear_summary(world, actor).def_resonance_pct;
    let res_armor = ((natural as i64 * gear_def_res as i64) / 100).clamp(0, i32::MAX as i64) as i32;
    let (_, title_armor, _, _) = crate::titles_epithets::active_official_title_perk(world, actor);
    let base_total = natural + body_bonus + ward_armor + sect_armor + war_armor + path_armor + fabao_armor + worn + res_armor + title_armor;
    let monastic_arhat = if world.get::<DirectPlayerControl>(actor).is_some()
        && crate::sect_politics::is_monastic_precept_active(world)
    {
        (base_total / 4).max(4)
    } else {
        0
    };
    base_total + monastic_arhat
}

/// Equipped items that currently provide armor (they wear when their owner is hit).
pub fn armor_pieces(world: &World, actor: Entity) -> Vec<Entity> {
    world
        .get::<Body>(actor)
        .map(|b| b.equipped().filter(|e| effective_armor(world, *e, Some(actor)) > 0).collect())
        .unwrap_or_default()
}

fn owns_in_inventory(world: &World, actor: Entity, item: Entity) -> bool {
    world.get::<Inventory>(actor).is_some_and(|inv| inv.items.contains(&item))
}

fn equipped_on(world: &World, actor: Entity, item: Entity) -> Option<usize> {
    world.get::<Body>(actor).and_then(|b| b.part_holding(item))
}

/// Validate the current actor's item action and turn it into an event.
/// Runs before `resolve_intent`, which ignores item actions.
pub fn resolve_item_intent(world: &mut World) {
    let Some(actor) = world.resource::<CurrentActor>().0 else { return };
    let Some(action) = world.get::<Intent>(actor).and_then(|i| i.0) else { return };
    if !action.is_item_action() {
        return;
    }
    if let Some(mut intent) = world.get_mut::<Intent>(actor) {
        intent.0 = None;
    }
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();

    if let Action::WithdrawCurrency(kind) = action {
        match withdraw_currency_to_inventory(world, actor, kind) {
            Ok(msg) => {
                world.resource_mut::<TurnOutcome>().spent = false;
                if is_player {
                    push_log(world, msg);
                }
            }
            Err(msg) => {
                if is_player {
                    push_log(world, msg);
                }
            }
        }
        return;
    }

    let result = match action {
        Action::PickUp(item) => validate_pickup(world, actor, item).map(|_| SimEvent::ItemPickedUp { actor, item }),
        Action::Drop(item) => {
            if owns_in_inventory(world, actor, item) || equipped_on(world, actor, item).is_some() {
                if crate::storage_stacking::item_locked(world, item) {
                    Err("That item is [LOCKED]. Unlock it before dropping.".to_string())
                } else {
                    Ok(SimEvent::ItemDropped { actor, item })
                }
            } else {
                Err("You don't have that.".to_string())
            }
        }
        Action::Equip(item) => validate_equip(world, actor, item).map(|part| SimEvent::ItemEquipped { actor, item, part }),
        Action::Unequip(item) => match equipped_on(world, actor, item) {
            Some(_) => Ok(SimEvent::ItemUnequipped { actor, item }),
            None => Err("That isn't equipped.".to_string()),
        },
        Action::Use(item) => validate_use(world, actor, item).map(|_| SimEvent::ItemUsed { actor, item }),
        Action::Throw(item, target) => {
            validate_throw(world, actor, item, target).map(|_| SimEvent::ItemThrown { actor, item, target })
        }
        _ => unreachable!("filtered by is_item_action"),
    };

    match result {
        Ok(event) => {
            world.resource_mut::<EventQueue>().push(event);
            world.resource_mut::<TurnOutcome>().spent = true;
        }
        Err(message) => {
            if is_player {
                push_log(world, message);
            }
        }
    }
}

fn validate_pickup(world: &World, actor: Entity, item: Entity) -> Result<(), String> {
    let (Some(item_pos), Some(actor_pos)) = (world.get::<GridPos>(item), world.get::<GridPos>(actor)) else {
        return Err("There is nothing there to pick up.".to_string());
    };
    let Some(def) = item_def(world, item) else {
        return Err("You can't pick that up.".to_string());
    };
    if item_pos != actor_pos {
        return Err(format!("The {} is out of reach.", def.name));
    }
    if world.get::<Inventory>(actor).is_none() {
        return Err("You can't carry anything.".to_string());
    }
    if currency_kind_of(world, item).is_some() && world.get::<Wallet>(actor).is_some() {
        return Ok(());
    }
    let load = carried_weight(world, actor);
    let cap = effective_capacity(world, actor);
    if load + def.weight > cap {
        return Err(format!(
            "The {} is too heavy: you carry {load:.1} of {cap:.1} and it weighs {:.1}.",
            def.name, def.weight
        ));
    }
    Ok(())
}

fn withdraw_currency_to_inventory(world: &mut World, actor: Entity, kind: CurrencyKind) -> Result<String, String> {
    let has = world.get::<Wallet>(actor).map_or(0, |w| w.count(kind));
    if has == 0 {
        return Err(format!("You carry no {} in your pouch.", kind.label()));
    }
    let weight = world.resource::<ContentRegistry>().items.get(kind.item_id()).map_or(0.0, |d| d.weight);
    let load = carried_weight(world, actor);
    let cap = effective_capacity(world, actor);
    if load + weight > cap {
        return Err(format!("Too encumbered to draw a {} ({load:.1}/{cap:.1}).", kind.label()));
    }
    let Some(item) = spawn_standard_item(world, kind.item_id()) else {
        return Err("Cannot materialise currency.".to_string());
    };
    if let Some(mut w) = world.get_mut::<Wallet>(actor) {
        w.spend(kind, 1);
    }
    add_to_inventory(world, actor, item);
    Ok(format!("You draw 1 {} from your pouch into your pack.", kind.label()))
}

fn validate_equip(world: &World, actor: Entity, item: Entity) -> Result<usize, String> {
    let name = item_name(world, item);
    if equipped_on(world, actor, item).is_some() {
        return Err(format!("The {name} is already equipped."));
    }
    if !owns_in_inventory(world, actor, item) {
        return Err("You don't have that.".to_string());
    }
    let Some(def) = item_def(world, item) else {
        return Err(format!("You can't equip the {name}."));
    };
    let Some(kind) = def.equip.clone() else {
        return Err(format!("You can't equip the {name}."));
    };
    let hands_req = def.hands_required.max(1) as usize;
    let body = world
        .get::<Body>(actor)
        .ok_or_else(|| format!("You have no {kind} to equip the {name} on."))?;
    if kind == "hand" && hands_req >= 2 && body.usable_hand_count() < hands_req {
        return Err(format!("You need {hands_req} healthy hands to wield the {name}."));
    }
    body.slot_for(&kind)
        .ok_or_else(|| format!("You have no {kind} to equip the {name} on."))
}

/// Can `actor`'s body hold `item` at all? (For UIs deciding whether to offer "Equip".)
pub fn can_equip(world: &World, actor: Entity, item: Entity) -> bool {
    let Some(kind) = item_def(world, item).and_then(|d| d.equip.as_deref()) else { return false };
    world.get::<Body>(actor).is_some_and(|b| b.slot_for(kind).is_some())
}

fn is_weapon(world: &World, item: Entity) -> bool {
    item_def(world, item).is_some_and(|d| d.damage.is_some())
}

/// `possessive(world, actor)` → "your" / "its"
fn possessive(world: &World, actor: Entity) -> &'static str {
    if world.get::<DirectPlayerControl>(actor).is_some() { "your" } else { "its" }
}

fn verb(is_player: bool, base: &str, third_person: &str) -> String {
    if is_player { base.to_string() } else { third_person.to_string() }
}

fn remove_from_inventory(world: &mut World, actor: Entity, item: Entity) {
    if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
        inv.items.retain(|e| *e != item);
    }
}

fn add_to_inventory(world: &mut World, actor: Entity, item: Entity) {
    if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
        inv.items.push(item);
    }
}

pub(crate) fn place_on_ground(world: &mut World, item: Entity, pos: GridPos) {
    if let Ok(mut e) = world.get_entity_mut(item) {
        e.insert(pos);
    }
}

pub fn handle_picked_up(world: &mut World, actor: Entity, item: Entity) {
    if world.get::<GridPos>(item).is_none() {
        return;
    }
    if let Some(remains) = world.get::<crate::continuity::FallenRemainsWallet>(item).copied()
        && world.get::<DirectPlayerControl>(actor).is_some()
    {
        if let Some(mut w) = world.get_mut::<Wallet>(actor) {
            w.copper = w.copper.saturating_add(remains.0.copper);
            w.low_stones = w.low_stones.saturating_add(remains.0.low_stones);
            w.mid_stones = w.mid_stones.saturating_add(remains.0.mid_stones);
            w.high_stones = w.high_stones.saturating_add(remains.0.high_stones);
            w.immortal_jade = w.immortal_jade.saturating_add(remains.0.immortal_jade);
        }
        let ow_xy = world.resource::<crate::world_sim::WorldState>().player_overworld_pos();
        if let Some(mut intel) = world.get_resource_mut::<crate::atlas_intel::AtlasIntelState>() {
            intel.corpse_pins.retain(|p| (p.x, p.y) != ow_xy);
        }
        let rname = item_name(world, item);
        if let Ok(ent) = world.get_entity_mut(item) {
            ent.despawn();
        }
        let msg = format!("Recovered {rname}, all fallen coin & spirit stones restored!");
        if let Some(mut pq) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
            pq.push_toast(msg.clone(), "gold");
        }
        push_log(world, msg);
        return;
    }
    if let Some(ck) = currency_kind_of(world, item)
        && world.get::<Wallet>(actor).is_some()
    {
        if let Some(mut w) = world.get_mut::<Wallet>(actor) {
            w.add(ck, 1);
        }
        if let Ok(ent) = world.get_entity_mut(item) {
            ent.despawn();
        }
        let (who, is_player) = label(world, actor);
        let verb_s = if is_player { "pocket" } else { "pockets" };
        push_log_seen(world, &[actor], format!("{} {verb_s} 1 {}.", capitalize(&who), ck.label()));
        return;
    }
    world.entity_mut(item).remove::<GridPos>();
    add_to_inventory(world, actor, item);
    crate::dao_creation::teach_slip_to_holder_on_pickup(world, actor, item);
    if world.get::<DirectPlayerControl>(actor).is_some() {
        crate::tutorial::mark_ch1_step(world, crate::tutorial::BIT_LOOT_PILL);
        world.resource_mut::<crate::world_sim::WorldState>().mark_wilderness_dirty();
        if let Some(id) = world.get::<ItemKind>(item).map(|k| k.0.clone()) {
            crate::quests::on_pickup_quest_progress(world, &id);
            crate::sect_trials::on_trial_item_picked_up(world, &id);
        }
        let auto_bag = world
            .get_resource::<crate::content::AutoCollectRules>()
            .is_some_and(|r| r.auto_bag_on_pickup);
        if auto_bag
            && item_def(world, item).is_some_and(|d| d.container_kind.is_none())
            && !crate::storage_stacking::item_locked(world, item)
        {
            let containers = crate::storage_stacking::owned_containers(world, actor);
            let pref = crate::storage_stacking::preferred_container_kind(world, item);
            if let Some((cid, _)) = containers
                .iter()
                .find(|(_, (_, ck, _, _))| pref == Some(ck.as_str()))
                .or_else(|| containers.iter().find(|(_, (_, ck, _, _))| ck == "storage_ring"))
                .map(|(cid, (_, _, _, n))| (*cid, n.clone()))
                && let Some(mut inst) = world.get_mut::<ItemInstance>(item)
            {
                inst.container_sid = Some(cid);
            }
        }
    }
    let (who, is_player) = label(world, actor);
    let name = item_name(world, item);
    push_log_seen(world, &[actor], format!("{} {} the {name}.", capitalize(&who), verb(is_player, "pick up", "picks up")));
}

pub fn handle_dropped(world: &mut World, actor: Entity, item: Entity) {
    let Some(pos) = world.get::<GridPos>(actor).copied() else { return };
    if let Some(part) = equipped_on(world, actor, item) {
        if let Some(mut body) = world.get_mut::<Body>(actor) {
            body.parts[part].equipped = None;
        }
    } else if owns_in_inventory(world, actor, item) {
        remove_from_inventory(world, actor, item);
    } else {
        return;
    }
    place_on_ground(world, item, pos);
    if world.get::<DirectPlayerControl>(actor).is_some() {
        world.resource_mut::<crate::world_sim::WorldState>().mark_wilderness_dirty();
    }
    let (who, is_player) = label(world, actor);
    let name = item_name(world, item);
    push_log_seen(world, &[actor], format!("{} {} the {name}.", capitalize(&who), verb(is_player, "drop", "drops")));
}

pub fn handle_equipped(world: &mut World, actor: Entity, item: Entity, part: usize) {
    if !owns_in_inventory(world, actor, item) {
        return;
    }
    let hands_req = item_def(world, item).map_or(1, |d| d.hands_required as usize);
    let kind_is_hand = item_def(world, item).and_then(|d| d.equip.as_deref()) == Some("hand");
    remove_from_inventory(world, actor, item);
    let mut extras_removed = Vec::new();
    let (previous, part_name) = {
        let Some(mut body) = world.get_mut::<Body>(actor) else { return };
        if kind_is_hand && hands_req >= 2 {
            // Two-handed weapons occupy all hands: stow anything held in other hands first.
            for (idx, p) in body.parts.iter_mut().enumerate() {
                if idx != part && p.kind == "hand" && let Some(extra) = p.equipped.take() {
                    extras_removed.push(extra);
                }
            }
        }
        let Some(slot) = body.parts.get_mut(part) else { return };
        (slot.equipped.replace(item), slot.name.clone())
    };
    if kind_is_hand && hands_req == 1 {
        let two_hander_slots: Vec<usize> = world
            .get::<Body>(actor)
            .map(|b| {
                b.parts
                    .iter()
                    .enumerate()
                    .filter(|(idx, p)| {
                        *idx != part
                            && p.kind == "hand"
                            && p.equipped.is_some_and(|e| item_def(world, e).is_some_and(|d| d.hands_required >= 2))
                    })
                    .map(|(idx, _)| idx)
                    .collect()
            })
            .unwrap_or_default();
        if let Some(mut body) = world.get_mut::<Body>(actor) {
            for idx in two_hander_slots {
                if let Some(e) = body.parts[idx].equipped.take() {
                    extras_removed.push(e);
                }
            }
        }
    }

    let (who, is_player) = label(world, actor);
    let their = possessive(world, actor);
    for old in previous.into_iter().chain(extras_removed) {
        add_to_inventory(world, actor, old);
        let old_name = item_name(world, old);
        push_log_seen(world, &[actor], format!("{} {} the {old_name}.", capitalize(&who), verb(is_player, "put away", "puts away")));
    }
    let name = item_name(world, item);
    let text = if is_weapon(world, item) {
        format!("{} {} the {name} in {their} {part_name}.", capitalize(&who), verb(is_player, "wield", "wields"))
    } else {
        format!("{} {} the {name} on {their} {part_name}.", capitalize(&who), verb(is_player, "put", "puts"))
    };
    push_log_seen(world, &[actor], text);
    if kind_is_hand
        && let Some(sid) = world.get::<StableId>(item).map(|s| s.0)
    {
        crate::chaos::notify_weapon_swapped(world, actor, sid);
    }
    crate::cultivation::recompute_stats_preserve_vitals(world, actor);
    if is_player {
        crate::tutorial::mark_ch1_step(world, crate::tutorial::BIT_LOOT_PILL);
    }
}

pub fn handle_unequipped(world: &mut World, actor: Entity, item: Entity) {
    let Some(part) = equipped_on(world, actor, item) else { return };
    if let Some(mut body) = world.get_mut::<Body>(actor) {
        body.parts[part].equipped = None;
    }
    add_to_inventory(world, actor, item);
    let (who, is_player) = label(world, actor);
    let name = item_name(world, item);
    let text = if is_weapon(world, item) {
        format!("{} {} the {name}.", capitalize(&who), verb(is_player, "put away", "puts away"))
    } else {
        format!("{} {} the {name}.", capitalize(&who), verb(is_player, "take off", "takes off"))
    };
    push_log_seen(world, &[actor], text);
    crate::cultivation::recompute_stats_preserve_vitals(world, actor);
}

/// Drop everything a creature carries or wears onto its cell (used on death).
pub fn drop_everything(world: &mut World, actor: Entity) {
    let Some(pos) = world.get::<GridPos>(actor).copied() else { return };
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    let in_diyu = world
        .get_resource::<crate::continuity::DiyuContinuityState>()
        .is_some_and(|d| d.in_diyu_trial);
    let mut items = Vec::new();
    if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
        items.append(&mut inv.items);
    }
    if let Some(mut body) = world.get_mut::<Body>(actor) {
        for part in &mut body.parts {
            if let Some(item) = part.equipped.take() {
                items.push(item);
            }
        }
    }
    for item in items {
        if is_player && in_diyu && crate::continuity::is_spectral_diyu_item(world, item) {
            if let Ok(ent) = world.get_entity_mut(item) {
                ent.despawn();
            }
            continue;
        }
        place_on_ground(world, item, pos);
        if is_player {
            world.resource_mut::<crate::world_sim::WorldState>().mark_wilderness_dirty();
        }
    }
    if is_player && in_diyu {
        return;
    }
    if is_player {
        let taken = world
            .get_mut::<Wallet>(actor)
            .map(|mut w| std::mem::take(&mut *w))
            .unwrap_or_default();
        let pname = world
            .get::<DisplayName>(actor)
            .map_or_else(|| "Fallen Wanderer".to_string(), |d| d.0.clone());
        if let Some(marker) = spawn_standard_item(world, "ancestral_spirit_tablet") {
            world.entity_mut(marker).insert((
                DisplayName(format!("{pname}'s Fallen Remains & Coin Pouch")),
                ProperName,
                crate::continuity::FallenRemainsWallet(taken),
            ));
            place_on_ground(world, marker, pos);
            world.resource_mut::<crate::world_sim::WorldState>().mark_wilderness_dirty();
        }
    } else if let Some(mut wallet) = world.get_mut::<Wallet>(actor) {
        let taken = *wallet;
        *wallet = Wallet::default();
        if !taken.is_empty() {
            for ck in CurrencyKind::ALL {
                let n = taken.count(ck).min(3) as u32;
                for _ in 0..n {
                    if let Some(coin) = spawn_standard_item(world, ck.item_id()) {
                        place_on_ground(world, coin, pos);
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Using items (eat / drink / apply)
// ---------------------------------------------------------------------------

/// The verb for using an item, if it can be used: its `on_use` verb, or "drink" for a
/// container holding a drinkable liquid.
pub fn use_verb(world: &World, item: Entity) -> Option<String> {
    let def = item_def(world, item)?;
    if let Some(effect) = &def.on_use {
        return Some(effect.verb.clone());
    }
    if def.teaches_method.is_some() || def.teaches_technique.is_some() {
        return Some("study".to_string());
    }
    if def.deploys_formation.is_some() {
        return Some("deploy".to_string());
    }
    if def.plants_herb.is_some() {
        return Some("plant".to_string());
    }
    if def.deploys_puppet.is_some() {
        return Some("activate".to_string());
    }
    if def.talisman_technique.is_some() {
        return Some("activate".to_string());
    }
    if world.get::<ItemInstance>(item).is_some_and(|i| i.furniture_def.is_some()) {
        return Some("assemble".to_string());
    }
    if def.enshrines_tablet {
        return Some("enshrine".to_string());
    }
    if def.grafts_organ {
        return Some("graft".to_string());
    }
    if def.id == "tianji_jade_scroll" {
        return Some("unroll".to_string());
    }
    if def.id == "cursed_estate_box" {
        return Some("crack".to_string());
    }
    if def.id == "foot_massage_manual" {
        return Some("study".to_string());
    }
    if def.id == "jianghu_tabloid" {
        return Some("read".to_string());
    }
    let liquid = def.liquid.as_ref()?;
    let drinkable = world.resource::<ContentRegistry>().materials.get(liquid).is_some_and(|m| m.drink.is_some());
    (drinkable && def.charges.is_some()).then(|| "drink".to_string())
}

fn holds(world: &World, actor: Entity, item: Entity) -> bool {
    owns_in_inventory(world, actor, item) || equipped_on(world, actor, item).is_some()
}

fn validate_use(world: &World, actor: Entity, item: Entity) -> Result<(), String> {
    let name = item_name(world, item);
    if !holds(world, actor, item) {
        return Err("You don't have that.".to_string());
    }
    if crate::storage_stacking::item_locked(world, item) {
        return Err("That item is [LOCKED]. Unlock it before throwing.".to_string());
    }
    if use_verb(world, item).is_none() {
        return Err(format!("You can't use the {name}."));
    }
    let def = item_def(world, item).expect("use_verb implies a definition");
    if let Some(effect) = &def.on_use
        && let Some(kind) = &effect.prosthetic_kind
    {
        let match_kind = |p_kind: &str| p_kind == kind || (kind == "leg" && p_kind == "legs");
        let has_severed = world.get::<Body>(actor).is_some_and(|b| {
            b.parts.iter().any(|p| !p.internal && p.condition == PartCondition::Severed && match_kind(&p.kind))
        });
        if !has_severed {
            return Err(format!("You have no severed {kind} to fit the {name} on."));
        }
    }
    if let Some(effect) = &def.on_use
        && effect.regrow_limb
    {
        let order = {
            let reg = world.resource::<ContentRegistry>();
            world
                .get::<Cultivation>(actor)
                .and_then(|c| reg.realms.get(&c.realm))
                .map_or(0, |r| r.order)
        };
        if order < 3 {
            return Err("Regrowing severed flesh requires Core Formation or higher cultivation.".to_string());
        }
        let needs_regrowth = world.get::<Body>(actor).is_some_and(|b| {
            b.parts.iter().any(|p| p.condition == PartCondition::Severed || p.name.starts_with("prosthetic "))
        });
        if !needs_regrowth {
            return Err("You have no severed limbs or ruined meridians in need of rebirth.".to_string());
        }
    }
    if let Some(method) = &def.teaches_method
        && world.get::<Cultivation>(actor).is_some_and(|c| c.method.as_ref() == Some(method))
        && def.teaches_technique.is_none()
    {
        return Err(format!("You already practise the method in the {name}."));
    }
    if def.id == "bronze_auxiliary_arm" {
        let ok = world.get::<crate::species::NonHumanState>(actor).is_some_and(|s| {
            s.species == crate::species::PlayableSpecies::BronzeAutomaton && s.extra_arms_installed < 2
        });
        if !ok {
            return Err("Only a Sundered Bronze Automaton with fewer than 6 arms can attach another bronze war-arm.".to_string());
        }
    }
    if let Some(technique) = &def.teaches_technique
        && world.get::<Techniques>(actor).is_some_and(|t| t.0.contains(technique))
        && def.teaches_method.is_none()
    {
        return Err(format!("You already know the technique in the {name}."));
    }
    if let (Some(method), Some(technique)) = (&def.teaches_method, &def.teaches_technique)
        && world.get::<Cultivation>(actor).is_some_and(|c| c.method.as_ref() == Some(method))
        && world.get::<Techniques>(actor).is_some_and(|t| t.0.contains(technique))
    {
        return Err(format!("You have already learned everything in the {name}."));
    }
    if (def.teaches_method.is_some() || def.teaches_technique.is_some()) && world.get::<Cultivation>(actor).is_none() {
        return Err(format!("The {name} is gibberish to you."));
    }
    if def.talisman_technique.is_some() && crate::sealing::is_suppressed_by_sealing_array_ref(world, actor) {
        return Err("Sealing Array runes lock surrounding space and suppress talismans!".to_string());
    }
    if def.on_use.is_none()
        && def.teaches_method.is_none()
        && def.teaches_technique.is_none()
        && def.deploys_formation.is_none()
        && def.plants_herb.is_none()
        && def.deploys_puppet.is_none()
        && def.talisman_technique.is_none()
        && !def.enshrines_tablet
        && !def.grafts_organ
        && !matches!(def.id.as_str(), "tianji_jade_scroll" | "cursed_estate_box" | "foot_massage_manual" | "jianghu_tabloid")
        && !(matches!(def.id.as_str(), "hallucinogenic_pill_slag" | "qilin_manure_fuel")
            && world
                .get::<crate::destiny::DestinyFate>(actor)
                .is_some_and(|f| f.has_flaw("hungry_furnace")))
        && world.get::<ItemInstance>(item).is_none_or(|i| i.inscribed_art.is_none() && i.furniture_def.is_none())
        && world.get::<Charges>(item).is_none_or(|c| c.0 == 0)
    {
        return Err(format!("The {name} is empty."));
    }
    Ok(())
}

/// Change HP by `amount` (clamped to 0..=max). Returns the actual change.
fn adjust_health(world: &mut World, actor: Entity, amount: i32) -> i32 {
    let Some(mut health) = world.get_mut::<Health>(actor) else { return 0 };
    let before = health.current;
    health.current = (health.current + amount).min(health.max);
    let change = health.current - before;
    if health.current <= 0 {
        world.resource_mut::<EventQueue>().push(SimEvent::Died { entity: actor, killer: None });
    }
    change
}

fn health_note(change: i32) -> String {
    match change {
        0 => String::new(),
        c if c > 0 => format!(" (+{c} HP)"),
        c => format!(" ({c} HP)"),
    }
}

pub fn handle_used(world: &mut World, actor: Entity, item: Entity) {
    if validate_use(world, actor, item).is_err() {
        return;
    }
    let def = item_def(world, item).cloned().expect("validated");
    let (who, is_player) = label(world, actor);
    let name = def.name.clone();

    if matches!(def.id.as_str(), "hallucinogenic_pill_slag" | "qilin_manure_fuel")
        && world
            .get::<crate::destiny::DestinyFate>(actor)
            .is_some_and(|f| f.has_flaw("hungry_furnace"))
    {
        if let Some(mut q) = world.get_mut::<Qi>(actor) {
            q.current = (q.current + 12).min(q.max);
        }
        crate::persona_stats::adjust_hygiene(world, actor, -5);
        push_log_seen(
            world,
            &[actor],
            format!(
                "{} crunches the {name} like toasted chestnuts (+12 Qi, -5 Hygiene).",
                capitalize(&who)
            ),
        );
        consume(world, actor, item);
        return;
    }

    if let Some(effect) = def.on_use {
        let sp = crate::species::species_of(world, actor);
        let mut dulled = false;
        let mut resist_pct = 100i32;
        if def.pill_toxicity > 0
            && world.get::<Cultivation>(actor).is_some()
            && sp != crate::species::PlayableSpecies::BronzeAutomaton
            && !crate::ascension_paths::tixiu_incinerates_poison_and_possession(world, actor)
        {
            let tox_now = world.get::<PillToxicity>(actor).map_or(0, |t| t.0);
            let tox_cap = 50 + crate::natal_alchemy::alchemical_toxicity_threshold_bonus(world, actor);
            if tox_now >= tox_cap {
                dulled = true;
            }
            let resist = crate::skills::skill_level(world, actor, crate::skills::SkillId::PoisonStomach) as u32 / 2;
            let raw_added = def.pill_toxicity.saturating_sub(resist).max(1);
            let added = if world
                .get::<crate::persona_stats::PersonaStats>(actor)
                .is_some_and(|s| s.constitution >= 85)
            {
                (raw_added * 70 / 100).max(1)
            } else {
                raw_added
            };
            let new_tox = tox_now + added;
            match world.get_mut::<PillToxicity>(actor) {
                Some(mut t) => t.0 = new_tox,
                None => {
                    world.entity_mut(actor).insert(PillToxicity(new_tox));
                }
            }
            if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
                let prior = cult.pill_repeats.get(&def.id).copied().unwrap_or(0);
                resist_pct = match prior {
                    0 | 1 => 100,
                    2 | 3 => 75,
                    4..=6 => 50,
                    _ => 25,
                };
                cult.pill_repeats.insert(def.id.clone(), prior.saturating_add(1));
            }
            crate::skills::practice(world, actor, crate::skills::SkillId::PoisonStomach, 1);
            if new_tox >= 80 && tox_now < 80 {
                crate::mishaps::apply_mishap_from_strain(world, actor);
                push_log_seen(world, &[actor], "Pill toxicity overload! Stray medicinal fumes scramble your meridians.");
            }
            if new_tox >= 95 && world.resource_mut::<crate::rng::SimRng>().chance(35) {
                let pick = ["qi_leak", "crimson_qi_fever"].into_iter().find(|mid| {
                    world
                        .get::<Mutations>(actor)
                        .is_none_or(|m| !m.0.iter().any(|x| x == mid))
                });
                if let Some(mid) = pick {
                    crate::cultivation::apply_mutation(world, actor, mid);
                }
            }
        }
        let scale_pill = |val: i32| -> i32 {
            if val <= 0 {
                val
            } else {
                let mut pct = if dulled { resist_pct / 2 } else { resist_pct };
                if sp == crate::species::PlayableSpecies::BronzeAutomaton && def.category == crate::content::ItemCategory::Pill {
                    pct = (pct / 2).max(25);
                } else if sp == crate::species::PlayableSpecies::SpiritBeast && matches!(def.id.as_str(), "beast_core" | "lingzhi") {
                    pct = pct * 3 / 2;
                }
                ((val * pct + 50) / 100).max(1)
            }
        };
        let eff_heal = scale_pill(effect.heal);
        let eff_qi = scale_pill(effect.qi);
        let eff_bt = scale_pill(effect.breakthrough_bonus);
        let eff_body = scale_pill(effect.body_exp as i32).max(0) as u32;
        let eff_soul = scale_pill(effect.soul_exp as i32).max(0) as u32;
        let change = adjust_health(world, actor, eff_heal);
        let qi_gained = if eff_qi != 0 {
            world.get_mut::<Qi>(actor).map_or(0, |mut q| {
                let before = q.current;
                q.current = (q.current + eff_qi).clamp(0, q.max);
                q.current - before
            })
        } else {
            0
        };
        if eff_bt != 0
            && let Some(mut cult) = world.get_mut::<Cultivation>(actor)
        {
            cult.breakthrough_aid = (cult.breakthrough_aid + eff_bt).clamp(-25, 35);
        }
        let mut repaired = 0;
        if effect.repair > 0 {
            let gear: Vec<Entity> = world.get::<Body>(actor).map(|b| b.equipped().collect()).unwrap_or_default();
            for piece in gear {
                if let Some(mut inst) = world.get_mut::<ItemInstance>(piece)
                    && let Some(d) = inst.durability.as_mut()
                {
                    let before = d.current;
                    d.current = (d.current + effect.repair).min(d.max);
                    repaired += d.current - before;
                }
            }
        }
        let verb_text = if is_player { effect.verb.clone() } else { format!("{}s", effect.verb) };
        let mut text = format!("{} {verb_text} the {name}.", capitalize(&who));
        if is_player && let Some(msg) = &effect.message {
            text.push(' ');
            text.push_str(msg);
        }
        text.push_str(&health_note(change));
        if qi_gained > 0 {
            text.push_str(&format!(" (+{qi_gained} qi)"));
        }
        if repaired > 0 {
            text.push_str(&format!(" (+{repaired} durability)"));
        }
        if def.id == "land_deed" {
            crate::dongfu::grant_deed_for_current_parcel(world);
        } else if def.id == "spirit_gourd_item" {
            if let Some(mut cs) = world.get_resource_mut::<crate::chaos::ChaosState>() {
                cs.pending_gourd_toggle = true;
            } else {
                world.insert_resource(crate::chaos::ChaosState {
                    pending_gourd_toggle: true,
                    ..Default::default()
                });
            }
            text.push_str(" (You step across the misty threshold of the Spirit Gourd.)");
        } else if def.id == "huaxing_veil_pill"
            && let Some(mut st) = world.get_mut::<crate::species::NonHumanState>(actor)
        {
            st.disguise_turns = st.disguise_turns.max(120);
        } else if def.id == "bronze_auxiliary_arm" {
            let _ = crate::sim::Simulation::install_bronze_arm(world, actor);
        } else if def.id == "nine_turn_nirvana_pill" {
            let rebuilt = crate::meridians::restore_shattered_dantian(world, actor);
            crate::persona_stats::grow_persona_stat(
                world,
                actor,
                crate::persona_stats::PersonaAttr::Fortune,
                2,
                "re-weaving a shattered dantian with Nirvana Elixir",
            );
            crate::skills::practice(world, actor, crate::skills::SkillId::QiControl, 3);
            if rebuilt {
                text.push_str(" (Lower Dantian reborn pristine!)");
            }
            if is_player
                && let Some(mut q) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>()
            {
                q.push_scene(crate::scene_popups::ScenePopupData {
                    kind: "dantian_restored".to_string(),
                    icon: "qi".to_string(),
                    title: "Miracle Dantian Reborn: Nirvana Lotus".to_string(),
                    subtitle: "Route 2 · Heaven-Grade Self-Refined Elixir".to_string(),
                    flavor: "Nine petals of golden lotus flame spin inside your abdomen, spinning a spotless new sea of qi out of ashes.".to_string(),
                    lines: vec![
                        "Lower Dantian: Restored to 100% Pristine".to_string(),
                        "Meridians & Mind: +4 mended · -25 Heart Demon".to_string(),
                        "Karma Penalty: None (0 Toxicity)".to_string(),
                        "Persona Bonus: +2 Fortune · +3 Qi Control EXP".to_string(),
                    ],
                    badges: vec!["Dantian Reborn".to_string(), "Route 2: Elixir".to_string()],
                });
            }
        } else if def.id == "crimson_dantian_usurper_pill" {
            let rebuilt = crate::meridians::restore_shattered_dantian(world, actor);
            crate::cultivation::add_heart_demon(world, actor, 30, -35);
            if let Some(mut ps) = world.get_mut::<crate::persona_stats::PersonaStats>(actor) {
                ps.sanity = ps.sanity.saturating_sub(15).max(5);
            }
            if rebuilt {
                text.push_str(" (Blood-forged Lower Dantian hollowed! +30 Heart Demon, -35 Karma, -15 Sanity)");
            }
            if is_player
                && let Some(mut q) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>()
            {
                q.push_scene(crate::scene_popups::ScenePopupData {
                    kind: "dantian_restored".to_string(),
                    icon: "body".to_string(),
                    title: "Forbidden Dantian Forged in Blood".to_string(),
                    subtitle: "Route 3 · Demonic Usurper Pill".to_string(),
                    flavor: "Scarlet marrow boils like caged lightning, violently tearing open a jagged, blood-stained vessel in your abdomen.".to_string(),
                    lines: vec![
                        "Lower Dantian: Re-forged (Blood-Stained)".to_string(),
                        "Backlash: +30 Heart Demon · -35 Karma".to_string(),
                        "Mind Toll: -15 Sanity · +25 Pill Toxicity".to_string(),
                        "Side Gain: +25 Body-Tempering Crucible".to_string(),
                    ],
                    badges: vec!["Dantian Reborn".to_string(), "Route 3: Demonic".to_string()],
                });
            }
        }
        if is_player {
            crate::tutorial::mark_ch1_step(world, crate::tutorial::BIT_LOOT_PILL);
        }
        let mended = if effect.mend_meridians > 0 { crate::meridians::mend(world, actor, effect.mend_meridians) } else { Vec::new() };
        for (part, condition) in &mended {
            text.push_str(&format!(" ({part} {})", condition.label()));
        }
        if effect.mend_meridians > 0 && mended.is_empty() && is_player {
            text.push_str(" Your meridians were already whole.");
        }
        let mended_limbs = if effect.mend_limb > 0 { crate::meridians::mend_limbs(world, actor, effect.mend_limb) } else { Vec::new() };
        for (part, _) in &mended_limbs {
            text.push_str(&format!(" ({part} healed)"));
        }
        if let Some(kind) = &effect.prosthetic_kind
            && let Ok(part_name) = crate::meridians::fit_prosthetic(world, actor, kind)
        {
            text.push_str(&format!(" ({part_name} fitted!)"));
        }
        if effect.regrow_limb
            && let Ok(part_name) = crate::meridians::regrow_severed_limb(world, actor)
        {
            text.push_str(&format!(" ({part_name} regrown!)"));
        }
        if effect.clear_heart_demon > 0
            && let Some(mut cult) = world.get_mut::<Cultivation>(actor)
        {
            let cleared = cult.heart_demon.min(effect.clear_heart_demon);
            cult.heart_demon -= cleared;
            if cleared > 0 {
                text.push_str(&format!(" (-{cleared} heart demon)"));
            }
        }
        if effect.cure_deviation {
            world.entity_mut(actor).remove::<QiMishap>();
            if let Some(mut tox) = world.get_mut::<PillToxicity>(actor) {
                tox.0 = tox.0.saturating_sub(25);
            }
            if let Some(purged) = crate::cultivation::purge_harmful_mutation(world, actor, None) {
                text.push_str(&format!(" (purged {purged})"));
            } else {
                text.push_str(" (qi channels purified)");
            }
        } else if def.id == "soul_cleansing_incense" && world.get::<QiMishap>(actor).is_some() {
            world.entity_mut(actor).remove::<QiMishap>();
            text.push_str(" (qi mishap calmed)");
        }
        if eff_body > 0 {
            crate::cultivation::gain_body_exp(world, actor, eff_body);
            crate::persona_stats::grow_persona_stat(
                world,
                actor,
                crate::persona_stats::PersonaAttr::Constitution,
                1,
                "body-tempering nourishment",
            );
        }
        if eff_soul > 0 {
            crate::cultivation::gain_soul_exp(world, actor, eff_soul);
        }
        if resist_pct < 100 {
            text.push_str(&format!(" (Pill resistance: {resist_pct}% efficacy)"));
        }
        if dulled {
            text.push_str(" (Pill toxicity halves its potency!)");
        }
        push_log_seen(world, &[actor], text);
        if is_player {
            if matches!(def.id.as_str(), "soul_cleansing_incense" | "aged_spirit_wine") {
                crate::skills::activate_tea_incense_buff(world, actor, 120);
            }
            if def.id == "jade_guqin_zither" {
                let extra = crate::skills::trigger_guqin_effect(world, actor);
                push_log_seen(world, &[actor], extra);
                return;
            }
            if matches!(
                def.id.as_str(),
                "meat_bun" | "spirit_carp" | "golden_whisker_catfish" | "braised_spirit_carp" | "ginseng_beast_broth"
            ) {
                crate::sect_politics::record_monastic_precept_breach(world, actor, "breaking the vegetarian vow");
                if world.get::<ItemInstance>(item).is_some_and(|i| i.nether_glazed) {
                    if let Some(mut q) = world.get_mut::<Qi>(actor) {
                        q.current = (q.current + 35).min(q.max.max(q.current + 35));
                    }
                    if let Some(pos) = world.get::<GridPos>(actor).copied() {
                        for dir in [crate::grid::Direction::N, crate::grid::Direction::E, crate::grid::Direction::W] {
                            let np = pos.step(dir);
                            if world.resource::<crate::grid::TileMap>().is_walkable(np) {
                                crate::surfaces::place_surface(world, np, crate::surfaces::SurfaceKind::Fire, Some(4));
                            }
                        }
                    }
                    push_log_seen(
                        world,
                        &[actor],
                        "You bite into the Screaming Nether-Glazed Bun (+35 Qi) and belch a roaring cone of nether-fire!",
                    );
                }
            } else if def.id == "aged_spirit_wine" {
                crate::persona_stats::adjust_intoxication(world, actor, 35);
                crate::sect_politics::record_monastic_precept_breach(world, actor, "drinking spirit wine");
            }
        }
        if effect.consumed && !matches!(def.id.as_str(), "jade_guqin_zither" | "spirit_gourd_item") {
            consume(world, actor, item);
        }
        return;
    }

    if let Some(form_id) = &def.deploys_formation
        && let Ok(fname) = crate::crafts::deploy_formation(world, actor, form_id)
    {
        if form_id == "lightning_rod_array"
            && let Some(pos) = world.get::<GridPos>(actor).copied()
        {
            if world.get_resource::<crate::chaos::ChaosState>().is_none() {
                world.insert_resource(crate::chaos::ChaosState::default());
            }
            let mut cs = world.resource_mut::<crate::chaos::ChaosState>();
            if !cs.planted_rods.contains(&(pos.x, pos.y)) {
                cs.planted_rods.push((pos.x, pos.y));
            }
        }
        push_log_seen(world, &[actor], format!("{} plants the {name}, anchoring a {fname}!", capitalize(&who)));
        consume(world, actor, item);
        return;
    }
    if let Some(herb_id) = &def.plants_herb
        && let Ok(hname) = crate::crafts::plant_crop(world, actor, herb_id)
    {
        push_log_seen(world, &[actor], format!("{} sows {hname} seeds into the earth.", capitalize(&who)));
        consume(world, actor, item);
        return;
    }
    if let Some(puppet_id) = &def.deploys_puppet
        && let Ok(pname) = crate::crafts::deploy_puppet(world, actor, puppet_id)
    {
        push_log_seen(world, &[actor], format!("{} activates the {name}; a {pname} steps upright!", capitalize(&who)));
        consume(world, actor, item);
        return;
    }
    if let Some(tech_id) = &def.talisman_technique {
        crate::cultivation::fire_talisman_technique(world, actor, tech_id);
        consume(world, actor, item);
        return;
    }
    if def.enshrines_tablet
        && let Ok(anc_name) = crate::oaths::enshrine_spirit_tablet(world, actor)
    {
        push_log_seen(world, &[actor], format!("{} enshrines an Ancestral Spirit Tablet for {anc_name}!", capitalize(&who)));
        consume(world, actor, item);
        return;
    }
    if def.grafts_organ && crate::organs::apply_graft_organ(world, actor, item) {
        consume(world, actor, item);
        return;
    }
    if def.id == "tianji_jade_scroll" {
        let rev = crate::tianji_scrolls::decrypt_with_jade_booklet(world);
        push_log_seen(
            world,
            &[actor],
            format!("{} unrolls the Tianji Jade Booklet, {rev} hidden roll entries decrypted!", capitalize(&who)),
        );
        if world.get::<DirectPlayerControl>(actor).is_some()
            && let Some(mut pq) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>()
        {
            pq.push_toast(format!("Tianji Scroll decrypted {rev} entries!"), "gold");
        }
        consume(world, actor, item);
        return;
    }
    if crate::dao_creation::handle_inscribed_slip_used(world, actor, item) {
        return;
    }
    if let Some((fdef_id, mat_id)) = world
        .get::<ItemInstance>(item)
        .and_then(|i| i.furniture_def.clone().map(|fd| (fd, i.material_id.clone())))
        && let Some(ppos) = world.get::<GridPos>(actor).copied()
    {
        let spot = Direction::ALL
            .into_iter()
            .map(|d| ppos.step(d))
            .find(|&p| world.resource::<TileMap>().is_walkable(p) && !world.iter_entities().any(|e| e.get::<GridPos>() == Some(&p) && e.contains::<PlacedFurniture>()))
            .unwrap_or(ppos);
        if crate::furniture::spawn_furniture(world, &fdef_id, mat_id.as_deref(), spot, None, false, None).is_some() {
            let fname = world.resource::<ContentRegistry>().furniture.get(&fdef_id).map_or(fdef_id.as_str(), |f| f.name.as_str()).to_string();
            push_log_seen(world, &[actor], format!("{} assembles the {fname} at ({}, {})!", capitalize(&who), spot.x, spot.y));
            if is_player {
                crate::tutorial::mark_milestone(world, crate::tutorial::MS_ARCHITECT_OR_KIT);
            }
            consume(world, actor, item);
            return;
        }
    }

    if def.id == "cursed_estate_box" {
        let _ = crate::wacky_mini::crack_estate_box_on_world(world, actor, item);
        return;
    }
    if def.id == "foot_massage_manual" {
        crate::skills::practice(world, actor, crate::skills::SkillId::Herbalism, 2);
        if is_player {
            crate::titles_epithets::award_player_epithet(world, "gullible_junior");
        }
        push_log_seen(
            world,
            &[actor],
            format!(
                "{} studies Nine-Yang Foot-Massage Notes: zero sword art, immaculate plantar diagrams (+Medicine practice).",
                capitalize(&who)
            ),
        );
        consume(world, actor, item);
        return;
    }
    if def.id == "jianghu_tabloid" {
        crate::skills::practice(world, actor, crate::skills::SkillId::SilverTongue, 2);
        let top = world
            .get_resource::<crate::wacky_mini::WackyMiniState>()
            .and_then(|wm| wm.tabloid_headlines.first().map(|s| format!("{}: {}", s.title, s.body)))
            .unwrap_or_else(|| "Fresh ink full of wild teahouse rumors!".to_string());
        push_log_seen(world, &[actor], format!("{} reads the tabloid: {top}", capitalize(&who)));
        return;
    }

    // Manuals and technique scrolls.
    if def.teaches_method.is_some() || def.teaches_technique.is_some() {
        if is_player {
            crate::skills::grant_inspiration(world, actor, 180);
        }
        let reg = world.resource::<ContentRegistry>();
        let method = def.teaches_method.as_ref().and_then(|m| reg.methods.get(m)).cloned();
        let technique = def.teaches_technique.as_ref().and_then(|t| reg.techniques.get(t)).cloned();
        let study = if is_player { "study" } else { "studies" };
        let who = capitalize(&who);
        if let Some(method) = method
            && world.get::<Cultivation>(actor).is_some_and(|c| c.method.as_ref() != Some(&method.id))
        {
            if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
                cult.method = Some(method.id.clone());
            }
            push_log_seen(
                world,
                &[actor],
                format!("{who} {study} the {name}. Its {} replaces the old breathing ({} element).", method.name, method.element.label()),
            );
            crate::cultivation::gain_soul_exp(world, actor, 10);
            crate::persona_stats::grow_persona_stat(
                world,
                actor,
                crate::persona_stats::PersonaAttr::Wit,
                1,
                "studying a cultivation scripture",
            );
        }
        if let Some(technique) = technique
            && !world.get::<Techniques>(actor).is_some_and(|t| t.0.contains(&technique.id))
        {
            match world.get_mut::<Techniques>(actor) {
                Some(mut known) => known.0.push(technique.id.clone()),
                None => {
                    world.entity_mut(actor).insert(Techniques(vec![technique.id.clone()]));
                }
            }
            let learn = if is_player { "learn" } else { "learns" };
            push_log_seen(world, &[actor], format!("{who} {study} the {name} and {learn} {}!", technique.name));
            crate::cultivation::gain_soul_exp(world, actor, 10);
            crate::persona_stats::grow_persona_stat(
                world,
                actor,
                crate::persona_stats::PersonaAttr::Wit,
                1,
                "comprehending a martial technique",
            );
        }
        if is_player {
            crate::tutorial::mark_ch1_step(world, crate::tutorial::BIT_LOOT_PILL);
        }
        return;
    }

    // Drinking one charge of the contained liquid.
    let liquid_id = def.liquid.clone().expect("validated container");
    let liquid = world.resource::<ContentRegistry>().materials.get(&liquid_id).cloned().expect("validated liquid");
    let drink = liquid.drink.clone().expect("validated drinkable");
    if let Some(mut charges) = world.get_mut::<Charges>(item) {
        charges.0 -= 1;
    }
    let change = adjust_health(world, actor, drink.heal);
    let verb_text = if is_player { "drink" } else { "drinks" };
    let mut text = format!("{} {verb_text} {} from the {name}.", capitalize(&who), liquid.name);
    if is_player && let Some(msg) = &drink.message {
        text.push(' ');
        text.push_str(msg);
    }
    text.push_str(&health_note(change));
    push_log_seen(world, &[actor], text);
}

/// Remove a used-up item from its holder and the world.
fn consume(world: &mut World, actor: Entity, item: Entity) {
    if let Some(part) = equipped_on(world, actor, item)
        && let Some(mut body) = world.get_mut::<Body>(actor)
    {
        body.parts[part].equipped = None;
    }
    remove_from_inventory(world, actor, item);
    if let Ok(e) = world.get_entity_mut(item) {
        e.despawn();
    }
}

// ---------------------------------------------------------------------------
// Throwing
// ---------------------------------------------------------------------------

fn validate_throw(world: &World, actor: Entity, item: Entity, target: GridPos) -> Result<(), String> {
    let name = item_name(world, item);
    if !holds(world, actor, item) {
        return Err("You don't have that.".to_string());
    }
    if crate::storage_stacking::item_locked(world, item) {
        return Err("That item is [LOCKED]. Unlock it before throwing.".to_string());
    }
    let Some(from) = world.get::<GridPos>(actor).copied() else { return Err("You can't throw from here.".to_string()) };
    if target == from {
        return Err("You need to throw it somewhere else.".to_string());
    }
    let range = item_def(world, item).map_or(1, |d| d.throw_range);
    if from.chebyshev(target) > range {
        return Err(format!("That's too far to throw the {name} (range {range})."));
    }
    let sees = world.get::<Viewshed>(actor).is_some_and(|v| v.visible.contains(target));
    if !sees {
        return Err("You can't see that spot.".to_string());
    }
    Ok(())
}

/// Fly along the line toward `target`; stop at the first creature (attempting a hit) or wall.
pub fn handle_thrown(world: &mut World, actor: Entity, item: Entity, target: GridPos) {
    if validate_throw(world, actor, item, target).is_err() {
        return;
    }
    let from = world.get::<GridPos>(actor).copied().expect("validated");
    // Detach from the thrower.
    if let Some(part) = equipped_on(world, actor, item)
        && let Some(mut body) = world.get_mut::<Body>(actor)
    {
        body.parts[part].equipped = None;
    }
    remove_from_inventory(world, actor, item);

    let def = item_def(world, item).cloned().expect("validated");
    let (who, is_player) = label(world, actor);
    let blockers: Vec<(Entity, GridPos)> = {
        let mut q = world.query_filtered::<(Entity, &GridPos), (With<BlocksMovement>, Without<Dead>)>();
        q.iter(world).filter(|(e, _)| *e != actor).map(|(e, p)| (e, *p)).collect()
    };

    let mut landing = from;
    let mut struck = None;
    for cell in crate::grid::TileMap::line(from, target) {
        if !world.resource::<crate::grid::TileMap>().is_walkable(cell) {
            break;
        }
        landing = cell;
        if let Some((victim, _)) = blockers.iter().find(|(_, p)| *p == cell) {
            struck = Some(*victim);
            break;
        }
    }

    let verb = if is_player { "throw" } else { "throws" };
    push_log_seen(world, &[actor], format!("{} {verb} the {}.", capitalize(&who), def.name));

    if let Some(fe) = crate::tactical_realms::setpiece_at(world, landing) {
        let _ = crate::tactical_realms::trigger_dungeon_setpiece(world, actor, fe, None);
    }

    if def.id == "qilin_manure_fuel" {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let cp = GridPos::new(landing.x + dx, landing.y + dy);
                if world.resource::<crate::grid::TileMap>().in_bounds(cp) {
                    crate::surfaces::place_surface(world, cp, crate::surfaces::SurfaceKind::Fire, Some(5));
                }
            }
        }
        if let Some(victim) = struck {
            crate::oaths::check_direct_harm_oath_violation(world, actor, victim);
            crate::systems::provoke_on_attack(world, actor, victim);
            world.resource_mut::<EventQueue>().push(SimEvent::Damage {
                target: victim,
                source: Some(actor),
                amount: 16,
            });
        }
        push_log_seen(
            world,
            &[actor],
            "BOOM! Fiery Qilin Manure erupts in blazing alchemy fire!",
        );
        if let Ok(ent) = world.get_entity_mut(item) {
            ent.despawn();
        }
        return;
    }

    if def.id == "bottled_meng_po_soup"
        && let Some(victim) = struck
    {
        let (victim_name, _) = label(world, victim);
        if let Ok(mut vem) = world.get_entity_mut(victim) {
            vem.remove::<HostileAi>().insert(NeutralAi);
        }
        if let Some(nid) = world.get::<crate::nemesis::NemesisMark>(victim).map(|m| m.0)
            && let Some(mut nb) = world.get_resource_mut::<crate::nemesis::NemesisBoard>()
            && let Some(rec) = nb.records.iter_mut().find(|r| r.id == nid)
        {
            rec.grudge = 0;
            rec.knows_player = false;
        }
        crate::social::remember(world, victim, actor, "shared mysterious amnesia tea", 20, false);
        push_log_seen(
            world,
            &[actor, victim],
            format!(
                "Splash! {victim_name} blinks away decades of vengeance: 'Fellow Daoist, have we met? Care for tea and noodles?'"
            ),
        );
        if let Ok(ent) = world.get_entity_mut(item) {
            ent.despawn();
        }
        return;
    }

    if let Some(victim) = struck {
        if def.tames_beast {
            if crate::crafts::try_tame_beast(world, actor, victim) {
                if let Ok(ent) = world.get_entity_mut(item) {
                    ent.despawn();
                }
                return;
            }
            place_on_ground(world, item, landing);
            return;
        }
        crate::oaths::check_direct_harm_oath_violation(world, actor, victim);
        crate::systems::provoke_on_attack(world, actor, victim);
        let is_star_iron = def.id == "heavenfall_star_iron";
        let in_titan_gravity = world
            .get_resource::<crate::immortal::ImmortalState>()
            .is_some_and(|imm| imm.current_world == "star_iron_battlefield");
        let gravity_bonus = if in_titan_gravity && (is_star_iron || crate::species::equip_is_metal(world, item)) {
            8i64
        } else {
            0i64
        };
        let pierce = if is_star_iron {
            Some(crate::weiya::WeiyaPierceSource::EnvironmentalCataclysm)
        } else {
            crate::weiya::weapon_or_item_pierces_weiya(world, item)
        };
        let is_talisman = def.id.contains("talisman");
        let ins_lv = if is_talisman {
            crate::skills::skill_level(world, actor, crate::skills::SkillId::TalismanInscription) as i32
        } else {
            0
        };
        let hw_lv = crate::skills::skill_level(world, actor, crate::skills::SkillId::HiddenWeapons) as i32;
        let innate_half = crate::cultivation::innate_attack_bonus(world, actor) as i64 / 2;
        let accuracy = (world.get::<Combat>(actor).map_or(50, |c| c.accuracy) as i32 + hw_lv * 2 + ins_lv * 2).clamp(5, 100) as u32;
        let damage = if is_star_iron {
            IntRange { min: 140, max: 185 }
        } else {
            def.thrown_damage.unwrap_or(IntRange { min: 0, max: 1 })
        };
        let armor = total_armor(world, victim) as i64;
        let (hit, pre_armor, post_armor) = {
            let mut rng = world.resource_mut::<crate::rng::SimRng>();
            let hit = is_star_iron || rng.chance(accuracy);
            let pre = rng.range_inclusive(damage.min, damage.max) as i64 + (hw_lv / 2) as i64 + (ins_lv / 2) as i64 + innate_half + gravity_bonus;
            let post = (pre - armor).clamp(0, i32::MAX as i64) as i32;
            (hit, pre.clamp(0, i32::MAX as i64) as i32, post)
        };
        let amount = if hit && (post_armor > 0 || pre_armor > 0) {
            crate::weiya::resolve_combat_weiya(world, actor, victim, post_armor, pre_armor, pierce).0
        } else {
            post_armor
        };
        let (victim_name, _) = label(world, victim);
        if is_talisman
            && let Some(from_p) = world.get::<GridPos>(actor).copied()
            && let Some(to_p) = world.get::<GridPos>(victim).copied()
            && let Some(mut pq) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>()
        {
            let motif = if def.id.contains("thunder") { "jagged_lightning" } else { "ink_seal" };
            let col = if def.id.contains("thunder") { 30 } else { def.palette_index.0 };
            pq.push_vfx(crate::scene_popups::VfxEvent::Beam {
                from_x: from_p.x,
                from_y: from_p.y,
                to_x: to_p.x,
                to_y: to_p.y,
                motif: motif.to_string(),
                color_slot: col,
            });
            pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                cx: to_p.x,
                cy: to_p.y,
                cells: vec![(to_p.x, to_p.y)],
                motif: motif.to_string(),
                color_slot: col,
                shockwave: def.id.contains("thunder"),
            });
        }
        if !hit {
            push_log_seen(world, &[actor, victim], format!("The {} misses {victim_name}.", def.name));
        } else if amount == 0 {
            push_log_seen(world, &[actor, victim], format!("The {} bounces off {victim_name}.", def.name));
        } else {
            crate::skills::practice(world, actor, crate::skills::SkillId::HiddenWeapons, 1);
            if is_talisman {
                crate::skills::practice(world, actor, crate::skills::SkillId::TalismanInscription, 1);
            }
            push_log_seen(world, &[actor, victim], format!("The {} hits {victim_name} for {amount} damage.", def.name));
            world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: victim, source: Some(actor), amount });
        }
    }
    place_on_ground(world, item, landing);
}
