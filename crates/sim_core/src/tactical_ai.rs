//! Batch 2 (`v0.5.30`): Tactical Enemy AI, 1-Turn Intent Telegraphs, and Elite Quirks.
//! Drives all 8 data-driven `TacticalArchetype` behaviors through the existing `decide_ai_action`
//! schedule system (zero extra Bevy schedule systems).

use crate::components::*;
use crate::content::{ContentRegistry, Element, ItemCategory, TacticalArchetype};
use crate::events::MessageLog;
use crate::fov::TileSet;
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::rng::SimRng;
use crate::scene_popups::{ScenePopupQueue, VfxEvent};
use crate::surfaces::{SurfaceKind, SurfaceMap};
use crate::systems::{CurrentActor, GameTime, capitalize};
use crate::tactical_realms::{GroundTelegraph, PendingTelegraphs, TelegraphShape};
use bevy_ecs::prelude::*;
use std::collections::BTreeMap;

/// Entry point called by `systems::decide_ai_action` for each hostile turn.
pub fn decide_hostile_turn(world: &mut World, weiya_cd: &mut BTreeMap<(u64, u64), u64>) {
    let Some(actor) = world.resource::<CurrentActor>().0 else {
        return;
    };
    let Ok(er) = world.get_entity(actor) else {
        return;
    };
    if er.get::<HostileAi>().is_none() || er.get::<Dead>().is_some() {
        return;
    }
    if er.get::<Intent>().is_none_or(|i| i.0.is_some()) {
        return;
    }

    let Some(a_sid) = er.get::<StableId>().copied() else { return };
    let a_name = er.get::<DisplayName>().map_or_else(|| "foe".to_string(), |n| n.0.clone());
    let Some(pos) = er.get::<GridPos>().copied() else { return };
    let Some(faction) = er.get::<Faction>().map(|f| f.0.clone()) else { return };
    let Some(visible) = er.get::<Viewshed>().map(|v| v.visible.clone()) else { return };
    let a_fp = er.get::<MultiTileFootprint>().copied().unwrap_or(MultiTileFootprint { width: 1, height: 1 });
    let a_kind = er.get::<CreatureKind>().map(|k| k.0.clone()).unwrap_or_default();
    let is_boss = er.get::<crate::dungeon::RealmGuardian>().is_some();
    let a_puppet = er.get::<CorpsePuppet>().is_some();
    let a_duelist = er.get::<HonorDuelist>().is_some();
    let my_realm = er.get::<Cultivation>().map(|c| c.realm.clone());
    let (hp_cur, hp_max) = er.get::<Health>().map_or((20, 20), |h| (h.current, h.max.max(1)));
    let combat_dmg = er.get::<Combat>().map_or(crate::content::IntRange { min: 3, max: 5 }, |c| c.damage);
    let stunned = er.get::<CombatStatus>().is_some_and(|cs| cs.stunned_turns > 0);
    let in_tutorial = world.get_resource::<crate::tutorial::TutorialState>().is_some_and(|t| t.active);

    // 1. Stunned enemies cancel any pending windup intent and wait cleanly (resolve_intent ticks stun).
    if stunned {
        if let Some(mut ts) = world.get_mut::<TacticalState>(actor) {
            ts.intent = None;
            ts.intent_dir = None;
            ts.intent_target = None;
        }
        set_intent(world, actor, Action::Wait);
        return;
    }

    if in_tutorial && matches!(a_kind.as_str(), "bronze_puppet" | "jade_automaton_puppet" | "star_golem_puppet") {
        set_intent(world, actor, Action::Wait);
        return;
    }

    let (tactic, my_tier, idle_wait_pct, creature_sight) = {
        let reg = world.resource::<ContentRegistry>();
        let cdef = reg.creatures.get(&a_kind);
        let t = cdef.map_or(TacticalArchetype::Standard, |d| d.tactic);
        let tier = my_realm.as_deref().and_then(|r| reg.realms.get(r)).map_or(0, |r| r.order);
        let sight = cdef.map_or(7, |d| d.sight_radius);
        (t, tier, reg.rules.ai_idle_wait_percent, sight)
    };
    let time_ticks = world.resource::<GameTime>().ticks;

    // 2. Tick down cooldown and braced turns.
    if let Some(mut ts) = world.get_mut::<TacticalState>(actor) {
        if ts.cooldown > 0 {
            ts.cooldown -= 1;
        }
        if ts.braced_turns > 0 {
            ts.braced_turns -= 1;
            if ts.braced_turns == 0 && ts.intent == Some(EnemyIntentKind::Brace) {
                ts.intent = None;
            }
        }
        if ts.intent == Some(EnemyIntentKind::Flee) && hp_cur * 100 > hp_max * 35 && !ts.carrying_loot {
            ts.intent = None;
        }
    }

    // 3. Clear lingering Array intent if no telegraph remains for this caster.
    let has_own_telegraph = world
        .get_resource::<PendingTelegraphs>()
        .is_some_and(|pt| pt.entries.iter().any(|t| t.source_sid == a_sid.0));
    if !has_own_telegraph
        && world.get::<TacticalState>(actor).is_some_and(|ts| ts.intent == Some(EnemyIntentKind::Array))
        && let Some(mut ts) = world.get_mut::<TacticalState>(actor)
    {
        ts.intent = None;
        ts.intent_target = None;
    }

    let immune_fear = a_puppet
        || a_duelist
        || is_boss
        || world.get::<ConstructPuppet>(actor).is_some()
        || matches!(a_kind.as_str(), "bronze_puppet" | "jade_automaton_puppet" | "star_golem_puppet");
    let riding_host = world
        .get_resource::<crate::ascension_paths::AscensionPathsState>()
        .is_some_and(|a| a.xinmo.riding_host);

    // 4. Locate closest visible enemy target (preserving Weiya fear & social Enemy/Nemesis checks).
    let target_info = {
        let mut best: Option<(i32, u64, Entity, u64, GridPos, bool, bool, String)> = None;
        let mut q = world.query_filtered::<(
            Entity,
            &StableId,
            &DisplayName,
            &GridPos,
            &Faction,
            Option<&Cultivation>,
            Option<&AuraStance>,
            Option<&crate::persona_stats::PersonaStats>,
            Has<DirectPlayerControl>,
        ), (With<BlocksMovement>, Without<Dead>)>();
        let reg = world.resource::<ContentRegistry>();
        let social = world.resource::<crate::social::SocialGraph>();
        let asc = world.get_resource::<crate::ascension_paths::AscensionPathsState>();
        for (e, o_sid, o_name, p, f, o_cult, o_stance, o_pstats, o_player) in q.iter(world) {
            if e == actor || (o_player && riding_host) {
                continue;
            }
            if !visible.contains(*p) {
                continue;
            }
            let personal_foe = social.get(a_sid, *o_sid).is_some_and(|r| {
                r.bonds.contains(&crate::social::Bond::Enemy)
                    || r.bonds.contains(&crate::social::Bond::Nemesis)
            });
            if f.0 == faction && !personal_foe {
                continue;
            }
            let dist = a_fp.chebyshev_to(pos, *p);
            let mut o_tier = o_cult.and_then(|c| reg.realms.get(&c.realm)).map_or(0, |r| r.order);
            if o_player && let Some(ap) = asc {
                let body_equiv: u32 = match ap.tixiu.realm.tier() {
                    0 => 0, 1 => 1, 2 => 2, 3 => 3, 4 => 4, 5 => 5, 6 => 7, 7 => 9, 8 => 10, _ => 11,
                };
                let soul_equiv: u32 = match ap.soul.soul_tier {
                    0 => 0, 1 => 2, 2 => 4, 3 => 6, 4 => 8, 5 => 10, _ => 11,
                };
                o_tier = o_tier.max(body_equiv).max(soul_equiv);
            }
            let stance = o_stance.copied().unwrap_or(AuraStance::Restrained);
            let pres = o_pstats.map_or(50, |s| s.presence);
            let max_rad = if pres >= 85 { 7 } else { 6 };
            let frightened = !immune_fear
                && stance == AuraStance::Unleashed
                && o_tier >= my_tier + 2
                && pos.chebyshev(*p) <= max_rad;
            let key = (dist, o_sid.0);
            if best.as_ref().is_none_or(|(bd, bsid, ..)| key < (*bd, *bsid)) {
                best = Some((dist, o_sid.0, e, o_sid.0, *p, frightened, o_player, o_name.0.clone()));
            }
        }
        best.map(|(d, _, e, sid, p, fr, op, nm)| (e, sid, p, d, fr, op, nm))
    };

    // 5. Elite Quirk: Qi-Draining Aura ticks on adjacent enemies.
    let quirk = world.get::<TacticalState>(actor).and_then(|ts| ts.quirk);
    if quirk == Some(EliteQuirk::QiDrainingAura) && !in_tutorial
        && let Some((t_ent, _, t_pos, t_dist, _, _, t_name)) = &target_info
        && *t_dist <= 1
    {
        let drained = if let Some(mut q) = world.get_mut::<Qi>(*t_ent) {
            let d = q.current.min(3);
            q.current -= d;
            d
        } else {
            0
        };
        if drained > 0 {
            if let Some(mut hp) = world.get_mut::<Health>(actor) {
                hp.current = (hp.current + 2).min(hp.max);
            }
            world.resource_mut::<ScenePopupQueue>().push_floating(*t_pos, format!("-{drained} Qi (Drain)"), "qi");
            world.resource_mut::<MessageLog>().push(
                time_ticks,
                format!("{}'s Qi-Draining Aura siphons {drained} Qi from {t_name}!", capitalize(&a_name)),
            );
        }
    }

    // Build occupancy map for movement decisions.
    let map = world.resource::<TileMap>().clone();
    let mut occupied = TileSet::for_map(&map);
    {
        let mut q = world.query_filtered::<(Entity, &GridPos, Option<&MultiTileFootprint>), (With<BlocksMovement>, Without<Dead>)>();
        for (e, p, fp) in q.iter(world) {
            if e == actor {
                continue;
            }
            if let Some(fp) = fp {
                fp.for_each_tile(*p, |t| { occupied.insert(t); });
            } else {
                occupied.insert(*p);
            }
        }
    }
    let is_free = |p: GridPos| -> bool {
        let mut ok = true;
        a_fp.for_each_tile(p, |t| {
            if !map.is_walkable(t) || occupied.contains(t) {
                ok = false;
            }
        });
        ok
    };

    // Build hazard tile set (surface hazards + imminent telegraphs) so smart foes avoid self-harm.
    let mut hazard_cells = TileSet::for_map(&map);
    let fire_immune = quirk == Some(EliteQuirk::FireImmune);
    if let Some(sm) = world.get_resource::<SurfaceMap>() {
        for (&hp, &sc) in &sm.0 {
            let dangerous = match sc.kind {
                SurfaceKind::Fire | SurfaceKind::MagmaPool => !fire_immune,
                SurfaceKind::PoisonMist | SurfaceKind::FrostVent => true,
                _ => false,
            };
            if dangerous {
                hazard_cells.insert(hp);
            }
        }
    }
    if let Some(pt) = world.get_resource::<PendingTelegraphs>() {
        for tg in &pt.entries {
            if tg.turns_left <= 1 {
                for &cp in &tg.cells {
                    hazard_cells.insert(cp);
                }
            }
        }
    }
    let is_safe_free = |p: GridPos| -> bool {
        if !is_free(p) {
            return false;
        }
        let mut safe = true;
        a_fp.for_each_tile(p, |t| {
            if hazard_cells.contains(t) {
                safe = false;
            }
        });
        safe
    };

    // 6. Execute active 1-turn windup intents BEFORE choosing new ones (even if target stepped out of sight).
    if !in_tutorial {
        let ts_snap = world.get::<TacticalState>(actor).cloned();
        if let Some(ts) = ts_snap {
            match ts.intent {
                Some(EnemyIntentKind::Rush) => {
                    if let Some(rdir) = ts.intent_dir {
                        execute_berserker_rush(world, actor, a_sid.0, &a_name, &faction, pos, rdir, combat_dmg, hp_max, time_ticks);
                        set_intent(world, actor, Action::Wait);
                        return;
                    }
                }
                Some(EnemyIntentKind::Aim) => {
                    if let Some(atgt) = ts.intent_target {
                        execute_skirmisher_bolt(world, actor, a_sid.0, &a_name, pos, atgt, my_tier, time_ticks);
                        set_intent(world, actor, Action::Wait);
                        return;
                    }
                }
                Some(EnemyIntentKind::Heal) => {
                    execute_self_preserver_heal(world, actor, &a_name, pos, hp_max, time_ticks);
                    set_intent(world, actor, Action::Wait);
                    return;
                }
                _ => {}
            }
        }
    }

    // 7. Looter carrying loot flees toward the nearest stairs even when no target is visible.
    if !in_tutorial && tactic == TacticalArchetype::Looter && world.get::<TacticalState>(actor).is_some_and(|t| t.carrying_loot) {
        let act = looter_flee_step(world, actor, &a_name, pos, &map, target_info.as_ref().map(|t| t.2), is_free, time_ticks);
        set_intent(world, actor, act);
        return;
    }

    // 8. Handle Weiya fear/cowering.
    if let Some((_, o_sid, tpos, _, true, o_player, o_name)) = &target_info {
        if weiya_cd.len() > 256 {
            weiya_cd.retain(|_, &mut expiry| expiry > time_ticks);
        }
        let cd = weiya_cd.get(&(a_sid.0, *o_sid)).copied().unwrap_or(0);
        if time_ticks >= cd {
            weiya_cd.insert((a_sid.0, *o_sid), time_ticks + 30);
            let whose = if *o_player { "your".to_string() } else { format!("{o_name}'s") };
            world.resource_mut::<MessageLog>().push(
                time_ticks,
                format!("{} trembles before {whose} unleashed Realm Pressure and backs away!", capitalize(&a_name)),
            );
            world.resource_mut::<ScenePopupQueue>().push_floating(pos, "Cowers! (Weiya)", "weiya");
        }
        let act = if in_tutorial {
            Action::Wait
        } else {
            best_step_away_t(pos, *tpos, is_free).map_or(Action::Wait, Action::Move)
        };
        set_intent(world, actor, act);
        return;
    }

    // 9. Looter seeks visible floor loot before fighting.
    if !in_tutorial && tactic == TacticalArchetype::Looter
        && let Some(act) = looter_seek_item(world, actor, &a_name, pos, &visible, creature_sight, is_free, time_ticks)
    {
        set_intent(world, actor, act);
        return;
    }

    // 9b. Rival Expedition squadmates mend wounded allies even when no enemy is currently in view.
    if world.get::<RivalExpeditionMember>(actor).is_some() && !in_tutorial {
        let squad_cd = world.get::<TacticalState>(actor).map_or(0, |t| t.cooldown);
        if squad_cd == 0 {
            let wounded_ally = world.iter_entities().find_map(|er| {
                if er.id() == actor || er.get::<Dead>().is_some() || er.get::<RivalExpeditionMember>().is_none() {
                    return None;
                }
                if !er.get::<Faction>().is_some_and(|f| f.0 == faction) {
                    return None;
                }
                let gp = er.get::<GridPos>().copied()?;
                if gp.chebyshev(pos) > 4 {
                    return None;
                }
                let hp = er.get::<Health>()?;
                if hp.current * 100 >= hp.max.max(1) * 55 {
                    return None;
                }
                let aname = er.get::<DisplayName>().map_or_else(|| "ally".to_string(), |d| d.0.clone());
                Some((er.id(), gp, (hp.max * 22 / 100).max(6), aname))
            });
            if let Some((ae, apos, heal_amt, aname)) = wounded_ally {
                if let Some(mut hp) = world.get_mut::<Health>(ae) {
                    hp.current = (hp.current + heal_amt).min(hp.max);
                }
                if let Some(mut cs) = world.get_mut::<CombatStatus>(ae) {
                    cs.stunned_turns = cs.stunned_turns.saturating_sub(1);
                }
                ensure_tactical(world, actor).cooldown = 4;
                let mut q = world.resource_mut::<ScenePopupQueue>();
                q.push_vfx(VfxEvent::Beam {
                    from_x: pos.x, from_y: pos.y, to_x: apos.x, to_y: apos.y, motif: "lotus_bloom".to_string(), color_slot: 22,
                });
                q.push_floating(apos, format!("SECT MEND! +{heal_amt}"), "heal");
                world.resource_mut::<MessageLog>().push(
                    time_ticks,
                    format!("{} channels a Sect Mend talisman onto {aname} (+{heal_amt} HP)!", capitalize(&a_name)),
                );
                set_intent(world, actor, Action::Wait);
                return;
            }
        }
    }

    // 10. No visible target: track cover for Ambushers and wander calmly.
    let Some((t_ent, _, tpos, dist, _, t_is_player, _)) = target_info else {
        if tactic == TacticalArchetype::Ambusher && is_cover_cell(world, &map, pos) {
            ensure_tactical(world, actor).stealth_ready = true;
        }
        let act = if in_tutorial || world.resource_mut::<SimRng>().chance(idle_wait_pct) {
            Action::Wait
        } else {
            let dir = Direction::ALL[world.resource_mut::<SimRng>().below(8) as usize];
            if is_free(pos.step(dir)) { Action::Move(dir) } else { Action::Wait }
        };
        set_intent(world, actor, act);
        return;
    };

    if in_tutorial {
        let act = if dist <= 1 { Action::Attack(t_ent) } else { Action::Wait };
        set_intent(world, actor, act);
        return;
    }

    // 11. Giant 2x2 / RealmGuardian crushing ground telegraph (Phase-2 faster + elemental + Line5).
    let in_phase2 = world.get::<TacticalState>(actor).is_some_and(|t| t.boss_phase2);
    let telegraph_cadence = if in_phase2 { 3 } else { 4 };
    if (a_fp.width >= 2 || a_fp.height >= 2 || is_boss)
        && dist <= 5
        && time_ticks.is_multiple_of(telegraph_cadence)
        && !has_own_telegraph
        && let Some(mut pt) = world.get_resource_mut::<PendingTelegraphs>()
    {
        let shape = if in_phase2 {
            match (time_ticks / 3) % 3 {
                0 => TelegraphShape::Cross5,
                1 => TelegraphShape::Ring3x3,
                _ => TelegraphShape::Line5(Direction::toward(pos, tpos).unwrap_or(Direction::E)),
            }
        } else if time_ticks.is_multiple_of(8) {
            TelegraphShape::Cross5
        } else {
            TelegraphShape::Ring3x3
        };
        let cells: Vec<GridPos> = shape.cells_around(tpos).into_iter().filter(|p| map.in_bounds(*p)).collect();
        pt.next_id = pt.next_id.wrapping_add(1);
        let tid = pt.next_id;
        let base_dmg = 14 + my_tier as i32 * 4;
        let dmg = if in_phase2 { (base_dmg * 125 + 50) / 100 } else { base_dmg };
        let elem = in_phase2.then(|| caster_element(&a_kind, time_ticks));
        pt.entries.push(GroundTelegraph {
            id: tid,
            source_sid: a_sid.0,
            label: format!("{} {}", capitalize(&a_name), if in_phase2 { "Calamity" } else { "Crush" }),
            center: tpos,
            cells,
            turns_left: 2,
            damage: dmg,
            element: elem,
            is_tribulation: false,
        });
        world.resource_mut::<MessageLog>().push(
            time_ticks,
            format!(
                "Danger! {} winds up a {} strike (2 turns to dodge)!",
                capitalize(&a_name),
                if in_phase2 { "Phase-II calamity" } else { "crushing" }
            ),
        );
        world.resource_mut::<ScenePopupQueue>().push_floating(tpos, if in_phase2 { "CALAMITY! (2t)" } else { "Telegraph! (2t)" }, "danger");
        set_intent(world, actor, Action::Wait);
        return;
    }

    // 11b. Rival Expedition Squad coordination: wind up aimed Qi Bolt when target is visible at range.
    if world.get::<RivalExpeditionMember>(actor).is_some() && !in_tutorial && t_is_player {
        let squad_cd = world.get::<TacticalState>(actor).map_or(0, |t| t.cooldown);
        if squad_cd == 0 && (2..=5).contains(&dist) && clear_los(&map, pos, tpos) {
            let mut ts = ensure_tactical(world, actor);
            ts.intent = Some(EnemyIntentKind::Aim);
            ts.intent_target = Some(tpos);
            ts.cooldown = 3;
            world.resource_mut::<ScenePopupQueue>().push_floating(pos, "Aiming! (1t)", "danger");
            world.resource_mut::<MessageLog>().push(
                time_ticks,
                format!("{} locks onto you with a coordinated Qi Bolt (1 turn to break line of sight)!", capitalize(&a_name)),
            );
            set_intent(world, actor, Action::Wait);
            return;
        }
    }

    // 12. Dispatch across the 8 Tactical Archetypes.
    let cooldown = world.get::<TacticalState>(actor).map_or(0, |t| t.cooldown);
    let braced = world.get::<TacticalState>(actor).map_or(0, |t| t.braced_turns);
    let begged = world.get::<TacticalState>(actor).is_some_and(|t| t.begged_mercy);
    let quirk_used = world.get::<TacticalState>(actor).is_some_and(|t| t.quirk_triggered);

    let act = match tactic {
        TacticalArchetype::Standard => {
            if dist <= 1 {
                Action::Attack(t_ent)
            } else {
                best_step_toward_t(pos, tpos, is_safe_free)
                    .or_else(|| best_step_toward_t(pos, tpos, is_free))
                    .map_or(Action::Wait, Action::Move)
            }
        }
        TacticalArchetype::Skirmisher => {
            if dist <= 2 {
                best_step_away_t(pos, tpos, is_safe_free)
                    .or_else(|| best_step_away_t(pos, tpos, is_free))
                    .map(Action::Move)
                    .unwrap_or_else(|| if dist <= 1 { Action::Attack(t_ent) } else { Action::Wait })
            } else if (3..=5).contains(&dist) && cooldown == 0 && clear_los(&map, pos, tpos) {
                let mut ts = ensure_tactical(world, actor);
                ts.intent = Some(EnemyIntentKind::Aim);
                ts.intent_target = Some(tpos);
                world.resource_mut::<ScenePopupQueue>().push_floating(pos, "Aiming! (1t)", "danger");
                world.resource_mut::<MessageLog>().push(
                    time_ticks,
                    format!("Danger! {} lines up an aimed Qi Bolt (1 turn to break line of sight)!", capitalize(&a_name)),
                );
                Action::Wait
            } else if dist > 5 {
                best_step_toward_t(pos, tpos, is_safe_free)
                    .or_else(|| best_step_toward_t(pos, tpos, is_free))
                    .map_or(Action::Wait, Action::Move)
            } else {
                best_step_lateral_toward_range(pos, tpos, 4, is_safe_free)
                    .or_else(|| best_step_lateral_toward_range(pos, tpos, 4, is_free))
                    .map_or(Action::Wait, Action::Move)
            }
        }
        TacticalArchetype::Ambusher => {
            if is_cover_cell(world, &map, pos) {
                ensure_tactical(world, actor).stealth_ready = true;
            }
            if cooldown > 0 && dist <= 1 {
                best_step_toward_cover(world, &map, pos, tpos, is_free)
                    .map(Action::Move)
                    .unwrap_or(Action::Attack(t_ent))
            } else if dist <= 1 {
                Action::Attack(t_ent)
            } else {
                best_step_toward_prefer_cover(world, &map, pos, tpos, is_free).map_or(Action::Wait, Action::Move)
            }
        }
        TacticalArchetype::PackFlanker => {
            let ally_adj = find_ally_adjacent_to(world, actor, &faction, tpos);
            if dist <= 1 {
                Action::Attack(t_ent)
            } else if let Some(ally_pos) = ally_adj {
                best_pincer_step(pos, tpos, ally_pos, is_safe_free)
                    .or_else(|| best_pincer_step(pos, tpos, ally_pos, is_free))
                    .map_or_else(
                        || {
                            best_step_toward_t(pos, tpos, is_safe_free)
                                .or_else(|| best_step_toward_t(pos, tpos, is_free))
                                .map_or(Action::Wait, Action::Move)
                        },
                        Action::Move,
                    )
            } else if dist == 2 && cooldown == 0 && has_nearby_ally(world, actor, &faction, pos, 6) {
                ensure_tactical(world, actor).cooldown = 1;
                best_step_lateral_toward_range(pos, tpos, 2, is_safe_free)
                    .or_else(|| best_step_lateral_toward_range(pos, tpos, 2, is_free))
                    .map_or(Action::Wait, Action::Move)
            } else {
                best_step_toward_t(pos, tpos, is_safe_free)
                    .or_else(|| best_step_toward_t(pos, tpos, is_free))
                    .map_or(Action::Wait, Action::Move)
            }
        }
        TacticalArchetype::ArrayCaster => {
            if dist <= 2 && has_nearby_ally(world, actor, &faction, pos, 4) {
                best_step_away_t(pos, tpos, is_free)
                    .map(Action::Move)
                    .unwrap_or_else(|| if dist <= 1 { Action::Attack(t_ent) } else { Action::Wait })
            } else if (2..=6).contains(&dist) && cooldown == 0 && !has_own_telegraph {
                let elem = caster_element(&a_kind, time_ticks);
                let shape = if time_ticks.is_multiple_of(2) { TelegraphShape::Cross5 } else { TelegraphShape::Ring3x3 };
                let cells: Vec<GridPos> = shape.cells_around(tpos).into_iter().filter(|p| map.in_bounds(*p)).collect();
                if let Some(mut pt) = world.get_resource_mut::<PendingTelegraphs>() {
                    pt.next_id = pt.next_id.wrapping_add(1);
                    let tid = pt.next_id;
                    let dmg = 10 + my_tier as i32 * 3;
                    pt.entries.push(GroundTelegraph {
                        id: tid,
                        source_sid: a_sid.0,
                        label: format!("{} Array", capitalize(&a_name)),
                        center: tpos,
                        cells,
                        turns_left: 2,
                        damage: dmg,
                        element: Some(elem),
                        is_tribulation: false,
                    });
                }
                let mut ts = ensure_tactical(world, actor);
                ts.intent = Some(EnemyIntentKind::Array);
                ts.intent_target = Some(tpos);
                ts.cooldown = 4;
                world.resource_mut::<ScenePopupQueue>().push_floating(pos, "Array! (2t)", "danger");
                world.resource_mut::<MessageLog>().push(
                    time_ticks,
                    format!("Danger! {} inscribes a {}-element formation around your feet (2 turns to leave)!", capitalize(&a_name), elem.label()),
                );
                Action::Wait
            } else if dist <= 1 {
                Action::Attack(t_ent)
            } else if dist > 5 {
                best_step_toward_t(pos, tpos, is_safe_free)
                    .or_else(|| best_step_toward_t(pos, tpos, is_free))
                    .map_or(Action::Wait, Action::Move)
            } else {
                Action::Wait
            }
        }
        TacticalArchetype::ShieldBearer => {
            if let Some(w_pos) = find_wounded_ally(world, actor, &faction, pos, 4)
                && pos.chebyshev(w_pos) > 1
                && let Some(step) = best_intercept_step(pos, w_pos, tpos, is_safe_free)
                    .or_else(|| best_intercept_step(pos, w_pos, tpos, is_free))
            {
                Action::Move(step)
            } else if dist <= 2 && braced == 0 && cooldown == 0 {
                let mut ts = ensure_tactical(world, actor);
                ts.braced_turns = 2;
                ts.intent = Some(EnemyIntentKind::Brace);
                ts.cooldown = 4;
                world.resource_mut::<ScenePopupQueue>().push_floating(pos, "IRON BRACE!", "status");
                world.resource_mut::<MessageLog>().push(
                    time_ticks,
                    format!("{} plants its guard into Iron Brace (reflects plain melee; break with aimed/piercing strike)!", capitalize(&a_name)),
                );
                Action::Wait
            } else if dist <= 1 {
                Action::Attack(t_ent)
            } else {
                best_step_toward_t(pos, tpos, is_safe_free)
                    .or_else(|| best_step_toward_t(pos, tpos, is_free))
                    .map_or(Action::Wait, Action::Move)
            }
        }
        TacticalArchetype::SelfPreserver => {
            if hp_cur * 100 <= hp_max * 35 {
                let has_heal_item = find_healing_item(world, actor).is_some();
                if cooldown == 0 && (has_heal_item || !quirk_used) {
                    let mut ts = ensure_tactical(world, actor);
                    ts.intent = Some(EnemyIntentKind::Heal);
                    world.resource_mut::<ScenePopupQueue>().push_floating(pos, "Healing! (1t)", "heal");
                    world.resource_mut::<MessageLog>().push(
                        time_ticks,
                        format!("Danger! {} reaches for a healing elixir (1 turn to interrupt)!", capitalize(&a_name)),
                    );
                    Action::Wait
                } else if hp_cur * 100 <= hp_max * 22 && !begged {
                    let mut ts = ensure_tactical(world, actor);
                    ts.begged_mercy = true;
                    ts.intent = Some(EnemyIntentKind::Flee);
                    drop_mercy_loot(world, actor, pos);
                    let mut cur = pos;
                    for _ in 0..2 {
                        if let Some(d) = best_step_away_t(cur, tpos, is_free) {
                            cur = cur.step(d);
                        } else {
                            break;
                        }
                    }
                    if cur != pos {
                        if let Some(mut gp) = world.get_mut::<GridPos>(actor) {
                            *gp = cur;
                        }
                        world.resource_mut::<ScenePopupQueue>().push_vfx(VfxEvent::Afterimage {
                            from_x: pos.x, from_y: pos.y, to_x: cur.x, to_y: cur.y, color_slot: 30,
                        });
                    }
                    world.resource_mut::<ScenePopupQueue>().push_floating(cur, "MERCY!", "callout");
                    world.resource_mut::<MessageLog>().push(
                        time_ticks,
                        format!("{} begs for mercy, tosses loot aside, and flees with Cloud Step!", capitalize(&a_name)),
                    );
                    Action::Wait
                } else {
                    ensure_tactical(world, actor).intent = Some(EnemyIntentKind::Flee);
                    best_step_away_t(pos, tpos, is_free).map_or(Action::Wait, Action::Move)
                }
            } else if dist <= 1 {
                Action::Attack(t_ent)
            } else {
                best_step_toward_t(pos, tpos, is_free).map_or(Action::Wait, Action::Move)
            }
        }
        TacticalArchetype::Berserker => {
            let dx = tpos.x - pos.x;
            let dy = tpos.y - pos.y;
            let aligned = dx == 0 || dy == 0 || dx.abs() == dy.abs();
            if (2..=4).contains(&dist)
                && aligned
                && cooldown == 0
                && let Some(rdir) = Direction::toward(pos, tpos)
                && map.is_walkable(pos.step(rdir))
            {
                let mut ts = ensure_tactical(world, actor);
                ts.intent = Some(EnemyIntentKind::Rush);
                ts.intent_dir = Some(rdir);
                ts.intent_target = Some(tpos);
                world.resource_mut::<ScenePopupQueue>().push_floating(pos, "BULL RUSH! (1t)", "danger");
                world.resource_mut::<MessageLog>().push(
                    time_ticks,
                    format!("Danger! {} lowers its shoulders for a 2-tile Bull-Rush (sidestep into a wall to stun it)!", capitalize(&a_name)),
                );
                Action::Wait
            } else if dist <= 1 {
                Action::Attack(t_ent)
            } else {
                best_step_toward_t(pos, tpos, is_free).map_or(Action::Wait, Action::Move)
            }
        }
        TacticalArchetype::Looter => {
            if dist <= 1 {
                Action::Attack(t_ent)
            } else {
                best_step_toward_t(pos, tpos, is_safe_free)
                    .or_else(|| best_step_toward_t(pos, tpos, is_free))
                    .map_or(Action::Wait, Action::Move)
            }
        }
    };

    set_intent(world, actor, act);
}

