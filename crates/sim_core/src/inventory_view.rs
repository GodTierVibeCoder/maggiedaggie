//! Read-only item / inventory views for UIs, plus helpers on [`Simulation`].

use crate::components::{Body, DirectPlayerControl, Inventory, StableId};
use crate::content::{IntRange, ItemCategory};
use crate::grid::GridPos;
use crate::items;
use crate::sim::Simulation;
use bevy_ecs::prelude::*;

#[derive(Debug, Clone, PartialEq)]
pub struct ItemView {
    pub entity: Entity,
    pub id: StableId,
    pub name: String,
    pub glyph: char,
    pub palette_index: u8,
    pub category: ItemCategory,
    pub weight: f32,
    /// Body-part kind it equips on, if any.
    pub equip: Option<String>,
    pub damage: Option<IntRange>,
    pub armor: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EquipSlotView {
    pub part_name: String,
    pub kind: String,
    pub item: Option<ItemView>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InventoryView {
    /// One entry per body part, in body order.
    pub equipped: Vec<EquipSlotView>,
    pub carried: Vec<ItemView>,
    pub weight: f32,
    pub capacity: f32,
    pub armor: i32,
    /// Name and damage of the weapon used for attacks (`None` = natural attack).
    pub weapon: Option<(String, IntRange)>,
}

impl Simulation {
    pub fn item_view(&self, item: Entity) -> Option<ItemView> {
        let world = self.world();
        let def = items::item_def(world, item)?;
        let id = *world.get::<StableId>(item)?;
        Some(ItemView {
            entity: item,
            id,
            name: def.name.clone(),
            glyph: def.glyph,
            palette_index: def.palette_index.0,
            category: def.category,
            weight: def.weight,
            equip: def.equip.clone(),
            damage: def.damage,
            armor: def.armor,
        })
    }

    /// Equipment and carried items of a creature (`None` if it has neither a body nor an inventory).
    pub fn inventory(&self, creature: Entity) -> Option<InventoryView> {
        let world = self.world();
        let body = world.get::<Body>(creature);
        let inventory = world.get::<Inventory>(creature);
        if body.is_none() && inventory.is_none() {
            return None;
        }
        let equipped = body
            .map(|b| {
                b.parts
                    .iter()
                    .map(|p| EquipSlotView {
                        part_name: p.name.clone(),
                        kind: p.kind.clone(),
                        item: p.equipped.and_then(|e| self.item_view(e)),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let carried = inventory.map(|i| i.items.iter().filter_map(|e| self.item_view(*e)).collect()).unwrap_or_default();
        Some(InventoryView {
            equipped,
            carried,
            weight: items::carried_weight(world, creature),
            capacity: inventory.map_or(0.0, |i| i.capacity),
            armor: items::total_armor(world, creature),
            weapon: items::wielded_weapon(world, creature).map(|(_, name, dmg)| (name, dmg)),
        })
    }

    /// Items lying on a cell, by stable id.
    pub fn items_at(&mut self, pos: GridPos) -> Vec<ItemView> {
        let mut found: Vec<(StableId, Entity)> = self
            .world_mut()
            .query::<(Entity, &StableId, &GridPos, &crate::components::ItemKind)>()
            .iter(self.world())
            .filter(|(_, _, p, _)| **p == pos)
            .map(|(e, id, _, _)| (*id, e))
            .collect();
        found.sort();
        found.into_iter().filter_map(|(_, e)| self.item_view(e)).collect()
    }

    /// Whether `creature`'s body has a part this item can be equipped on.
    pub fn can_equip(&self, creature: Entity, item: Entity) -> bool {
        items::can_equip(self.world(), creature, item)
    }

    /// Plain-text description of an item, for inspect UIs.
    pub fn describe_item(&self, item: Entity) -> Vec<String> {
        let Some(view) = self.item_view(item) else { return vec!["Nothing.".to_string()] };
        let def = items::item_def(self.world(), item).expect("item_view implies a definition");
        let mut stats = vec![view.category.label().to_string(), format!("weight {:.1}", view.weight)];
        if let Some(d) = view.damage {
            stats.push(format!("damage {}-{}", d.min, d.max));
        }
        if view.armor != 0 {
            stats.push(format!("armor {}", view.armor));
        }
        if let Some(kind) = &view.equip {
            stats.push(format!("worn on: {kind}"));
        }
        let mut lines = vec![format!("{} ({})", view.name, stats.join(", "))];
        if !def.description.is_empty() {
            lines.push(def.description.clone());
        }
        lines
    }

    /// The first living player-controlled creature, if any.
    pub fn controlled_creature(&mut self) -> Option<Entity> {
        let player = self.player()?;
        let alive = self.world().get::<crate::components::Dead>(player).is_none();
        (alive && self.world().get::<DirectPlayerControl>(player).is_some()).then_some(player)
    }
}
