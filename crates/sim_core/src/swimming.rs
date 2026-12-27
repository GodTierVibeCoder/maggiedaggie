//! V4.1 Swimming, Downstream River Current Sweeps, Drowning & Bathhouse Hot-Spring Buffs.

use crate::components::*;
use crate::content::ContentRegistry;
use crate::events::{EventQueue, SimEvent};
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::items::carried_weight;
use crate::persona_stats::PersonaStats;
use crate::rng::SimRng;
use crate::skills::{SkillId, practice, skill_level};
use crate::systems::push_log;
use bevy_ecs::prelude::*;

/// Cultivators with Cloud Step, Footwork >= 3, Foundation+, or Sword/Yin spirits skim dry across water.
pub fn can_skim_water(world: &World, actor: Entity) -> bool {
    if world.get::<crate::sect::CommanderCursor>(actor).is_some() {
        return true;
    }
    if world.get::<Techniques>(actor).is_some_and(|t| t.0.iter().any(|id| id == "cloud_step")) {
        return true;
    }
    if skill_level(world, actor, SkillId::QinggongLightness) >= 3 {
        return true;
    }
    if let Some(cult) = world.get::<Cultivation>(actor) {
        let reg = world.resource::<ContentRegistry>();
        let foundation = reg.realms.get("foundation_establishment").map_or(3, |r| r.order);
        if reg.realms.get(&cult.realm).is_some_and(|r| r.order >= foundation) {
            return true;
        }
    }
    if let Some(nh) = world.get::<crate::species::NonHumanState>(actor)
        && matches!(
            nh.species,
            crate::species::PlayableSpecies::SwordSpirit | crate::species::PlayableSpecies::YinGhost
        )
    {
        return true;
    }
    false
}

/// Apply bathhouse soaking bonuses from either `Tile::HotSpring` or a medicinal bath tub.
pub fn apply_bathhouse_soak(world: &mut World, actor: Entity) {
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    let prev_ticks = world.get::<BathhouseBuff>(actor).map_or(0, |b| b.ticks_left);

    if let Some(mut hp) = world.get_mut::<Health>(actor) {
        hp.current = (hp.current + 3).min(hp.max);
    }
    if let Some(mut ps) = world.get_mut::<PersonaStats>(actor) {
        ps.hygiene = 100;
        ps.sanity = ps.sanity.saturating_add(2).min(100);
    }
    if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
        cult.heart_demon = cult.heart_demon.saturating_sub(1);
    }
    if let Some(mut sw) = world.get_mut::<SwimState>(actor) {
        sw.breath = sw.max_breath;
    }

    let had_long_buff = prev_ticks >= 220;
    if let Some(mut buff) = world.get_mut::<BathhouseBuff>(actor) {
        buff.ticks_left = 240;
    } else {
        world.entity_mut(actor).insert(BathhouseBuff { ticks_left: 240 });
        crate::cultivation::recompute_stats(world, actor);
    }
    if is_player && !had_long_buff {
        push_log(
            world,
            "Warm mineral steam swirls around your limbs, Radiant Spring Glow! (+20% Meditation, +25% Body Tempering, +12 Beauty, +10 Speed)",
        );
    }
    // Phase 23: Hot mineral steam dissolves active face-changing disguises!
    if is_player {
        let was_masked = world
            .get_resource::<crate::tianji_scrolls::TianjiState>()
            .is_some_and(|t| t.mask_active);
        if was_masked {
            world.resource_mut::<crate::tianji_scrolls::TianjiState>().mask_active = false;
            push_log(world, "Hot mineral steam melts your disguise mask clean off!");
            let ppos = world.get::<GridPos>(actor).copied().unwrap_or(GridPos::new(1, 1));
            let witness = world.iter_entities().find_map(|er| {
                let e = er.id();
                if e == actor || er.get::<Dead>().is_some() || er.get::<CreatureKind>().is_none() {
                    return None;
                }
                let gp = er.get::<GridPos>()?;
                if gp.chebyshev(ppos) <= 5 {
                    let nm = er.get::<DisplayName>().map_or_else(|| "a bather".to_string(), |d| d.0.clone());
                    let nid = er.get::<crate::nemesis::NemesisMark>().map(|m| m.0);
                    Some((nm, nid))
                } else {
                    None
                }
            });
            if let Some((wname, nid_opt)) = witness {
                if let Some(nid) = nid_opt
                    && let Some(rec) = world.resource_mut::<crate::nemesis::NemesisBoard>().get_mut(nid)
                {
                    rec.knows_player = true;
                    rec.grudge = (rec.grudge + 10).min(100);
                }
                push_log(world, format!("AWKWARD BATHHOUSE UNMASKING! {wname} steps into the next tub and recognizes you!"));
            }
        }
    }
}