fn ensure_tactical(world: &mut World, actor: Entity) -> Mut<'_, TacticalState> {
    if world.get::<TacticalState>(actor).is_none() {
        world.entity_mut(actor).insert(TacticalState::default());
    }
    world.get_mut::<TacticalState>(actor).expect("inserted")
}

/// Awaken a boss's Phase-2 transition at <= 50% HP: clear stun, brace, heal 12%, paint elemental
/// surfaces around the arena, and declare an immediate 2-turn calamity telegraph.
pub fn trigger_boss_phase2(world: &mut World, boss: Entity) {
    let Some(pos) = world.get::<GridPos>(boss).copied() else { return };
    let bsid = world.get::<StableId>(boss).map_or(0, |s| s.0);
    let bname = world.get::<DisplayName>(boss).map_or_else(|| "Boss".to_string(), |d| d.0.clone());
    let bkind = world.get::<CreatureKind>(boss).map(|k| k.0.clone()).unwrap_or_default();
    let ticks = world.resource::<GameTime>().ticks;
    let elem = caster_element(&bkind, ticks);
    let fire_immune = world.get::<TacticalState>(boss).is_some_and(|t| t.quirk == Some(EliteQuirk::FireImmune));
    {
        let mut ts = ensure_tactical(world, boss);
        if ts.boss_phase2 {
            return;
        }
        ts.boss_phase2 = true;
        ts.braced_turns = ts.braced_turns.max(1);
    }
    if let Some(mut cs) = world.get_mut::<CombatStatus>(boss) {
        cs.stunned_turns = 0;
    }
    let hp_max = world.get::<Health>(boss).map_or(40, |h| h.max.max(20));
    let heal = (hp_max * 12 / 100).max(5);
    if let Some(mut h) = world.get_mut::<Health>(boss) {
        h.current = (h.current + heal).min(h.max);
    }
    let surf = match elem {
        Element::Fire => SurfaceKind::Fire,
        Element::Water => SurfaceKind::IceSheet,
        Element::Wood => SurfaceKind::PoisonMist,
        _ => SurfaceKind::SteamFog,
    };
    let map = world.resource::<TileMap>().clone();
    let mut painted = 0usize;
    for d in [Direction::N, Direction::S, Direction::E, Direction::W] {
        let np = pos.step(d);
        if map.in_bounds(np) && map.is_walkable(np) && (np != pos || fire_immune) {
            crate::surfaces::place_surface(world, np, surf, Some(6));
            painted += 1;
            if painted >= 4 {
                break;
            }
        }
    }
    let shape = if ticks.is_multiple_of(2) { TelegraphShape::Cross5 } else { TelegraphShape::Ring3x3 };
    let dmg = 16 + (hp_max / 18).max(4);
    crate::tactical_realms::declare_telegraph(
        world,
        bsid,
        pos,
        shape,
        &format!("{} Phase-II", capitalize(&bname)),
        dmg,
        Some(elem),
        2,
    );
    let mut q = world.resource_mut::<ScenePopupQueue>();
    q.push_vfx(VfxEvent::CellBurst {
        cx: pos.x, cy: pos.y, cells: vec![(pos.x, pos.y)], motif: "void_shockwave".to_string(), color_slot: 26, shockwave: true,
    });
    q.push_vfx(VfxEvent::CameraPulse { shake_px: 6, duration_ms: 200, flash_slot: 26 });
    q.push_floating(pos, "PHASE II AWAKENED!", "callout");
    world.resource_mut::<MessageLog>().push(
        ticks,
        format!("{} enters Phase II! Its aura surges (+{heal} HP, {} arena shift)!", capitalize(&bname), surf.label()),
    );
}

