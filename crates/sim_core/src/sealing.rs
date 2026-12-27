//! Multi-tile Sealing Arrays (`FormationKind::SealingArray`) & Ancient Sealed Beings (`AncientPrisoner`).
//!
//! Powered by Spirit Stones (or zero-upkeep on a `SpiritVein`), Sealing Arrays confine foes, block
//! spatial escape talismans & teleportation, apply `MeridianSeal`-level qi suppression, allow
//! draining prisoners' qi into arrays/furnaces (`-Karma`), risk power-depletion breakouts & sect
//! rescue raids, and spawn ancient sealed beings inside secret realms.

use crate::components::*;
use crate::content::{ContentRegistry, FormationKind};
use crate::grid::{Direction, GridPos, TileMap};
use crate::nemesis::{NemesisBoard, NemesisMark};
use crate::rng::SimRng;
use crate::skills::{SkillId, SkillRef, awaken_or_boost, skill_level};
use crate::surfaces::{SurfaceKind, SurfaceMap};
use crate::systems::{GameTime, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SealingArrayAction {
    FeedStones(u32),
    ToggleSiphon,
    Dismantle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AncientPrisonerAction {
    BargainSkill,
    ReinforceSeal,
    BreakSeal,
}

fn on_spirit_vein(world: &World, pos: GridPos) -> bool {
    let surfaces = world.resource::<SurfaceMap>();
    for dy in -2..=2 {
        for dx in -2..=2 {
            let p = GridPos::new(pos.x + dx, pos.y + dy);
            if surfaces.get(p).is_some_and(|c| c.kind == SurfaceKind::SpiritVein) {
                return true;
            }
        }
    }
    false
}

/// True if an active `SealingArray` encloses `pos`.
pub fn has_active_sealing_array_at(world: &mut World, pos: GridPos) -> bool {
    let reg = world.resource::<ContentRegistry>().clone();
    let mut q = world.query::<(&GridPos, &PlacedFormation)>();
    q.iter(world).any(|(fpos, pf)| {
        pf.spirit_stones > 0
            && reg
                .formations
                .get(&pf.def_id)
                .is_some_and(|d| d.kind == FormationKind::SealingArray && pos.chebyshev(*fpos) <= d.radius)
    })
}

/// True if `entity` is currently standing inside an active `SealingArray` NOT owned by `entity`.
pub fn is_suppressed_by_sealing_array(world: &mut World, entity: Entity) -> bool {
    is_suppressed_by_sealing_array_ref(world, entity)
}

/// Immutable variant for `&World` validators (`validate_use`, etc.).
pub fn is_suppressed_by_sealing_array_ref(world: &World, entity: Entity) -> bool {
    let Some(pos) = world.get::<GridPos>(entity).copied() else { return false };
    let sid = world.get::<StableId>(entity).map_or(0, |s| s.0);
    let reg = world.resource::<ContentRegistry>();
    world.iter_entities().any(|e| {
        e.get::<PlacedFormation>().is_some_and(|pf| {
            pf.spirit_stones > 0
                && pf.owner_id != sid
                && e.get::<GridPos>().is_some_and(|fpos| {
                    reg.formations
                        .get(&pf.def_id)
                        .is_some_and(|d| d.kind == FormationKind::SealingArray && pos.chebyshev(*fpos) <= d.radius)
                })
        })
    })
}

/// Immutable check used by NPC teaching/extortion UI & logic.
pub fn is_entity_trapped_by(world: &World, target: Entity, owner_id: u64) -> bool {
    let Some(tpos) = world.get::<GridPos>(target).copied() else { return false };
    let reg = world.resource::<ContentRegistry>();
    world.iter_entities().any(|e| {
        e.get::<PlacedFormation>().is_some_and(|pf| {
            pf.owner_id == owner_id
                && pf.spirit_stones > 0
                && e.get::<GridPos>().is_some_and(|fpos| {
                    reg.formations
                        .get(&pf.def_id)
                        .is_some_and(|d| d.kind == FormationKind::SealingArray && tpos.chebyshev(*fpos) <= d.radius)
                })
        })
    })
}

/// System-friendly boundary blocker stopping trapped actors from walking out of a `SealingArray`.
pub fn check_sealing_array_step(
    actor_id: u64,
    from: GridPos,
    to: GridPos,
    reg: &ContentRegistry,
    arrays: &Query<(Entity, &GridPos, &mut PlacedFormation)>,
) -> bool {
    for (_, fpos, pf) in arrays.iter() {
        let Some(def) = reg.formations.get(&pf.def_id) else { continue };
        if def.kind != FormationKind::SealingArray || pf.owner_id == actor_id || pf.spirit_stones == 0 {
            continue;
        }
        if from.chebyshev(*fpos) <= def.radius && to.chebyshev(*fpos) > def.radius {
            return true;
        }
    }
    false
}

/// Nearby crafting/meditation bonus percentage when owner's active `SealingArray` is siphoning a prisoner.
pub fn siphon_bonus_at(world: &World, actor: Entity) -> i32 {
    let Some(apos) = world.get::<GridPos>(actor).copied() else { return 0 };
    let reg = world.resource::<ContentRegistry>();
    let arrays: Vec<(GridPos, i32)> = world
        .iter_entities()
        .filter_map(|e| {
            let pos = e.get::<GridPos>()?;
            let pf = e.get::<PlacedFormation>()?;
            let d = reg.formations.get(&pf.def_id)?;
            (d.kind == FormationKind::SealingArray && pf.spirit_stones > 0 && pf.siphon_qi).then_some((*pos, d.radius))
        })
        .collect();
    for (fpos, rad) in arrays {
        if apos.chebyshev(fpos) <= rad + 2
            && world.iter_entities().any(|e| {
                e.get::<Health>().is_some()
                    && e.get::<Dead>().is_none()
                    && e.get::<DirectPlayerControl>().is_none()
                    && e.get::<GridPos>().is_some_and(|p| p.chebyshev(fpos) <= rad)
            })
        {
            return 35;
        }
    }
    0
}

/// Periodic upkeep for active `SealingArray`s:
/// - Inside Spirit Vein radius: `0` upkeep.
/// - Otherwise drains 1 stone charge every 45 ticks when holding living prisoners; collapses at `0`,
///   enraging prisoners (+35 grudge) and occasionally triggering a 2-man faction rescue party!
/// - When `siphon_qi` is on: slowly drains prisoners and docks owner `-2` Karma periodically.
pub fn tick_sealing_arrays(world: &mut World) {
    let tick = world.resource::<GameTime>().ticks;
    if tick == 0 || !tick.is_multiple_of(45) {
        return;
    }
    let reg = world.resource::<ContentRegistry>().clone();
    let arrays: Vec<(Entity, GridPos, String, u64, u32, bool, bool)> = {
        let mut q = world.query::<(Entity, &GridPos, &PlacedFormation)>();
        q.iter(world)
            .filter_map(|(e, p, pf)| {
                let d = reg.formations.get(&pf.def_id)?;
                (d.kind == FormationKind::SealingArray).then_some((
                    e,
                    *p,
                    pf.def_id.clone(),
                    pf.owner_id,
                    pf.spirit_stones,
                    pf.siphon_qi,
                    pf.ancient_seal,
                ))
            })
            .collect()
    };

    for (arr_e, fpos, def_id, owner_id, stones, siphon_qi, _ancient) in arrays {
        let rad = reg.formations.get(&def_id).map_or(2, |d| d.radius);
        let prisoners: Vec<Entity> = {
            let mut q = world.query_filtered::<(Entity, &GridPos, &StableId), (With<Health>, Without<Dead>)>();
            q.iter(world)
                .filter(|(_, p, sid)| sid.0 != owner_id && p.chebyshev(fpos) <= rad)
                .map(|(e, _, _)| e)
                .collect()
        };
        if prisoners.is_empty() || stones == 0 {
            continue;
        }

        if siphon_qi {
            for &p in &prisoners {
                if let Some(mut qi) = world.get_mut::<Qi>(p) {
                    qi.current = (qi.current - 3).max(0);
                }
                if let Some(mut hp) = world.get_mut::<Health>(p)
                    && hp.current > 4
                {
                    hp.current -= 1;
                }
            }
            if let Some(owner_e) = world
                .query_filtered::<(Entity, &StableId), With<DirectPlayerControl>>()
                .iter(world)
                .find(|(_, s)| s.0 == owner_id)
                .map(|(e, _)| e)
            {
                crate::cultivation::add_heart_demon(world, owner_e, 1, -2);
                push_log_seen(
                    world,
                    &[arr_e, owner_e],
                    "The Sealing Array siphons prisoner qi into your spiritual pool (-2 karma).",
                );
            }
        }

        let locked_prison = crate::crafts::formation_in_resonance(
            world,
            arr_e,
            crate::crafts::GrandResonance::HeavenLockingPrison,
        );
        if !on_spirit_vein(world, fpos) && (!locked_prison || tick.is_multiple_of(90)) {
            let next = stones.saturating_sub(1);
            if let Some(mut pf) = world.get_mut::<PlacedFormation>(arr_e) {
                pf.spirit_stones = next;
            }
            if next == 0 {
                // Breakout! Prisoners scatter out and seek vengeance.
                for &p in &prisoners {
                    world.entity_mut(p).remove::<NeutralAi>().insert(HostileAi);
                    if let Some(mid) = world.get::<NemesisMark>(p).map(|m| m.0)
                        && let Some(rec) = world.resource_mut::<NemesisBoard>().get_mut(mid)
                    {
                        rec.grudge = (rec.grudge + 35).min(100);
                    }
                }
                if let Some(mut pq) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
                    pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                        cx: fpos.x,
                        cy: fpos.y,
                        cells: vec![(fpos.x, fpos.y)],
                        motif: "ink_seal".to_string(),
                        color_slot: 26,
                        shockwave: true,
                    });
                }
                push_log_seen(
                    world,
                    &[arr_e],
                    "A Sealing Array runs dry of spirit stones and shatters, captives break free in fury!",
                );
                if world.get_entity(arr_e).is_ok() {
                    world.despawn(arr_e);
                }
            } else if !locked_prison && tick.is_multiple_of(180) && world.resource_mut::<SimRng>().chance(22) {
                // Faction rescue attempt when holding a named prisoner without endless vein lock or illusion veil.
                spawn_rescue_raider(world, fpos, prisoners[0]);
            }
        }
    }
}

