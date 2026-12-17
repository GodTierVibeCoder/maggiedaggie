//! Optional non-blocking Starting Village + Floor-1 Cavern Tutorial quest chain.

use crate::components::*;
use crate::dungeon::Dungeon;
use crate::systems::{GameTime, push_log};
use crate::world_sim::WorldState;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

pub const BIT_TALK_ELDER: u8 = 1 << 0;
pub const BIT_MEDITATE: u8 = 1 << 1;
pub const BIT_ENTER_CAVERN: u8 = 1 << 2;
pub const BIT_COMBAT_TECH: u8 = 1 << 3;
pub const BIT_LOOT_PILL: u8 = 1 << 4;
pub const BIT_OVERWORLD: u8 = 1 << 5;
pub const ALL_STEPS_MASK: u8 = 0b0011_1111;

#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TutorialState {
    pub active: bool,
    pub completed: bool,
    pub completed_mask: u8,
}

impl TutorialState {
    pub fn completed_count(&self) -> u32 {
        self.completed_mask.count_ones()
    }

    pub fn next_hint(&self) -> Option<&'static str> {
        if !self.active {
            return None;
        }
        if self.completed {
            return Some("[Tutorial Complete: Walk the Jianghu freely!]");
        }
        if (self.completed_mask & BIT_TALK_ELDER) == 0 {
            Some("Right-click Village Elder -> Talk / Trade (t)")
        } else if (self.completed_mask & BIT_MEDITATE) == 0 {
            Some("Press 'm' to Meditate & gather Qi")
        } else if (self.completed_mask & BIT_ENTER_CAVERN) == 0 {
            Some("Stand on '>' stairs & press '>' to enter Floor 2 Cavern")
        } else if (self.completed_mask & BIT_COMBAT_TECH) == 0 {
            Some("Fight a cave beast or press '1' to cast your Technique")
        } else if (self.completed_mask & BIT_LOOT_PILL) == 0 {
            Some("Press 'g' to pick up loot & 'i' to use/equip an item")
        } else if (self.completed_mask & BIT_OVERWORLD) == 0 {
            Some("Climb back to surface & press Tab to enter the 80x50 Overworld")
        } else {
            None
        }
    }

    pub fn hud_banner(&self) -> Option<String> {
        let hint = self.next_hint()?;
        if self.completed {
            None
        } else {
            Some(format!("Tutorial ({}/6): {hint}", self.completed_count()))
        }
    }
}

/// Mark a non-blocking tutorial milestone bit and award graduation keepsakes once all 6 complete.
pub fn mark_step(world: &mut World, bit: u8) {
    let just_finished = {
        let Some(mut tut) = world.get_resource_mut::<TutorialState>() else { return };
        if !tut.active || tut.completed || (tut.completed_mask & bit) != 0 {
            return;
        }
        tut.completed_mask |= bit;
        if tut.completed_mask == ALL_STEPS_MASK {
            tut.completed = true;
            true
        } else {
            false
        }
    };

    if just_finished {
        if let Some(player) = world
            .query_filtered::<Entity, With<DirectPlayerControl>>()
            .iter(world)
            .next()
        {
            if let Some(mut w) = world.get_mut::<Wallet>(player) {
                w.add(CurrencyKind::SpiritStone, 1);
            }
            crate::cultivation::gain_soul_exp(world, player, 15);
            if let Some(pill) = crate::items::spawn_standard_item(world, "qi_gathering_pill")
                && let Some(mut inv) = world.get_mut::<Inventory>(player)
            {
                inv.items.push(pill);
            }
        }
        let _ = world.resource::<GameTime>().ticks;
        push_log(
            world,
            "Willow Ford Tutorial complete! (+1 Spirit Stone, +1 Qi-Gathering Pill, +15 Soul exp — your Dao road lies wide open!)",
        );
    }
}

/// Inspect live simulation state each player turn so out-of-order play marks tutorial progress cleanly.
pub fn tick_tutorial(world: &mut World) {
    let active = world.get_resource::<TutorialState>().is_some_and(|t| t.active && !t.completed);
    if !active {
        return;
    }
    let floor = world.resource::<Dungeon>().floor;
    let in_ow = world.resource::<WorldState>().in_overworld_map;
    let meditating = world
        .query_filtered::<(), (With<DirectPlayerControl>, With<Meditating>)>()
        .iter(world)
        .next()
        .is_some();

    if meditating {
        mark_step(world, BIT_MEDITATE);
    }
    if floor >= 1 {
        mark_step(world, BIT_ENTER_CAVERN);
    }
    if in_ow {
        mark_step(world, BIT_OVERWORLD);
    }
}

impl crate::sim::Simulation {
    pub fn tutorial_state(&self) -> &TutorialState {
        self.world().resource::<TutorialState>()
    }

    pub fn tutorial_hint(&self) -> Option<String> {
        self.tutorial_state().hud_banner()
    }
}