fn set_intent(world: &mut World, actor: Entity, act: Action) {
    if let Some(mut i) = world.get_mut::<Intent>(actor) {
        i.0 = Some(act);
    }
}

fn clear_windup(world: &mut World, actor: Entity) {
    if let Some(mut ts) = world.get_mut::<TacticalState>(actor) {
        ts.intent = None;
        ts.intent_dir = None;
        ts.intent_target = None;
    }
}

fn execute_berserker_rush(
    world: &mut World,
    actor: Entity,
    _a_sid: u64,
    a_name: &str,
    faction: &str,
    start: GridPos,
    rdir: Direction,
    combat_dmg: crate::content::IntRange,
    hp_max: i32,
    time_ticks: u64,
) {
    {
        let mut ts = ensure_tactical(world, actor);
        ts.intent = None;
        ts.intent_dir = None;
        ts.intent_target = None;
        ts.cooldown = 4;
    }
    let avg = (combat_dmg.min + combat_dmg.max) / 2;
    let rush_dmg = (avg * 140 / 100).max(6);
    let mut cur = start;
    for _ in 0..2 {
        let next = cur.step(rdir);
        let in_bounds = world.resource::<TileMap>().in_bounds(next);
        let walkable = in_bounds && world.resource::<TileMap>().is_walkable(next);

        // Check if a set-piece prop stands at `next`.
        let setpiece = world.iter_entities().find_map(|er| {
            let pf = er.get::<PlacedFurniture>()?;
            (er.get::<GridPos>().copied() == Some(next)
                && crate::tactical_realms::is_dungeon_setpiece_def(&pf.def_id))
            .then_some(er.id())
        });
        if let Some(fe) = setpiece {
            let _ = crate::tactical_realms::trigger_dungeon_setpiece(world, actor, fe, None);
            cur = next;
            if let Some(mut gp) = world.get_mut::<GridPos>(actor) {
                *gp = cur;
            }
            continue;
        }

        // Check if a living creature stands at `next`.
        let blocker = world.iter_entities().find_map(|er| {
            (er.id() != actor
                && er.get::<Dead>().is_none()
                && er.get::<BlocksMovement>().is_some()
                && er.get::<GridPos>().copied() == Some(next))
            .then(|| {
                let same_fac = er.get::<Faction>().is_some_and(|f| f.0 == faction);
                (er.id(), same_fac, er.get::<DisplayName>().map_or_else(|| "target".to_string(), |d| d.0.clone()))
            })
        });
        if let Some((victim, same_fac, vname)) = blocker {
            if !same_fac {
                if crate::martial_arts::try_yielding_counter_rush(world, victim, actor, rdir) {
                    break;
                }
                world.resource_mut::<ScenePopupQueue>().push_floating(next, "BULL RUSH!", "smash");
                world.resource_mut::<MessageLog>().push(
                    time_ticks,
                    format!("{}'s Bull-Rush slams into {vname} for {rush_dmg} damage!", capitalize(a_name)),
                );
                crate::systems::deal_systemic_damage(world, victim, Some(actor), rush_dmg);
                crate::systems::knockback_entity(world, actor, victim, 12, true);
            }
            break;
        }

        // Wall / obstacle crash self-stun!
        if !walkable {
            let crash_dmg = (hp_max / 10).max(4);
            world.resource_mut::<ScenePopupQueue>().push_vfx(VfxEvent::CameraPulse {
                shake_px: 5, duration_ms: 160, flash_slot: 14,
            });
            world.resource_mut::<ScenePopupQueue>().push_floating(cur, "WALL CRASH! STUNNED!", "smash");
            world.resource_mut::<MessageLog>().push(
                time_ticks,
                format!("{} overshoots its Bull-Rush into stone (-{crash_dmg} HP, stunned 2t)!", capitalize(a_name)),
            );
            crate::systems::deal_systemic_damage(world, actor, None, crash_dmg);
            crate::surfaces::apply_stun(world, actor, 2);
            break;
        }

        cur = next;
        if let Some(mut gp) = world.get_mut::<GridPos>(actor) {
            *gp = cur;
        }
    }
    if cur != start {
        let actor_sid = world.get::<StableId>(actor).map_or(0, |s| s.0);
        world.resource_mut::<ScenePopupQueue>().push_vfx(VfxEvent::Slide {
            entity_sid: actor_sid, from_x: start.x, from_y: start.y, to_x: cur.x, to_y: cur.y, impact: "rush".to_string(),
        });
    }
}