pub fn bathhouse_speed_bonus(world: &World, actor: Entity) -> i32 {
    if world.get::<BathhouseBuff>(actor).is_some_and(|b| b.ticks_left > 0) {
        10
    } else {
        0
    }
}

pub fn bathhouse_beauty_bonus(world: &World, actor: Entity) -> i16 {
    if world.get::<BathhouseBuff>(actor).is_some_and(|b| b.ticks_left > 0) {
        12
    } else {
        0
    }
}

pub fn bathhouse_meditation_bonus_pct(world: &World, actor: Entity) -> u32 {
    if world.get::<BathhouseBuff>(actor).is_some_and(|b| b.ticks_left > 0) {
        20
    } else {
        0
    }
}

pub fn bathhouse_body_bonus_pct(world: &World, actor: Entity) -> u32 {
    if world.get::<BathhouseBuff>(actor).is_some_and(|b| b.ticks_left > 0) {
        25
    } else {
        0
    }
}

/// Resolved once per turn spent in a local chunk for the active actor.
pub fn on_actor_turn_spent(world: &mut World, actor: Entity) {
    if world.get::<Dead>(actor).is_some() {
        return;
    }
    let Some(pos) = world.get::<GridPos>(actor).copied() else {
        return;
    };
    let tile = world.resource::<TileMap>().get(pos);
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();

    if !tile.is_water() && let Some(mut buff) = world.get_mut::<BathhouseBuff>(actor) {
        if buff.ticks_left <= 1 {
            world.entity_mut(actor).remove::<BathhouseBuff>();
            crate::cultivation::recompute_stats(world, actor);
            if is_player {
                push_log(world, "The bathhouse's Radiant Spring Glow fades.");
            }
        } else {
            buff.ticks_left -= 1;
        }
    }

    if tile == Tile::HotSpring {
        apply_bathhouse_soak(world, actor);
        return;
    }

    if !tile.is_water() {
        let body_stage = world.get::<ThreePaths>(actor).map_or(0, |p| p.body_stage as i32);
        let max_b = 4 + body_stage;
        if let Some(mut sw) = world.get_mut::<SwimState>(actor) {
            sw.max_breath = max_b;
            sw.breath = max_b;
            sw.last_dry_pos = Some(pos);
        }
        return;
    }

    // Actor is in CanalWater or SwiftRiver.
    if can_skim_water(world, actor) {
        practice(world, actor, SkillId::QinggongLightness, 1);
        return;
    }

    practice(world, actor, SkillId::QinggongLightness, 1);
    crate::cultivation::gain_body_exp(world, actor, 1);
    if let Some(mut ps) = world.get_mut::<PersonaStats>(actor) {
        ps.hygiene = ps.hygiene.max(88);
    }

    let body_stage = world.get::<ThreePaths>(actor).map_or(0, |p| p.body_stage as i32);
    let max_breath = (4 + body_stage + world.get::<PersonaStats>(actor).map_or(0, |p| p.constitution as i32 / 25)).max(3);
    let heavy = {
        let cap = world.get::<Inventory>(actor).map_or(40.0, |i| i.capacity).max(1.0);
        carried_weight(world, actor) > cap * 0.75
    };
    let drain = if heavy { 2 } else { 1 };

    let breath_after = if let Some(mut sw) = world.get_mut::<SwimState>(actor) {
        sw.max_breath = max_breath;
        sw.breath -= drain;
        sw.breath
    } else {
        let b = max_breath - drain;
        world.entity_mut(actor).insert(SwimState {
            breath: b,
            max_breath,
            last_dry_pos: None,
        });
        b
    };

    if breath_after <= 0 {
        let dmg = 4 + (-breath_after) * 3;
        if is_player {
            push_log(
                world,
                format!("You swallow icy water and choke beneath the current! (-{dmg} HP)"),
            );
        }
        world.resource_mut::<EventQueue>().push(SimEvent::Damage {
            target: actor,
            source: None,
            amount: dmg,
        });
        return;
    } else if is_player && breath_after <= 2 {
        push_log(
            world,
            format!("You tread water hard, breath running short ({breath_after}/{max_breath})!"),
        );
    }

    // River sweep roll: CanalWater has gentle current, SwiftRiver has violent rapids.
    let base_sweep = if tile == Tile::SwiftRiver { 38 } else { 12 };
    let enc_bonus = if heavy { 14 } else { 0 };
    let sweep_chance = (base_sweep + enc_bonus - (body_stage * 5)).clamp(5, 75) as u32;
    if !world.resource_mut::<SimRng>().chance(sweep_chance) {
        return;
    }

    let steps = world.resource_mut::<SimRng>().range_inclusive(2, 4);
    let (cur, slammed, w, h) = {
        let map = world.resource::<TileMap>();
        let blockers: std::collections::BTreeSet<GridPos> = world
            .iter_entities()
            .filter(|er| er.id() != actor && er.get::<Dead>().is_none() && er.get::<BlocksMovement>().is_some())
            .filter_map(|er| er.get::<GridPos>().copied())
            .collect();
        let mut cur = pos;
        let mut slammed = false;
        for _ in 0..steps {
            let mut moved = false;
            for dir in [Direction::S, Direction::E, Direction::SE, Direction::SW, Direction::NE] {
                let nxt = cur.step(dir);
                if map.in_bounds(nxt) && map.get(nxt).is_water() && !blockers.contains(&nxt) && nxt != cur {
                    cur = nxt;
                    moved = true;
                    break;
                }
            }
            if !moved {
                let ahead = cur.step(Direction::S);
                if map.in_bounds(ahead) && !map.is_walkable(ahead) {
                    slammed = true;
                }
                break;
            }
        }
        (cur, slammed, map.width(), map.height())
    };

    if cur != pos {
        if let Some(mut gp) = world.get_mut::<GridPos>(actor) {
            *gp = cur;
        }
        if is_player {
            if slammed {
                let impact = 3;
                if let Some(mut hp) = world.get_mut::<Health>(actor) {
                    hp.current = (hp.current - impact).max(1);
                }
                push_log(
                    world,
                    format!("The rushing river sweeps you downstream and slams you against bank boulders! (-{impact} HP)"),
                );
            } else if cur.x <= 1 || cur.x >= w - 2 || cur.y <= 1 || cur.y >= h - 2 {
                push_log(world, "The swift current sweeps you all the way to the valley's bend!");
            } else {
                push_log(world, "A surging current sweeps you several paces downstream!");
            }
        }
    }
}

/// Phase 23: Sweep dropped ground items sitting on `Tile::SwiftRiver` 1 tile downstream.
pub fn tick_river_sweep_items(world: &mut World) {
    let moves: Vec<(Entity, GridPos)> = {
        let map = world.resource::<TileMap>();
        if !map.contains_tile(Tile::SwiftRiver) {
            return;
        }
        world
            .iter_entities()
            .filter_map(|er| {
                if er.get::<ItemKind>().is_none() || er.get::<BlocksMovement>().is_some() {
                    return None;
                }
                let pos = er.get::<GridPos>().copied()?;
                if map.get(pos) != Tile::SwiftRiver {
                    return None;
                }
                let nxt = [Direction::S, Direction::E, Direction::SE, Direction::SW]
                    .into_iter()
                    .map(|dir| pos.step(dir))
                    .find(|p| map.in_bounds(*p) && map.get(*p).is_water())?;
                Some((er.id(), nxt))
            })
            .collect()
    };
    for (ie, nxt) in moves {
        if let Some(mut gp) = world.get_mut::<GridPos>(ie) {
            *gp = nxt;
        }
    }
}
