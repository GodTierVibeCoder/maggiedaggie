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
    /// Verb for using it ("eat", "drink", ...), if usable.
    pub use_verb: Option<String>,
    /// Remaining liquid charges, for containers.
    pub charges: Option<u32>,
    pub thrown_damage: Option<IntRange>,
    pub throw_range: i32,
    /// Name with quality prefix, refinement and broken state ("Fine rusted jian +1").
    pub display_name: String,
    /// Grade and sub-grade names, e.g. ("Spirit", "Low").
    pub grade: Option<(String, String)>,
    pub quality: Option<String>,
    /// Palette slot for the item's name color (from its quality).
    pub name_palette: Option<u8>,
    pub durability: Option<(u32, u32)>,
    pub refinement: u8,
    pub broken: bool,
    pub stolen_from: Option<String>,
    pub counterfeit: bool,
    pub counterfeit_exposed: bool,
    pub curio: Option<crate::proc_systems::ProceduralCurio>,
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
        let instance = world.get::<crate::components::ItemInstance>(item);
        let reg = self.content();
        let grade = instance.and_then(|i| {
            let g = reg.grades.get(&i.grade)?;
            Some((g.name.clone(), g.sub_grades.get(i.sub_grade as usize).cloned().unwrap_or_default()))
        });
        let quality_def = instance.and_then(|i| reg.qualities.get(&i.quality));
        Some(ItemView {
            entity: item,
            id,
            name: def.name.clone(),
            glyph: def.glyph,
            palette_index: def.palette_index.0,
            category: def.category,
            weight: def.weight,
            equip: def.equip.clone(),
            damage: items::effective_damage(world, item, None),
            armor: items::effective_armor(world, item, None),
            use_verb: items::use_verb(world, item),
            charges: world.get::<crate::components::Charges>(item).map(|c| c.0),
            thrown_damage: def.thrown_damage,
            throw_range: def.throw_range,
            display_name: items::display_name(world, item),
            grade,
            quality: quality_def.map(|q| q.name.clone()),
            name_palette: quality_def.map(|q| q.palette_index.0),
            durability: instance.and_then(|i| i.durability).map(|d| (d.current, d.max)),
            refinement: instance.map_or(0, |i| i.refinement),
            broken: instance.is_some_and(|i| i.is_broken()),
            stolen_from: instance.and_then(|i| i.stolen_from.clone()),
            counterfeit: instance.is_some_and(|i| i.counterfeit),
            counterfeit_exposed: instance.is_some_and(|i| i.counterfeit_exposed),
            curio: instance.and_then(|i| i.curio.clone()),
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
                    .filter(|p| !p.internal)
                    .map(|p| EquipSlotView {
                        part_name: p.name.clone(),
                        kind: p.kind.clone(),
                        item: p.equipped.and_then(|e| self.item_view(e)),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let carried = inventory.map(|i| i.items.iter().filter_map(|e| self.item_view(*e)).collect()).unwrap_or_default();
        let weapons = items::wielded_weapons(world, creature);
        let weapon = match weapons.as_slice() {
            [] => None,
            [( _, n, d)] => Some((n.clone(), *d)),
            many => {
                let joined = many.iter().map(|(_, n, _)| n.as_str()).collect::<Vec<_>>().join(" + ");
                Some((joined, many[0].2))
            }
        };
        Some(InventoryView {
            equipped,
            carried,
            weight: items::carried_weight(world, creature),
            capacity: items::effective_capacity(world, creature),
            armor: items::total_armor(world, creature),
            weapon,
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
        if let (Some(charges), Some(liquid)) = (view.charges, &def.liquid) {
            let liquid_name = self.content().materials.get(liquid).map_or(liquid.as_str(), |m| m.name.as_str());
            stats.push(format!("{charges} {} of {liquid_name}", if charges == 1 { "dram" } else { "drams" }));
        }
        if let Some(t) = view.thrown_damage {
            stats.push(format!("thrown {}-{}", t.min, t.max));
        }
        if let Some(verb) = &view.use_verb {
            stats.push(format!("can {verb}"));
        }
        let mut lines = vec![format!("{} ({})", view.display_name, stats.join(", "))];
        let mut make = Vec::new();
        if let Some((grade, sub)) = &view.grade {
            make.push(if sub.is_empty() { format!("{grade} grade") } else { format!("{grade} grade ({sub})") });
        }
        if let Some(q) = &view.quality {
            make.push(format!("{q} quality"));
        }
        if let Some((cur, max)) = view.durability {
            make.push(if view.broken { format!("BROKEN 0/{max}") } else { format!("durability {cur}/{max}") });
        }
        if view.refinement > 0 {
            make.push(format!("refined +{}", view.refinement));
        }
        if let Some(inst) = self.world().get::<crate::components::ItemInstance>(item) {
            let reg = self.content();
            for eid in &inst.enchantments {
                if let Some(ed) = reg.enchantments.get(eid) {
                    make.push(format!("inscribed: {}", ed.name));
                }
            }
            for sid in &inst.sockets {
                if let Some(sd) = reg.items.get(sid) {
                    make.push(format!("socketed: {}", sd.name));
                }
            }
            if inst.bound_to.is_some() {
                make.push("blood-bound".to_string());
            }
            if let Some(ref fac) = inst.stolen_from {
                make.push(format!("STOLEN ({fac})"));
            }
            if inst.counterfeit {
                make.push(if inst.counterfeit_exposed {
                    "EXPOSED COUNTERFEIT".to_string()
                } else {
                    "FORGED ANTIQUE (unexposed)".to_string()
                });
            }
            if let Some(sp) = inst.spirit_id
                && let Some(sname) = self.known_name(StableId(sp))
            {
                make.push(format!("artifact spirit: {sname}"));
            }
            if let Some(curio) = &inst.curio {
                lines.push(format!("Curio: {} ({})", curio.epithet, curio.origin_tag));
                lines.push(format!("  Power: {}", curio.power.label()));
                if let Some(drawback) = curio.quirk_drawback {
                    lines.push(format!("  Drawback: {}", drawback.label()));
                }
            }
            if let Some(h) = &inst.history {
                lines.push(format!("Provenance: Forged by {} in Year {} ({})", h.creator, h.forged_year, h.era_name));
                if !h.past_owners.is_empty() {
                    lines.push(format!("Past Owners: {}", h.past_owners.join(" -> ")));
                }
                if !h.notable_kills.is_empty() {
                    lines.push(format!("Notable Kills: {}", h.notable_kills.join("; ")));
                }
                for ev in h.provenance_events.iter().rev().take(3).rev() {
                    lines.push(format!("  History: {ev}"));
                }
            }
        }
        if let Some(required) = items::item_def(self.world(), item)
            .and_then(|d| self.content().grade_of(d))
            .and_then(|g| g.wield_realm.as_ref())
            .and_then(|r| self.content().realms.get(r))
        {
            make.push(format!("full power from {}", required.name));
        }
        if !make.is_empty() {
            lines.push(make.join(", "));
        }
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