fn execute_skirmisher_bolt(
    world: &mut World,
    actor: Entity,
    _a_sid: u64,
    a_name: &str,
    from: GridPos,
    target: GridPos,
    my_tier: u32,
    time_ticks: u64,
) {
    {
        let mut ts = ensure_tactical(world, actor);
        ts.intent = None;
        ts.intent_target = None;
        ts.cooldown = 2;
    }
    let dmg = 4 + my_tier as i32 * 3;
    let line = TileMap::line(from, target);
    let mut stop = target;
    let mut struck_ent: Option<Entity> = None;
    let mut struck_prop: Option<Entity> = None;
    for cell in line {
        if !world.resource::<TileMap>().in_bounds(cell) || !world.resource::<TileMap>().is_walkable(cell) {
            break;
        }
        stop = cell;
        if let Some(fe) = world.iter_entities().find_map(|er| {
            let pf = er.get::<PlacedFurniture>()?;
            (er.get::<GridPos>().copied() == Some(cell)
                && crate::tactical_realms::is_dungeon_setpiece_def(&pf.def_id))
            .then_some(er.id())
        }) {
            struck_prop = Some(fe);
            break;
        }
        if let Some(v) = world.iter_entities().find_map(|er| {
            (er.id() != actor
                && er.get::<Dead>().is_none()
                && er.get::<Health>().is_some()
                && er.get::<BlocksMovement>().is_some()
                && er.get::<GridPos>().copied() == Some(cell))
            .then_some(er.id())
        }) {
            struck_ent = Some(v);
            break;
        }
    }
    {
        let mut q = world.resource_mut::<ScenePopupQueue>();
        q.push_vfx(VfxEvent::Beam {
            from_x: from.x, from_y: from.y, to_x: stop.x, to_y: stop.y, motif: "sword_beam".to_string(), color_slot: 30,
        });
        q.push_vfx(VfxEvent::CellBurst {
            cx: stop.x, cy: stop.y, cells: vec![(stop.x, stop.y)], motif: "sword_beam".to_string(), color_slot: 30, shockwave: false,
        });
    }
    if let Some(fe) = struck_prop {
        let _ = crate::tactical_realms::trigger_dungeon_setpiece(world, actor, fe, Some(Element::Metal));
    } else if let Some(v) = struck_ent {
        if crate::martial_arts::try_swift_or_orbit_counter_bolt(world, v, actor, from, stop) {
            return;
        }
        let vname = world.get::<DisplayName>(v).map_or_else(|| "target".to_string(), |d| d.0.clone());
        world.resource_mut::<MessageLog>().push(
            time_ticks,
            format!("{} fires an aimed Qi Bolt at {vname} for {dmg} damage!", capitalize(a_name)),
        );
        crate::systems::deal_systemic_damage(world, v, Some(actor), dmg);
    } else {
        world.resource_mut::<MessageLog>().push(
            time_ticks,
            format!("{}'s aimed Qi Bolt zips harmlessly past!", capitalize(a_name)),
        );
    }
}