fn spawn_rescue_raider(world: &mut World, seal_pos: GridPos, prisoner: Entity) {
    let faction = world.get::<Faction>(prisoner).map_or_else(|| "black_wind_bandits".to_string(), |f| f.0.clone());
    let kind = if faction.contains("azure") {
        "sect_disciple"
    } else if faction.contains("emerald") {
        "masked_cutthroat"
    } else {
        "jackal_bandit"
    };
    let Some(def) = world.resource::<ContentRegistry>().creatures.get(kind).cloned() else { return };
    let spot = {
        let map = world.resource::<TileMap>();
        Direction::ALL
            .iter()
            .map(|d| {
                let (dx, dy) = d.delta();
                GridPos::new(seal_pos.x + dx * 3, seal_pos.y + dy * 3)
            })
            .find(|p| map.in_bounds(*p) && map.is_walkable(*p))
            .unwrap_or(seal_pos)
    };
    let sid = {
        let mut n = world.resource_mut::<crate::sim::NextStableId>();
        n.0 += 1;
        StableId(n.0)
    };
    let body = Body {
        parts: def
            .body
            .as_ref()
            .and_then(|bp| world.resource::<ContentRegistry>().body_plans.get(bp))
            .map(|p| p.parts.iter().map(BodyPart::from_def).collect())
            .unwrap_or_default(),
    };
    let ent = world.spawn((
        (
            sid,
            CreatureKind(def.id.clone()),
            DisplayName(format!("{} rescue raider", faction.replace('_', " "))),
            Appearance { glyph: def.glyph, palette_index: def.palette_index.0, sprite: def.sprite.clone() },
            spot,
        ),
        (
            Energy { current: 0, speed: def.speed },
            Health { current: def.max_hp, max: def.max_hp },
            Combat { damage: def.damage, accuracy: def.accuracy, armor: def.armor },
            Faction(faction),
            Vision { radius: def.sight_radius },
        ),
        (
            BlocksMovement,
            HostileAi,
            Intent::default(),
            AutoTravel(Some(seal_pos)),
            Viewshed::default(),
            body,
            Inventory { items: Vec::new(), capacity: def.carry_capacity },
            Wallet::default(),
            crate::skills::LearnedSkills::default(),
        ),
    ));
    let spawned = ent.id();
    push_log_seen(world, &[spawned], "A faction rescue party slips onto the floor to break your Sealing Array!");
}

