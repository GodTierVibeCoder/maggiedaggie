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
        let msg = "Pill-thunder crackles, but your Sealing Array cages the fleeing elixir, you claim a Sealed Heaven-Grade Spirit Elixir!".to_string();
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
        (10, 0, "Your meridians spin backward, left is right and north is south (+35% technique power)!")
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
            if world.get_resource::<crate::chaos::ChaosState>().is_none() {
                world.insert_resource(crate::chaos::ChaosState::default());
            }
            let (stage, rumor) = {
                let mut cs = world.resource_mut::<crate::chaos::ChaosState>();
                cs.pills_escaped = cs.pills_escaped.saturating_add(1);
                cs.pill_chaos_stage = (cs.pill_chaos_stage + 1).min(3);
                let rm = match cs.pill_chaos_stage {
                    1 => "Townsfolk swear a heaven-grade elixir grew ginseng legs and outran its alchemist!",
                    2 => "Wild spirit beasts stampede along the fragrant cloud left by a runaway supreme pill!",
                    _ => "Bards hail the Ascended Pill-King that escaped mortal cauldrons across the province!",
                };
                cs.pill_chaos_rumor = rm.to_string();
                (cs.pill_chaos_stage, rm)
            };
            let day = (world.resource::<GameTime>().ticks / crate::systems::TICKS_PER_DAY + 1) as u32;
            if stage == 1 {
                crate::duels::record_deed(world, "let a heaven-grade elixir sprout legs and bolt");
            } else {
                world
                    .resource_mut::<crate::world_sim::WorldState>()
                    .push_chronicle(day, "Pill Chaos", rumor.to_string());
                if stage >= 3
                    && let Some(mut tj) = world.get_resource_mut::<crate::tianji_scrolls::TianjiState>()
                {
                    tj.street_fame += 10;
                }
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
            let best = {
                let map = world.resource::<TileMap>();
                Direction::ALL
                    .iter()
                    .map(|d| pos.step(*d))
                    .filter(|p| map.is_walkable(*p))
                    .max_by_key(|p| p.chebyshev(pp))
            };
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
                && world.get::<Wallet>(pe).is_some_and(|w| w.copper >= 5)
            {
                if let Some(mut w) = world.get_mut::<Wallet>(pe) {
                    w.copper -= 5;
                }
                let spot = {
                    let map = world.resource::<TileMap>();
                    Direction::ALL
                        .iter()
                        .map(|d| pos.step(*d))
                        .find(|p| map.in_bounds(*p) && map.is_walkable(*p))
                        .unwrap_or(pos)
                };
                let mut stowed_note = String::new();
                if let Some(chest) = crate::furniture::spawn_furniture(
                    world,
                    "wooden_chest",
                    Some("wood"),
                    spot,
                    None,
                    false,
                    None,
                ) {
                    if let Some(mut pf) = world.get_mut::<PlacedFurniture>(chest) {
                        pf.concealed = true;
                    }
                    world.entity_mut(chest).insert(Wallet { copper: 5, ..Default::default() });
                    if world.resource_mut::<SimRng>().chance(30) {
                        let moved = world.get::<Inventory>(pe).and_then(|inv| {
                            inv.items
                                .iter()
                                .copied()
                                .find(|&it| !crate::storage_stacking::item_locked(world, it))
                        });
                        if let Some(it) = moved {
                            let iname = crate::items::display_name(world, it);
                            if let Some(mut pinv) = world.get_mut::<Inventory>(pe) {
                                pinv.items.retain(|&x| x != it);
                            }
                            if let Some(mut cinv) = world.get_mut::<Inventory>(chest) {
                                cinv.items.push(it);
                            } else {
                                world.entity_mut(chest).insert(Inventory { items: vec![it], ..Default::default() });
                            }
                            stowed_note = format!(" and stashes your {iname} beside it");
                        }
                    }
                }
                push_log_seen(
                    world,
                    &[pe],
                    format!(
                        "Sleepwalking inner-demon trance: you bury 5 copper cash under a concealed chest at ({},{}){stowed_note} for safekeeping!",
                        spot.x, spot.y
                    ),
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
        if self.world().get_resource::<crate::chaos::ChaosState>().is_none() {
            self.world_mut().insert_resource(crate::chaos::ChaosState::default());
        }
        self.world_mut().resource_mut::<crate::chaos::ChaosState>().pills_caught = self
            .world()
            .resource::<crate::chaos::ChaosState>()
            .pills_caught
            .saturating_add(1);
        self.push_replay(crate::save::ReplayCommand::SnatchSentientPill { pill: psid });
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_DUEL_OR_PILL_LURE);
        let msg = format!("You snatch the fleeing elixir mid-leap and seal it inside [{pill_name}]!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// StableId wrapper around [`Self::snatch_sentient_pill`].
    pub fn snatch_sentient_pill_by_sid(&mut self, pill_sid: u64) -> Result<String, String> {
        let e = self
            .entity_by_id(StableId(pill_sid))
            .ok_or_else(|| "That runaway elixir is no longer here.".to_string())?;
        self.snatch_sentient_pill(e)
    }

    /// Spend 15 Qi to lure a nearby escaping `SentientPill` up to 2 steps closer and extend its timer.
    pub fn lure_sentient_pill_by_sid(&mut self, pill_sid: u64) -> Result<String, String> {
        self.lure_sentient_pill_by_sid_inner(pill_sid, true)
    }

    pub(crate) fn lure_sentient_pill_by_sid_inner(
        &mut self,
        pill_sid: u64,
        record: bool,
    ) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let pill = self
            .entity_by_id(StableId(pill_sid))
            .ok_or_else(|| "That runaway elixir is no longer here.".to_string())?;
        if self.world().get::<Dead>(pill).is_some() || self.world().get::<SentientPill>(pill).is_none()
        {
            return Err("That target is not an escaping sentient pill.".to_string());
        }
        let epos = self
            .world()
            .get::<GridPos>(pill)
            .copied()
            .ok_or("Elixir position unknown.")?;
        if ppos.chebyshev(epos) > 6 {
            return Err("Move within 6 tiles to weave a Spirit-Scent Snare.".to_string());
        }
        let has_qi = self.world().get::<Qi>(player).is_some_and(|q| q.current >= 15);
        if !has_qi {
            return Err("Need 15 Qi to cast Spirit-Scent Snare.".to_string());
        }
        if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
            q.current -= 15;
        }
        let mut cur = epos;
        let map = self.world().resource::<TileMap>().clone();
        for _ in 0..2 {
            if cur.chebyshev(ppos) <= 1 {
                break;
            }
            let next = Direction::ALL
                .iter()
                .map(|d| cur.step(*d))
                .filter(|p| map.in_bounds(*p) && map.is_walkable(*p) && *p != ppos)
                .min_by_key(|p| p.chebyshev(ppos));
            if let Some(np) = next {
                cur = np;
            } else {
                break;
            }
        }
        if let Some(mut gp) = self.world_mut().get_mut::<GridPos>(pill) {
            *gp = cur;
        }
        let left = if let Some(mut sp) = self.world_mut().get_mut::<SentientPill>(pill) {
            sp.turns_left = sp.turns_left.saturating_add(4).min(24);
            sp.turns_left
        } else {
            0
        };
        if record {
            self.push_replay(crate::save::ReplayCommand::LureSentientPill { pill: pill_sid });
        }
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_DUEL_OR_PILL_LURE);
        self.refresh_vision();
        let dist = ppos.chebyshev(cur);
        let msg = format!(
            "Spirit-Scent Snare draws the awakened elixir back to {dist} tile(s) away ({left} turns left)!"
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