fn execute_self_preserver_heal(
    world: &mut World,
    actor: Entity,
    a_name: &str,
    pos: GridPos,
    hp_max: i32,
    time_ticks: u64,
) {
    clear_windup(world, actor);
    let item_ent = find_healing_item(world, actor);
    let used_label = if let Some(ie) = item_ent {
        let name = world.get::<DisplayName>(ie).map_or_else(|| "healing pill".to_string(), |d| d.0.clone());
        if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
            inv.items.retain(|&e| e != ie);
        }
        if let Ok(ent) = world.get_entity_mut(ie) {
            ent.despawn();
        }
        name
    } else {
        ensure_tactical(world, actor).quirk_triggered = true;
        "emergency elixir".to_string()
    };
    let heal_amt = (hp_max * 35 / 100).max(8);
    let gained = if let Some(mut hp) = world.get_mut::<Health>(actor) {
        let before = hp.current;
        hp.current = (hp.current + heal_amt).min(hp.max);
        hp.current - before
    } else {
        0
    };
    ensure_tactical(world, actor).cooldown = 5;
    world.resource_mut::<ScenePopupQueue>().push_floating(pos, format!("+{gained} HP"), "heal");
    world.resource_mut::<MessageLog>().push(
        time_ticks,
        format!("{} swallows a {used_label} (+{gained} HP)!", capitalize(a_name)),
    );
}

