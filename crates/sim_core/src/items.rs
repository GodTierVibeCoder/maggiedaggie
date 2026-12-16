//! Items: pickup, drop, equip/unequip, carried weight, and equipment-derived combat stats.
//!
//! Item entities on the ground have a `GridPos`. Carried items have no `GridPos` and are
//! referenced from the carrier's [`Inventory`] or from a [`BodyPart`](crate::components::BodyPart).

use crate::components::*;
use crate::content::{ContentRegistry, IntRange, ItemDef};
use crate::events::{EventQueue, SimEvent};
use crate::grid::GridPos;
use crate::systems::{CurrentActor, TurnOutcome, capitalize, label, push_log};
use bevy_ecs::prelude::*;

/// Content definition of an item entity.
pub fn item_def(world: &World, item: Entity) -> Option<&ItemDef> {
    let kind = world.get::<ItemKind>(item)?;
    world.resource::<ContentRegistry>().items.get(&kind.0)
}

fn item_name(world: &World, item: Entity) -> String {
    world.get::<DisplayName>(item).map_or_else(|| "something".to_string(), |n| n.0.clone())
}

/// Total weight of everything `actor` carries or wears.
pub fn carried_weight(world: &World, actor: Entity) -> f32 {
    let carried = world.get::<Inventory>(actor).map(|i| i.items.clone()).unwrap_or_default();
    let worn: Vec<Entity> = world.get::<Body>(actor).map(|b| b.equipped().collect()).unwrap_or_default();
    carried.into_iter().chain(worn).filter_map(|e| item_def(world, e)).map(|d| d.weight).sum()
}

/// First equipped item with `damage`, in body-part order: `(weapon entity, name, damage)`.
pub fn wielded_weapon(world: &World, actor: Entity) -> Option<(Entity, String, IntRange)> {
    let body = world.get::<Body>(actor)?;
    body.equipped().find_map(|item| item_def(world, item).and_then(|d| d.damage.map(|dmg| (item, d.name.clone(), dmg))))
}

/// Natural armor plus the armor of every equipped item.
pub fn total_armor(world: &World, actor: Entity) -> i32 {
    let natural = world.get::<Combat>(actor).map_or(0, |c| c.armor);
    let worn: i32 = world
        .get::<Body>(actor)
        .map(|b| b.equipped().filter_map(|e| item_def(world, e)).map(|d| d.armor).sum())
        .unwrap_or(0);
    natural + worn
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

    let result = match action {
        Action::PickUp(item) => validate_pickup(world, actor, item).map(|_| SimEvent::ItemPickedUp { actor, item }),
        Action::Drop(item) => {
            if owns_in_inventory(world, actor, item) || equipped_on(world, actor, item).is_some() {
                Ok(SimEvent::ItemDropped { actor, item })
            } else {
                Err("You don't have that.".to_string())
            }
        }
        Action::Equip(item) => validate_equip(world, actor, item).map(|part| SimEvent::ItemEquipped { actor, item, part }),
        Action::Unequip(item) => match equipped_on(world, actor, item) {
            Some(_) => Ok(SimEvent::ItemUnequipped { actor, item }),
            None => Err("That isn't equipped.".to_string()),
        },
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
    let Some(inventory) = world.get::<Inventory>(actor) else {
        return Err("You can't carry anything.".to_string());
    };
    let load = carried_weight(world, actor);
    if load + def.weight > inventory.capacity {
        return Err(format!(
            "The {} is too heavy: you carry {load:.1} of {:.1} and it weighs {:.1}.",
            def.name, inventory.capacity, def.weight
        ));
    }
    Ok(())
}

fn validate_equip(world: &World, actor: Entity, item: Entity) -> Result<usize, String> {
    let name = item_name(world, item);
    if equipped_on(world, actor, item).is_some() {
        return Err(format!("The {name} is already equipped."));
    }
    if !owns_in_inventory(world, actor, item) {
        return Err("You don't have that.".to_string());
    }
    let Some(kind) = item_def(world, item).and_then(|d| d.equip.clone()) else {
        return Err(format!("You can't equip the {name}."));
    };
    world
        .get::<Body>(actor)
        .and_then(|b| b.slot_for(&kind))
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

fn place_on_ground(world: &mut World, item: Entity, pos: GridPos) {
    if let Ok(mut e) = world.get_entity_mut(item) {
        e.insert(pos);
    }
}

pub fn handle_picked_up(world: &mut World, actor: Entity, item: Entity) {
    if world.get::<GridPos>(item).is_none() {
        return;
    }
    world.entity_mut(item).remove::<GridPos>();
    add_to_inventory(world, actor, item);
    let (who, is_player) = label(world, actor);
    let name = item_name(world, item);
    push_log(world, format!("{} {} the {name}.", capitalize(&who), verb(is_player, "pick up", "picks up")));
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
    let (who, is_player) = label(world, actor);
    let name = item_name(world, item);
    push_log(world, format!("{} {} the {name}.", capitalize(&who), verb(is_player, "drop", "drops")));
}

pub fn handle_equipped(world: &mut World, actor: Entity, item: Entity, part: usize) {
    if !owns_in_inventory(world, actor, item) {
        return;
    }
    remove_from_inventory(world, actor, item);
    let Some(mut body) = world.get_mut::<Body>(actor) else { return };
    let Some(slot) = body.parts.get_mut(part) else { return };
    let previous = slot.equipped.replace(item);
    let part_name = slot.name.clone();

    let (who, is_player) = label(world, actor);
    let their = possessive(world, actor);
    if let Some(old) = previous {
        add_to_inventory(world, actor, old);
        let old_name = item_name(world, old);
        push_log(world, format!("{} {} the {old_name}.", capitalize(&who), verb(is_player, "put away", "puts away")));
    }
    let name = item_name(world, item);
    let text = if is_weapon(world, item) {
        format!("{} {} the {name} in {their} {part_name}.", capitalize(&who), verb(is_player, "wield", "wields"))
    } else {
        format!("{} {} the {name} on {their} {part_name}.", capitalize(&who), verb(is_player, "put", "puts"))
    };
    push_log(world, text);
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
    push_log(world, text);
}

/// Drop everything a creature carries or wears onto its cell (used on death).
pub fn drop_everything(world: &mut World, actor: Entity) {
    let Some(pos) = world.get::<GridPos>(actor).copied() else { return };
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
        place_on_ground(world, item, pos);
    }
}
