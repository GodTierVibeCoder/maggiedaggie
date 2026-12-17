//! Sentient Escaping Pills & Wacky Qi-Deviation Mishaps (`QiMishap`).
//!
//! - Top-grade alchemy pills can summon pill-thunder, sprout tiny legs, and bolt as a `sentient_pill`
//!   unless brewed inside an active `SealingArray` (which auto-subdues them into `captured_sentient_pill`).
//! - `QiMishap` tracks `ReversedMeridians` (inverted movement steps + `+35%` technique power),
//!   `LeakySwordQi` (accidentally slicing walls or nicking bystanders during chat), and
//!   `SleepwalkingDemon` during high-heart-demon meditation.

use crate::components::*;
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::rng::SimRng;
use crate::systems::{GameTime, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;

/// Called after top-grade alchemy finishes at `actor`'s position.
/// Inside an active `SealingArray`, upgrades directly to `captured_sentient_pill`.
/// Otherwise spawns a fleeing `sentient_pill` creature beside the cauldron!
pub fn maybe_spawn_sentient_pill_on_alchemy(world: &mut World, actor: Entity, _crafted_item_id: &str) -> Option<String> {
    let pos = world.get::<GridPos>(actor).copied()?;
    if crate::sealing::has_active_sealing_array_at(world, pos) {
        let bonus = crate::crafts::spawn_crafted_item(world, actor, "captured_sentient_pill", 40);
        let msg = "Pill-thunder crackles, but your Sealing Array cages the fleeing elixir — you claim a Sealed Heaven-Grade Spirit Elixir!".to_string();
        push_log_seen(world, &[actor], msg.clone());
        return bonus.or(Some(msg));
    }

    let spot = Direction::ALL
        .iter()
        .map(|d| pos.step(*d))
        .find(|p| world.resource::<TileMap>().is_walkable(*p))
        .unwrap_or(pos);
    let sid = {
        let mut n = world.resource_mut::<crate::sim::NextStableId>();
        n.0 += 1;
        StableId(n.0)
    };
    let pill = world.spawn((
        (
            sid,
            CreatureKind("sentient_pill".to_string()),
            DisplayName("awakened heaven elixir".to_string()),
            Appearance { glyph: '!', palette_index: 29, sprite: Some("sentient_pill".to_string()) },
            spot,
        ),
        (
            Energy { current: 0, speed: 135 },
            Health { current: 12, max: 12 },
            Combat { damage: crate::content::IntRange { min: 1, max: 1 }, accuracy: 50, armor: 0 },
            Faction("neutral_elixirs".to_string()),
            Vision { radius: 8 },
        ),
        (
            BlocksMovement,
            Intent::default(),
            AutoTravel::default(),
            Viewshed::default(),
            SentientPill { item_id: "captured_sentient_pill".to_string(), turns_left: 14 },
        ),
    )).id();
    let msg = "Golden pill-thunder booms! The supreme elixir sprouts two tiny ginseng legs and bolts across the room!".to_string();
    push_log_seen(world, &[actor, pill], msg.clone());
    Some(msg)
}

/// Trigger a temporary wacky Qi-Deviation mishap (`ReversedMeridians` & `LeakySwordQi`) from strain/flaws.
pub fn apply_mishap_from_strain(world: &mut World, actor: Entity) {
    let roll = world.resource_mut::<SimRng>().below(2);
    let (rev_add, leak_add, text) = if roll == 0 {
        (10, 0, "Your meridians spin backward — left is right and north is south (+35% technique power)!")
    } else {
        (0, 12, "Stray sword-qi leaks endlessly from your sleeves whenever you speak or step!")
    };
    match world.get_mut::<QiMishap>(actor) {
        Some(mut m) => {
            m.reversed_turns = m.reversed_turns.saturating_add(rev_add);
            m.leaky_sword_turns = m.leaky_sword_turns.saturating_add(leak_add);
        }
        None => {
            world.entity_mut(actor).insert(QiMishap {
                reversed_turns: rev_add,
                leaky_sword_turns: leak_add,
            });
        }
    }
    push_log_seen(world, &[actor], text);
}

/// Trigger leaky sword-qi accident while chatting or stepping when `LeakySwordQi` is active.
pub fn trigger_leaky_sword_qi(world: &mut World, actor: Entity, target: Option<Entity>) {
    if !world.get::<QiMishap>(actor).is_some_and(|m| m.leaky_sword_turns > 0) {
        return;
    }
    if let Some(other) = target
        && let Some(mut hp) = world.get_mut::<Health>(other)
        && hp.current > 2
    {
        hp.current -= 1;
        let (oname, _) = label(world, other);
        crate::social::remember(world, other, actor, "stray sword-qi nicked my sleeve", -3, false);
        push_log_seen(
            world,
            &[actor, other],
            format!("Errant sword-qi escapes your sleeve mid-sentence and slices {oname}'s collar (-1 HP, -3 opinion)!"),
        );
        return;
    }
    let Some(pos) = world.get::<GridPos>(actor).copied() else { return };
    let (w, h) = {
        let map = world.resource::<TileMap>();
        (map.width(), map.height())
    };
    for d in Direction::ALL {
        let p = pos.step(d);
        if p.x > 0
            && p.y > 0
            && p.x + 1 < w
            && p.y + 1 < h
            && world.resource::<TileMap>().get(p) == Tile::Wall
            && world.resource_mut::<SimRng>().chance(35)
        {
            world.resource_mut::<TileMap>().set(p, Tile::Floor);
            push_log_seen(world, &[actor], "A stray sword-qi beam leaks from your finger and cleanly slices an interior wall in half!");
            break;
        }
    }
}

/// World tick: step sentient pills away from the player, decay `QiMishap` counters, and run sleepwalking inner-demon antics.
pub fn tick_mishaps_and_pills(world: &mut World) {
    // 1. Sentient pills dart away from the player and vanish if uncaptured after `turns_left == 0`.
    let ppos = world
        .query_filtered::<&GridPos, With<DirectPlayerControl>>()
        .iter(world)
        .next()
        .copied();
    let pills: Vec<(Entity, GridPos, u8)> = {
        let mut q = world.query_filtered::<(Entity, &GridPos, &SentientPill), Without<Dead>>();
        q.iter(world).map(|(e, p, sp)| (e, *p, sp.turns_left)).collect()
    };
    for (pe, pos, turns) in pills {
        if turns <= 1 {
            push_log_seen(world, &[pe], "The awakened heaven elixir leaps through a crack in the stone and vanishes!");
            if world.get_entity(pe).is_ok() {
                world.despawn(pe);
            }
            continue;
        }
        if let Some(mut sp) = world.get_mut::<SentientPill>(pe) {
            sp.turns_left -= 1;
        }
        if let Some(pp) = ppos
            && pos.chebyshev(pp) <= 5
            && !crate::sealing::has_active_sealing_array_at(world, pos)
        {
            let map = world.resource::<TileMap>().clone();
            let best = Direction::ALL
                .iter()
                .map(|d| pos.step(*d))
                .filter(|p| map.is_walkable(*p))
                .max_by_key(|p| p.chebyshev(pp));
            if let Some(next) = best
                && let Some(mut gp) = world.get_mut::<GridPos>(pe)
            {
                *gp = next;
            }
        }
    }

    // 2. Decay active QiMishap durations; trigger sleepwalking-demon stash hiding during high-heart-demon meditation.
    let mishapped: Vec<Entity> = {
        let mut q = world.query_filtered::<Entity, (With<QiMishap>, Without<Dead>)>();
        q.iter(world).collect()
    };
    for e in mishapped {
        let mut clear = false;
        if let Some(mut m) = world.get_mut::<QiMishap>(e) {
            m.reversed_turns = m.reversed_turns.saturating_sub(1);
            m.leaky_sword_turns = m.leaky_sword_turns.saturating_sub(1);
            if m.reversed_turns == 0 && m.leaky_sword_turns == 0 {
                clear = true;
            }
        }
        if clear {
            world.entity_mut(e).remove::<QiMishap>();
            push_log_seen(world, &[e], "Your errant qi settles back into proper channels.");
        }
    }

    let tick = world.resource::<GameTime>().ticks;
    if tick.is_multiple_of(20) {
        let med_demons: Vec<Entity> = {
            let mut q = world.query_filtered::<(Entity, &Cultivation), (With<DirectPlayerControl>, With<Meditating>, Without<Dead>)>();
            q.iter(world)
                .filter(|(_, c)| c.heart_demon >= 45)
                .map(|(e, _)| e)
                .collect()
        };
        for pe in med_demons {
            if world.resource_mut::<SimRng>().chance(25)
                && let Some(pos) = world.get::<GridPos>(pe).copied()
                && let Some(mut w) = world.get_mut::<Wallet>(pe)
                && w.copper >= 5
            {
                w.copper -= 5;
                push_log_seen(
                    world,
                    &[pe],
                    format!("Sleepwalking inner-demon trance: you bury 5 copper cash under tile ({},{}) for safekeeping!", pos.x, pos.y),
                );
            }
        }
    }
}

impl crate::sim::Simulation {
    pub fn snatch_sentient_pill(&mut self, pill: Entity) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let epos = self.world().get::<GridPos>(pill).copied().ok_or("That elixir already bolted.")?;
        if ppos.chebyshev(epos) > 1 {
            return Err("Step adjacent to the escaping sentient elixir to snatch it!".to_string());
        }
        let sp = self
            .world()
            .get::<SentientPill>(pill)
            .cloned()
            .ok_or("That target is not an escaping sentient pill.")?;
        let psid = self.world().get::<StableId>(pill).map_or(0, |s| s.0);
        if self.world().get_entity(pill).is_ok() {
            self.world_mut().despawn(pill);
        }
        let pill_name = crate::crafts::spawn_crafted_item(self.world_mut(), player, &sp.item_id, 40)
            .unwrap_or_else(|| "sealed heaven elixir".to_string());
        self.push_replay(crate::save::ReplayCommand::SnatchSentientPill { pill: psid });
        let msg = format!("You snatch the fleeing elixir mid-leap and seal it inside [{pill_name}]!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