fn find_healing_item(world: &World, actor: Entity) -> Option<Entity> {
    let inv = world.get::<Inventory>(actor)?;
    let reg = world.resource::<ContentRegistry>();
    inv.items.iter().copied().find(|&ie| {
        world.get::<ItemKind>(ie).and_then(|k| reg.items.get(&k.0)).is_some_and(|def| {
            matches!(def.category, ItemCategory::Pill | ItemCategory::Food)
                && def.on_use.as_ref().is_some_and(|u| u.heal > 0)
        })
    })
}

fn drop_mercy_loot(world: &mut World, actor: Entity, pos: GridPos) {
    let drop_item = world.get::<Inventory>(actor).and_then(|inv| inv.items.first().copied());
    if let Some(ie) = drop_item {
        if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
            inv.items.retain(|&e| e != ie);
        }
        world.entity_mut(ie).insert(pos);
        return;
    }
    if let Some(mut w) = world.get_mut::<Wallet>(actor)
        && w.copper >= 10
    {
        w.copper -= 10;
    }
    if world.resource::<ContentRegistry>().items.contains_key("copper_cash") {
        let next_id = {
            let mut n = world.resource_mut::<crate::sim::NextStableId>();
            n.0 += 1;
            StableId(n.0)
        };
        let def = world.resource::<ContentRegistry>().items["copper_cash"].clone();
        world.spawn((
            next_id,
            pos,
            ItemKind(def.id),
            DisplayName(def.name),
            Appearance { glyph: def.glyph, palette_index: def.palette_index.0, sprite: def.sprite },
        ));
    }
}