impl crate::sim::Simulation {
    pub fn sealing_array_action(&mut self, array: Entity, act: SealingArrayAction) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let apos = self.world().get::<GridPos>(array).copied().ok_or("Array missing.")?;
        let pf = self.world().get::<PlacedFormation>(array).cloned().ok_or("Not a placed formation.")?;
        let is_seal = self
            .content()
            .formations
            .get(&pf.def_id)
            .is_some_and(|d| d.kind == FormationKind::SealingArray);
        if !is_seal {
            return Err("That formation is not a Sealing Array.".to_string());
        }
        let rad = self.content().formations.get(&pf.def_id).map_or(2, |d| d.radius);
        if ppos.chebyshev(apos) > rad + 1 {
            return Err("Move closer to adjust the Sealing Array pillars.".to_string());
        }
        let arr_sid = self.world().get::<StableId>(array).map_or(0, |s| s.0);
        let msg = match act {
            SealingArrayAction::FeedStones(n) => {
                let count = n.max(1);
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.spend(CurrencyKind::SpiritStone, count));
                if !paid {
                    return Err(format!("Need {count} low-grade Spirit Stone(s) in pouch to charge the array."));
                }
                let gain = count * 10 + skill_level(self.world(), player, SkillId::ArrayComprehension) as u32 * 2;
                let total = if let Some(mut pfm) = self.world_mut().get_mut::<PlacedFormation>(array) {
                    pfm.spirit_stones = pfm.spirit_stones.saturating_add(gain);
                    pfm.spirit_stones
                } else {
                    gain
                };
                crate::skills::practice(self.world_mut(), player, SkillId::ArrayComprehension, 2);
                format!("You slot {count} Spirit Stone(s) into the array pillars (Charge: {total}).")
            }
            SealingArrayAction::ToggleSiphon => {
                let on = if let Some(mut pfm) = self.world_mut().get_mut::<PlacedFormation>(array) {
                    pfm.siphon_qi = !pfm.siphon_qi;
                    pfm.siphon_qi
                } else {
                    false
                };
                if on {
                    "You invert the inner runes, captive qi now bleeds into nearby furnaces and meditation (-Karma).".to_string()
                } else {
                    "You halt captive qi siphoning; the Sealing Array holds passively.".to_string()
                }
            }
            SealingArrayAction::Dismantle => {
                let flag_id = crate::crafts::formation_flag_item_for(self.world(), &pf.def_id);
                if self.world().get_entity(array).is_ok() {
                    self.world_mut().despawn(array);
                }
                let _ = self.spawn_item_entity(&flag_id, None).map(|item| {
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(item);
                    }
                });
                format!("You collapse the Sealing Array pillars and recover [{flag_id}].")
            }
        };
        self.push_replay(crate::save::ReplayCommand::SealingArrayAction { array: arr_sid, act });
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn ancient_prisoner_action(&mut self, prisoner: Entity, act: AncientPrisonerAction) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let epos = self.world().get::<GridPos>(prisoner).copied().ok_or("Prisoner missing.")?;
        if ppos.chebyshev(epos) > 3 {
            return Err("Stand closer to the ancient seal to parley.".to_string());
        }
        let info = self.world().get::<AncientPrisoner>(prisoner).cloned().ok_or("No ancient seal on that person.")?;
        let psid = self.world().get::<StableId>(prisoner).map_or(0, |s| s.0);
        let (pname, _) = label(self.world(), prisoner);

        let seal_entity = {
            let mut q = self.world_mut().query::<(Entity, &GridPos, &PlacedFormation)>();
            q.iter(self.world())
                .find(|(_, p, pf)| pf.ancient_seal && p.chebyshev(epos) <= 4)
                .map(|(e, ..)| e)
        };

        let msg = match act {
            AncientPrisonerAction::BargainSkill => {
                if info.bargained {
                    return Err(format!("{pname} has already shared their secret art with you."));
                }
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.spend(CurrencyKind::SpiritStone, 2));
                if !paid {
                    return Err("Offer 2 Spirit Stones to feed the starved ancient cultivator during parley.".to_string());
                }
                awaken_or_boost(self.world_mut(), player, SkillRef::Unique(info.skill_id), 1);
                if let Some(mut ap) = self.world_mut().get_mut::<AncientPrisoner>(prisoner) {
                    ap.bargained = true;
                }
                format!("{pname} laughs hoarsely and transmits their lost secret art across the chains!")
            }
            AncientPrisonerAction::ReinforceSeal => {
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.spend(CurrencyKind::SpiritStone, 2));
                if !paid {
                    return Err("Need 2 Spirit Stones to mend the ancient seal.".to_string());
                }
                if let Some(se) = seal_entity
                    && let Some(mut pf) = self.world_mut().get_mut::<PlacedFormation>(se)
                {
                    pf.spirit_stones = pf.spirit_stones.saturating_add(25);
                }
                crate::cultivation::add_heart_demon(self.world_mut(), player, 0, 6);
                crate::skills::practice(self.world_mut(), player, SkillId::ArrayComprehension, 3);
                "You drive new golden runes into the ancient seal (+6 karma, seal reinforced)!".to_string()
            }
            AncientPrisonerAction::BreakSeal => {
                if let Some(se) = seal_entity
                    && self.world().get_entity(se).is_ok()
                {
                    self.world_mut().despawn(se);
                }
                if let Some(mut pq) = self.world_mut().get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
                    pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                        cx: epos.x,
                        cy: epos.y,
                        cells: vec![(epos.x, epos.y)],
                        motif: "ink_seal".to_string(),
                        color_slot: if info.righteous { 29 } else { 26 },
                        shockwave: true,
                    });
                }
                self.world_mut().entity_mut(prisoner).remove::<AncientPrisoner>();
                if info.righteous {
                    crate::cultivation::add_heart_demon(self.world_mut(), player, 0, 8);
                    crate::social::remember(self.world_mut(), prisoner, player, "freed me from an ancient seal", 55, false);
                    if let Some(mid) = self.world().get::<StableId>(player).map(|s| s.0) {
                        self.world_mut().entity_mut(prisoner).insert(Companion { leader: mid });
                    }
                    format!("Nine spirit chains snap! Grateful hermit {pname} pledges to travel with you (+8 karma)!")
                } else {
                    crate::cultivation::add_heart_demon(self.world_mut(), player, 5, -10);
                    self.world_mut().entity_mut(prisoner).remove::<NeutralAi>().insert(HostileAi);
                    format!("Nine spirit chains shatter, demonic old monster {pname} bursts free in crimson laughter!")
                }
            }
        };

        self.push_replay(crate::save::ReplayCommand::AncientPrisonerAction { prisoner: psid, act });
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