fn looter_seek_item(
    world: &mut World,
    actor: Entity,
    a_name: &str,
    pos: GridPos,
    visible: &TileSet,
    sight: i32,
    is_free: impl Fn(GridPos) -> bool,
    time_ticks: u64,
) -> Option<Action> {
    let max_d = sight.clamp(3, 7);
    let best = world
        .iter_entities()
        .filter_map(|er| {
            if er.get::<ItemKind>().is_none() || er.get::<Dead>().is_some() {
                return None;
            }
            let ip = er.get::<GridPos>().copied()?;
            let d = ip.chebyshev(pos);
            (d <= max_d && visible.contains(ip)).then(|| (d, er.id(), ip))
        })
        .min_by_key(|(d, _, _)| *d);
    let (dist, ie, ip) = best?;
    if dist == 0 {
        let iname = world.get::<DisplayName>(ie).map_or_else(|| "loot".to_string(), |d| d.0.clone());
        world.entity_mut(ie).remove::<GridPos>();
        if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
            inv.items.push(ie);
        }
        let mut ts = ensure_tactical(world, actor);
        ts.carrying_loot = true;
        ts.intent = Some(EnemyIntentKind::Flee);
        world.resource_mut::<ScenePopupQueue>().push_floating(pos, "SNATCHED!", "callout");
        world.resource_mut::<MessageLog>().push(
            time_ticks,
            format!("{} snatches the {iname} and bolts for the stairs!", capitalize(a_name)),
        );
        return Some(Action::Wait);
    }
    best_step_toward_t(pos, ip, is_free).map(Action::Move)
}

fn looter_flee_step(
    world: &mut World,
    actor: Entity,
    a_name: &str,
    pos: GridPos,
    map: &TileMap,
    threat_pos: Option<GridPos>,
    is_free: impl Fn(GridPos) -> bool,
    time_ticks: u64,
) -> Action {
    if matches!(map.get(pos), Tile::StairsUp | Tile::StairsDown) {
        world.resource_mut::<MessageLog>().push(
            time_ticks,
            format!("{} slips up the stairs carrying stolen loot!", capitalize(a_name)),
        );
        if let Ok(ent) = world.get_entity_mut(actor) {
            ent.despawn();
        }
        return Action::Wait;
    }
    let mut best_stair: Option<(i32, GridPos)> = None;
    for y in 0..map.height() {
        for x in 0..map.width() {
            let p = GridPos::new(x, y);
            if matches!(map.get(p), Tile::StairsUp | Tile::StairsDown) {
                let d = p.chebyshev(pos);
                if best_stair.is_none_or(|(bd, _)| d < bd) {
                    best_stair = Some((d, p));
                }
            }
        }
    }
    if let Some((_, sp)) = best_stair
        && let Some(d) = best_step_toward_t(pos, sp, &is_free)
    {
        return Action::Move(d);
    }
    if let Some(tp) = threat_pos {
        return best_step_away_t(pos, tp, is_free).map_or(Action::Wait, Action::Move);
    }
    Action::Wait
}

fn is_cover_cell(world: &World, map: &TileMap, pos: GridPos) -> bool {
    if matches!(map.get(pos), Tile::TallGrass | Tile::BambooGrove) {
        return true;
    }
    if world
        .get_resource::<SurfaceMap>()
        .and_then(|sm| sm.get(pos))
        .is_some_and(|c| matches!(c.kind, SurfaceKind::SteamFog | SurfaceKind::PoisonMist))
    {
        return true;
    }
    Direction::ALL.iter().any(|d| {
        let np = pos.step(*d);
        map.in_bounds(np) && map.get(np) == Tile::Wall
    })
}

fn clear_los(map: &TileMap, from: GridPos, to: GridPos) -> bool {
    for c in TileMap::line(from, to) {
        if c == to {
            return true;
        }
        if !map.in_bounds(c) || !map.is_walkable(c) {
            return false;
        }
    }
    true
}

fn find_ally_adjacent_to(world: &World, actor: Entity, faction: &str, target: GridPos) -> Option<GridPos> {
    world.iter_entities().find_map(|er| {
        (er.id() != actor
            && er.get::<Dead>().is_none()
            && er.get::<HostileAi>().is_some()
            && er.get::<Faction>().is_some_and(|f| f.0 == faction)
            && er.get::<GridPos>().is_some_and(|p| p.chebyshev(target) <= 1))
        .then(|| er.get::<GridPos>().copied())
        .flatten()
    })
}

fn has_nearby_ally(world: &World, actor: Entity, faction: &str, pos: GridPos, radius: i32) -> bool {
    world.iter_entities().any(|er| {
        er.id() != actor
            && er.get::<Dead>().is_none()
            && er.get::<HostileAi>().is_some()
            && er.get::<Faction>().is_some_and(|f| f.0 == faction)
            && er.get::<GridPos>().is_some_and(|p| p.chebyshev(pos) <= radius)
    })
}

fn find_wounded_ally(world: &World, actor: Entity, faction: &str, pos: GridPos, radius: i32) -> Option<GridPos> {
    world
        .iter_entities()
        .filter_map(|er| {
            if er.id() == actor || er.get::<Dead>().is_some() || er.get::<HostileAi>().is_none() {
                return None;
            }
            if !er.get::<Faction>().is_some_and(|f| f.0 == faction) {
                return None;
            }
            let hp = er.get::<Health>()?;
            if hp.current * 100 >= hp.max.max(1) * 70 {
                return None;
            }
            let gp = er.get::<GridPos>().copied()?;
            let d = gp.chebyshev(pos);
            (d <= radius).then_some((d, gp))
        })
        .min_by_key(|(d, _)| *d)
        .map(|(_, p)| p)
}

fn caster_element(kind: &str, ticks: u64) -> Element {
    if kind.contains("lightning") || kind.contains("thunder") {
        Element::Metal
    } else if kind.contains("ghost") || kind.contains("yama") || kind.contains("frost") {
        Element::Water
    } else if kind.contains("crane") || kind.contains("wood") {
        Element::Wood
    } else if kind.contains("star") || kind.contains("jade") {
        Element::Earth
    } else if ticks.is_multiple_of(3) {
        Element::Fire
    } else {
        Element::Metal
    }
}

fn best_step_away_t(from: GridPos, threat: GridPos, free: impl Fn(GridPos) -> bool) -> Option<Direction> {
    let cur = (from.chebyshev(threat), from.distance_sq(threat));
    Direction::ALL
        .into_iter()
        .map(|d| (d, from.step(d)))
        .filter(|(_, p)| free(*p))
        .map(|(d, p)| (d, (p.chebyshev(threat), p.distance_sq(threat))))
        .filter(|(_, s)| *s > cur)
        .max_by_key(|(_, s)| *s)
        .map(|(d, _)| d)
}

fn best_step_toward_t(from: GridPos, target: GridPos, free: impl Fn(GridPos) -> bool) -> Option<Direction> {
    let cur = (from.chebyshev(target), from.distance_sq(target));
    Direction::ALL
        .into_iter()
        .map(|d| (d, from.step(d)))
        .filter(|(_, p)| free(*p))
        .map(|(d, p)| (d, (p.chebyshev(target), p.distance_sq(target))))
        .filter(|(_, s)| *s < cur)
        .min_by_key(|(_, s)| *s)
        .map(|(d, _)| d)
}

fn best_step_lateral_toward_range(from: GridPos, target: GridPos, ideal: i32, free: impl Fn(GridPos) -> bool) -> Option<Direction> {
    Direction::ALL
        .into_iter()
        .map(|d| (d, from.step(d)))
        .filter(|(_, p)| free(*p))
        .min_by_key(|(_, p)| (p.chebyshev(target) - ideal).abs())
        .map(|(d, _)| d)
}

fn best_pincer_step(from: GridPos, target: GridPos, ally: GridPos, free: impl Fn(GridPos) -> bool) -> Option<Direction> {
    let want_dist = |p: GridPos| (p.chebyshev(target) - 1).abs() * 10 - p.distance_sq(ally);
    let cur_score = want_dist(from);
    Direction::ALL
        .into_iter()
        .map(|d| (d, from.step(d)))
        .filter(|(_, p)| free(*p))
        .map(|(d, p)| (d, want_dist(p)))
        .filter(|(_, s)| *s < cur_score)
        .min_by_key(|(_, s)| *s)
        .map(|(d, _)| d)
}

fn best_intercept_step(from: GridPos, ally: GridPos, threat: GridPos, free: impl Fn(GridPos) -> bool) -> Option<Direction> {
    Direction::ALL
        .into_iter()
        .map(|d| (d, from.step(d)))
        .filter(|(_, p)| free(*p))
        .filter(|(_, p)| p.chebyshev(ally) <= 2)
        .min_by_key(|(_, p)| p.distance_sq(threat))
        .map(|(d, _)| d)
}

fn best_step_toward_cover(world: &World, map: &TileMap, from: GridPos, threat: GridPos, free: impl Fn(GridPos) -> bool) -> Option<Direction> {
    Direction::ALL
        .into_iter()
        .map(|d| (d, from.step(d)))
        .filter(|(_, p)| free(*p) && p.chebyshev(threat) > from.chebyshev(threat))
        .min_by_key(|(_, p)| (i32::from(!is_cover_cell(world, map, *p)), -p.distance_sq(threat)))
        .map(|(d, _)| d)
}

fn best_step_toward_prefer_cover(world: &World, map: &TileMap, from: GridPos, target: GridPos, free: impl Fn(GridPos) -> bool) -> Option<Direction> {
    let cur = from.chebyshev(target);
    Direction::ALL
        .into_iter()
        .map(|d| (d, from.step(d)))
        .filter(|(_, p)| free(*p) && p.chebyshev(target) <= cur)
        .min_by_key(|(_, p)| (p.chebyshev(target), i32::from(!is_cover_cell(world, map, *p)), p.distance_sq(target)))
        .map(|(d, _)| d)
}
