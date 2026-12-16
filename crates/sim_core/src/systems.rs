//! Turn-pipeline systems. Run in a fixed chained order for the single actor whose turn it is:
//! `decide_auto_travel` → `decide_ai_action` → `resolve_intent` → `process_events` → `despawn_dead`.

use crate::components::*;
use crate::content::ContentRegistry;
use crate::events::{EventQueue, MessageLog, SimEvent};
use crate::fov::{TileSet, compute_fov};
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::{cultivation, items};
use crate::rng::SimRng;
use bevy_ecs::prelude::*;
use std::collections::BTreeSet;

pub const TICKS_PER_DAY: u64 = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeOfDay {
    Dawn,
    Day,
    Dusk,
    Night,
}

impl TimeOfDay {
    pub fn label(self) -> &'static str {
        match self {
            TimeOfDay::Dawn => "Dawn",
            TimeOfDay::Day => "Day",
            TimeOfDay::Dusk => "Dusk",
            TimeOfDay::Night => "Night",
        }
    }
}

/// Elapsed world time.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GameTime {
    pub ticks: u64,
}

impl GameTime {
    pub fn day(self) -> u64 {
        self.ticks / TICKS_PER_DAY + 1
    }

    pub fn tick_of_day(self) -> u64 {
        self.ticks % TICKS_PER_DAY
    }

    pub fn time_of_day(self) -> TimeOfDay {
        match self.tick_of_day() {
            0..=29 => TimeOfDay::Dawn,
            30..=134 => TimeOfDay::Day,
            135..=169 => TimeOfDay::Dusk,
            _ => TimeOfDay::Night,
        }
    }

    pub fn is_night(self) -> bool {
        self.time_of_day() == TimeOfDay::Night
    }
}

/// The entity currently taking its turn.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct CurrentActor(pub Option<Entity>);

/// Result of the current turn, read by the scheduler.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct TurnOutcome {
    /// Whether the actor used up its turn (bumping a wall does not).
    pub spent: bool,
}

/// What the player's side can see right now, and every cell it has ever seen on this map.
#[derive(Resource, Debug, Clone, Default)]
pub struct PlayerVision {
    pub visible: TileSet,
    pub explored: TileSet,
    /// False when no entity has `DirectPlayerControl` (e.g. spectating); callers then treat
    /// everything as visible.
    pub has_player: bool,
    /// Each player-controlled entity's position and spiritual-sense radius (from its realm):
    /// events within that range are felt even when unseen.
    pub sense: Vec<(GridPos, i32)>,
}

impl PlayerVision {
    pub fn for_map(map: &TileMap) -> Self {
        Self { visible: TileSet::for_map(map), explored: TileSet::for_map(map), has_player: false, sense: Vec::new() }
    }

    pub fn is_visible(&self, pos: GridPos) -> bool {
        !self.has_player || self.visible.contains(pos)
    }

    pub fn is_explored(&self, pos: GridPos) -> bool {
        !self.has_player || self.explored.contains(pos)
    }

    /// Seen, or within a player's spiritual sense.
    pub fn perceives(&self, pos: GridPos) -> bool {
        self.is_visible(pos) || self.sense.iter().any(|(from, radius)| *radius > 0 && from.chebyshev(pos) <= *radius)
    }
}

/// Refresh stale viewsheds, then rebuild the player's visible set and grow explored memory.
/// Creatures don't block sight, so a viewshed only goes stale when its owner moves, its
/// radius changes, or the terrain changes.
pub fn update_vision(
    map: Res<TileMap>,
    time: Res<GameTime>,
    active_biome: Res<crate::sim::ActiveBiome>,
    content: Res<ContentRegistry>,
    cursors: Query<&GridPos, With<crate::sect::CommanderCursor>>,
    mut seers: Query<(
        &GridPos,
        &Vision,
        &mut Viewshed,
        Has<DirectPlayerControl>,
        Has<crate::sect::ColonistAi>,
        Option<&Cultivation>,
        Option<&ThreePaths>,
    )>,
    mut player_vision: ResMut<PlayerVision>,
) {
    let map_changed = map.is_changed();
    let surface = content
        .biomes
        .get(&active_biome.0)
        .is_some_and(|b| b.kind == crate::content::BiomeKind::Settlement);
    let night = surface && time.is_night();
    let PlayerVision { visible, explored, has_player, sense } = &mut *player_vision;
    if map_changed {
        *visible = TileSet::for_map(&map);
        if explored.is_empty() {
            *explored = TileSet::for_map(&map);
        }
    }
    visible.clear();
    sense.clear();
    *has_player = false;
    let has_cursor = cursors.iter().next().is_some();
    for cpos in &cursors {
        *has_player = true;
        visible.union_with(&compute_fov(&map, *cpos, 12));
    }
    for (pos, vision, mut viewshed, is_player, is_colonist, cultivation, paths) in &mut seers {
        let effective_radius = if night { (vision.radius - 2).max(3) } else { vision.radius };
        let key = (*pos, effective_radius);
        if map_changed || viewshed.computed_for != Some(key) {
            viewshed.visible = compute_fov(&map, *pos, effective_radius);
            viewshed.computed_for = Some(key);
        }
        if is_player || (has_cursor && is_colonist) {
            visible.union_with(&viewshed.visible);
            *has_player = true;
            let realm_sense = cultivation.and_then(|c| content.realms.get(&c.realm)).map_or(0, |r| r.sense_radius);
            let soul_sense = paths.map_or(0, |p| p.soul_stage as i32 * 2);
            sense.push((*pos, realm_sense + soul_sense));
        }
    }
    explored.union_with(visible);
}

/// Time passes: every living actor gains energy.
pub fn grant_energy(mut time: ResMut<GameTime>, mut actors: Query<&mut Energy, Without<Dead>>) {
    time.ticks += 1;
    for mut energy in &mut actors {
        energy.current = energy.current.saturating_add(energy.speed);
    }
}

/// Actors with a travel goal take one path step per turn, stopping when a hostile comes into
/// view, the goal is reached, or no path exists. Any actor can travel; only players get messages.
pub fn decide_auto_travel(
    current: Res<CurrentActor>,
    map: Res<TileMap>,
    time: Res<GameTime>,
    mut log: ResMut<MessageLog>,
    mut travellers: Query<
        (&GridPos, &Faction, Option<&Viewshed>, &mut Intent, &mut AutoTravel, Has<DirectPlayerControl>),
        Without<Dead>,
    >,
    others: Query<
        (Entity, &GridPos, &Faction, &DisplayName, &StableId, Has<HostileAi>),
        (With<BlocksMovement>, Without<Dead>),
    >,
) {
    let Some(actor) = current.0 else { return };
    let Ok((pos, faction, viewshed, mut intent, mut travel, is_player)) = travellers.get_mut(actor) else { return };
    if intent.0.is_some() {
        return;
    }
    let Some(goal) = travel.0 else { return };
    let pos = *pos;
    if pos == goal {
        travel.0 = None;
        return;
    }

    let sees = |p: GridPos| viewshed.is_some_and(|v| v.visible.contains(p));
    let spotted = others
        .iter()
        .filter(|(e, p, f, _, _, hostile)| *e != actor && *hostile && f.0 != faction.0 && sees(**p))
        .min_by_key(|(_, p, _, _, id, _)| (pos.chebyshev(**p), **id));
    if let Some((_, _, _, name, _, _)) = spotted {
        if is_player {
            log.push(time.ticks, format!("You stop: you spot the {}.", name.0));
        }
        travel.0 = None;
        return;
    }

    let occupied: BTreeSet<GridPos> = others.iter().filter(|(e, ..)| *e != actor).map(|(_, p, ..)| *p).collect();
    match map.find_path(pos, goal, |p| occupied.contains(&p)) {
        Some(path) if !path.is_empty() => {
            intent.0 = Direction::toward(pos, path[0]).map(Action::Move);
        }
        _ => {
            if is_player {
                log.push(time.ticks, "You can't find a way there.");
            }
            travel.0 = None;
        }
    }
}

/// Hostile AI: attack adjacent enemies, chase visible ones, otherwise wander.
pub fn decide_ai_action(
    current: Res<CurrentActor>,
    map: Res<TileMap>,
    content: Res<ContentRegistry>,
    mut rng: ResMut<SimRng>,
    mut ai: Query<(&GridPos, &Faction, &Viewshed, &mut Intent), (With<HostileAi>, Without<Dead>)>,
    others: Query<(Entity, &StableId, &GridPos, &Faction), (With<BlocksMovement>, Without<Dead>)>,
) {
    let Some(actor) = current.0 else { return };
    let Ok((pos, faction, viewshed, mut intent)) = ai.get_mut(actor) else { return };
    if intent.0.is_some() {
        return;
    }
    let pos = *pos;

    let target = others
        .iter()
        .filter(|(e, _, p, f)| *e != actor && f.0 != faction.0 && viewshed.visible.contains(**p))
        .min_by_key(|(_, id, p, _)| (pos.chebyshev(**p), **id))
        .map(|(e, _, p, _)| (e, *p));
    let occupied: BTreeSet<GridPos> = others.iter().filter(|(e, ..)| *e != actor).map(|(_, _, p, _)| *p).collect();
    let free = |p: GridPos| map.is_walkable(p) && !occupied.contains(&p);

    let action = match target {
        Some((target, tpos)) if pos.chebyshev(tpos) <= 1 => Action::Attack(target),
        Some((_, tpos)) => best_step_toward(pos, tpos, free).map_or(Action::Wait, Action::Move),
        None => {
            if rng.chance(content.rules.ai_idle_wait_percent) {
                Action::Wait
            } else {
                let dir = Direction::ALL[rng.below(8) as usize];
                if free(pos.step(dir)) { Action::Move(dir) } else { Action::Wait }
            }
        }
    };
    intent.0 = Some(action);
}

/// Greedy single step that strictly reduces distance to `target`.
fn best_step_toward(from: GridPos, target: GridPos, free: impl Fn(GridPos) -> bool) -> Option<Direction> {
    let current = (from.chebyshev(target), from.distance_sq(target));
    Direction::ALL
        .into_iter()
        .map(|d| (d, from.step(d)))
        .filter(|(_, p)| free(*p))
        .map(|(d, p)| (d, (p.chebyshev(target), p.distance_sq(target))))
        .filter(|(_, score)| *score < current)
        .min_by_key(|(_, score)| *score)
        .map(|(d, _)| d)
}

/// Neutral AI: daily routine (potter near home by day, gather toward square at dusk,
/// return indoors to sleep at night). Never starts a fight.
pub fn decide_neutral_action(
    current: Res<CurrentActor>,
    map: Res<TileMap>,
    time: Res<GameTime>,
    mut rng: ResMut<SimRng>,
    mut ai: Query<(&GridPos, Option<&Home>, &mut Intent), (With<NeutralAi>, Without<Dead>)>,
    blockers: Query<(Entity, &GridPos), (With<BlocksMovement>, Without<Dead>)>,
) {
    let Some(actor) = current.0 else { return };
    let Ok((pos, home, mut intent)) = ai.get_mut(actor) else { return };
    if intent.0.is_some() {
        return;
    }
    let pos = *pos;
    let home = home.map_or(pos, |h| h.0);
    let square = map.find(Tile::StairsDown).unwrap_or(home);
    let occupied: BTreeSet<GridPos> = blockers.iter().filter(|(e, _)| *e != actor).map(|(_, p)| *p).collect();
    let free = |p: GridPos| map.is_walkable(p) && !occupied.contains(&p);

    let path_step = |goal: GridPos| -> Option<Action> {
        map.find_path(pos, goal, |p| p != goal && occupied.contains(&p))
            .and_then(|path| path.first().copied())
            .and_then(|next| Direction::toward(pos, next).map(Action::Move))
    };

    let action = match time.time_of_day() {
        TimeOfDay::Night => {
            if pos.chebyshev(home) <= 1 {
                Action::Wait
            } else {
                path_step(home).unwrap_or(Action::Wait)
            }
        }
        TimeOfDay::Dusk => {
            if pos.chebyshev(square) > 5 && !rng.chance(30) {
                path_step(square).unwrap_or(Action::Wait)
            } else if rng.chance(65) {
                Action::Wait
            } else {
                let dir = Direction::ALL[rng.below(8) as usize];
                let to = pos.step(dir);
                if free(to) && (to.chebyshev(square) <= 6 || to.chebyshev(square) < pos.chebyshev(square)) {
                    Action::Move(dir)
                } else {
                    Action::Wait
                }
            }
        }
        TimeOfDay::Dawn | TimeOfDay::Day => {
            if rng.chance(60) {
                Action::Wait
            } else {
                let dir = Direction::ALL[rng.below(8) as usize];
                let to = pos.step(dir);
                if free(to) && (to.chebyshev(home) <= 5 || to.chebyshev(home) < pos.chebyshev(home)) {
                    Action::Move(dir)
                } else {
                    Action::Wait
                }
            }
        }
    };
    intent.0 = Some(action);
}

/// Companion AI: fight what threatens the group, otherwise stay close to the leader.
#[allow(clippy::too_many_arguments)]
pub fn decide_companion_action(
    current: Res<CurrentActor>,
    map: Res<TileMap>,
    index: Res<crate::social::StableIndex>,
    mut rng: ResMut<SimRng>,
    mut me: Query<(&GridPos, &Faction, Option<&Viewshed>, &Companion, &mut Intent), Without<Dead>>,
    others: Query<(Entity, &StableId, &GridPos, &Faction, Has<HostileAi>), (With<BlocksMovement>, Without<Dead>)>,
    positions: Query<&GridPos>,
) {
    let Some(actor) = current.0 else { return };
    let Ok((pos, faction, viewshed, companion, mut intent)) = me.get_mut(actor) else { return };
    if intent.0.is_some() {
        return;
    }
    let pos = *pos;
    let occupied: BTreeSet<GridPos> = others.iter().filter(|(e, ..)| *e != actor).map(|(_, _, p, ..)| *p).collect();
    let free = |p: GridPos| map.is_walkable(p) && !occupied.contains(&p);

    // 1. Fight: the nearest visible hostile of another faction within a short leash.
    let sees = |p: GridPos| viewshed.is_some_and(|v| v.visible.contains(p));
    let foe = others
        .iter()
        .filter(|(e, _, p, f, hostile)| *e != actor && *hostile && f.0 != faction.0 && sees(**p) && pos.chebyshev(**p) <= 6)
        .min_by_key(|(_, id, p, ..)| (pos.chebyshev(**p), **id))
        .map(|(e, _, p, ..)| (e, *p));
    let action = match foe {
        Some((target, tpos)) if pos.chebyshev(tpos) <= 1 => Action::Attack(target),
        Some((_, tpos)) => best_step_toward(pos, tpos, free).map_or(Action::Wait, Action::Move),
        None => {
            // 2. Follow the leader; 3. otherwise mill about nearby.
            let leader_pos = index.get(StableId(companion.leader)).and_then(|e| positions.get(e).ok()).copied();
            match leader_pos {
                Some(lp) if pos.chebyshev(lp) > 2 => match map.find_path(pos, lp, |p| p != lp && occupied.contains(&p)) {
                    Some(path) if path.len() > 1 => Direction::toward(pos, path[0]).map_or(Action::Wait, Action::Move),
                    _ => Action::Wait,
                },
                _ if rng.chance(70) => Action::Wait,
                _ => {
                    let dir = Direction::ALL[rng.below(8) as usize];
                    let to = pos.step(dir);
                    let near_leader = leader_pos.is_none_or(|lp| to.chebyshev(lp) <= 2);
                    if free(to) && near_leader { Action::Move(dir) } else { Action::Wait }
                }
            }
        }
    };
    intent.0 = Some(action);
}

/// Reset per-turn bookkeeping. First system of every actor turn.
pub fn begin_turn(mut outcome: ResMut<TurnOutcome>) {
    outcome.spent = false;
}

/// Turn the current actor's [`Intent`] into events.
pub fn resolve_intent(
    current: Res<CurrentActor>,
    map: Res<TileMap>,
    time: Res<GameTime>,
    mut queue: ResMut<EventQueue>,
    mut outcome: ResMut<TurnOutcome>,
    mut log: ResMut<MessageLog>,
    mut pending_floor: ResMut<crate::dungeon::PendingFloorChange>,
    mut actors: Query<
        (&GridPos, &Faction, &mut Intent, &mut AutoTravel, Has<DirectPlayerControl>, Has<HostileAi>, Has<crate::sect::CommanderCursor>),
        Without<Dead>,
    >,
    occupants: Query<(Entity, &GridPos, &Faction, &DisplayName, Has<HostileAi>), (With<BlocksMovement>, Without<Dead>)>,
) {
    let Some(actor) = current.0 else { return };
    let Ok((pos, faction, mut intent, mut travel, is_player, actor_hostile, is_cursor)) = actors.get_mut(actor) else { return };
    let pos = *pos;
    let Some(action) = intent.0.take() else { return };

    match action {
        Action::Wait => outcome.spent = true,
        Action::Move(dir) => {
            let to = pos.step(dir);
            if is_cursor {
                if map.in_bounds(to) {
                    queue.push(SimEvent::Moved { entity: actor, from: pos, to });
                    outcome.spent = true;
                }
                return;
            }
            let occupant = occupants.iter().find(|(e, p, ..)| *e != actor && **p == to);
            match occupant {
                // Bumping only attacks when one side is hostile (never a peaceful villager).
                Some((other, _, other_faction, _, other_hostile))
                    if other_faction.0 != faction.0 && (other_hostile || actor_hostile) =>
                {
                    queue.push(SimEvent::AttackAttempt { attacker: actor, target: other });
                    outcome.spent = true;
                }
                Some((_, _, _, name, _)) => {
                    if is_player {
                        log.push(time.ticks, format!("The {} is in the way.", name.0));
                        travel.0 = None;
                    }
                }
                None if map.is_walkable(to) => {
                    queue.push(SimEvent::Moved { entity: actor, from: pos, to });
                    outcome.spent = true;
                }
                None => {
                    if is_player {
                        log.push(time.ticks, format!("You bump into the {}.", map.get(to).label()));
                        travel.0 = None;
                    }
                }
            }
        }
        Action::Attack(target) => match occupants.get(target) {
            Ok((_, tpos, ..)) if tpos.chebyshev(pos) <= 1 && target != actor => {
                queue.push(SimEvent::AttackAttempt { attacker: actor, target });
                outcome.spent = true;
            }
            _ => {
                if is_player {
                    log.push(time.ticks, "There is nothing there to attack.");
                }
            }
        },
        Action::TravelTo(goal) => {
            if map.is_walkable(goal) && goal != pos {
                travel.0 = Some(goal);
            } else if is_player && goal != pos {
                log.push(time.ticks, "You can't travel there.");
            }
        }
        Action::Descend | Action::Ascend => {
            let (wanted, delta) =
                if matches!(action, Action::Descend) { (Tile::StairsDown, 1) } else { (Tile::StairsUp, -1) };
            if !is_player {
                // Only the player's party changes floors for now.
            } else if map.get(pos) != wanted {
                let what = if delta > 0 { "down" } else { "up" };
                log.push(time.ticks, format!("There are no stairs leading {what} here."));
            } else {
                pending_floor.0 = Some((actor, delta));
                outcome.spent = true;
            }
        }
        // Handled earlier by `items::resolve_item_intent`.
        Action::PickUp(_)
        | Action::Drop(_)
        | Action::Equip(_)
        | Action::Unequip(_)
        | Action::Use(_)
        | Action::Throw(..)
        | Action::Meditate
        | Action::Breakthrough
        | Action::UseTechnique(..)
        | Action::Explore
        | Action::Talk(_)
        | Action::Give(..)
        | Action::AskAbout(_)
        | Action::Insult(_)
        | Action::Recruit(_)
        | Action::Spar(_)
        | Action::Train(_)
        | Action::Threaten(_)
        | Action::Dismiss(_)
        | Action::ProposeBond(..)
        | Action::Court(_)
        | Action::Confess(_)
        | Action::Marry(_)
        | Action::HaveChild(_)
        | Action::Seclude(_)
        | Action::ToggleHeirloom(_)
        | Action::SucceedAs(_)
        | Action::Craft(_)
        | Action::RefineItem(_)
        | Action::InscribeItem(..)
        | Action::SocketItem(..)
        | Action::BloodBind(_)
        | Action::CommuneSpirit(_)
        | Action::HarvestCrop(_)
        | Action::WithdrawCurrency(_)
        | Action::UseTeleportArray => {}
    }
}

/// Drain the event queue in priority order, applying each event to the world.
pub fn process_events(world: &mut World) {
    while let Some(event) = world.resource_mut::<EventQueue>().pop() {
        match event {
            SimEvent::Moved { entity, to, .. } => {
                if let Some(mut pos) = world.get_mut::<GridPos>(entity) {
                    *pos = to;
                }
                items::absorb_ground_currency(world, entity, to);
            }
            SimEvent::ItemPickedUp { actor, item } => items::handle_picked_up(world, actor, item),
            SimEvent::ItemDropped { actor, item } => items::handle_dropped(world, actor, item),
            SimEvent::ItemEquipped { actor, item, part } => items::handle_equipped(world, actor, item, part),
            SimEvent::ItemUnequipped { actor, item } => items::handle_unequipped(world, actor, item),
            SimEvent::ItemUsed { actor, item } => items::handle_used(world, actor, item),
            SimEvent::ItemThrown { actor, item, target } => items::handle_thrown(world, actor, item, target),
            SimEvent::Meditated { actor } => cultivation::handle_meditated(world, actor),
            SimEvent::BreakthroughAttempted { actor } => cultivation::handle_breakthrough(world, actor),
            SimEvent::TechniqueUsed { actor, slot, target } => cultivation::handle_technique(world, actor, slot, target),
            SimEvent::AttackAttempt { attacker, target } => handle_attack(world, attacker, target),
            SimEvent::Damage { target, source, amount } => handle_damage(world, target, source, amount),
            SimEvent::Died { entity, killer } => handle_death(world, entity, killer),
            SimEvent::Message(text) => push_log(world, text),
        }
    }
}

fn is_alive(world: &World, e: Entity) -> bool {
    world.get_entity(e).is_ok() && world.get::<Dead>(e).is_none()
}

/// "you" for player-controlled entities, "Lin Yunfeng" for named people, "the <name>" otherwise.
pub(crate) fn label(world: &World, e: Entity) -> (String, bool) {
    if world.get::<DirectPlayerControl>(e).is_some() {
        ("you".to_string(), true)
    } else {
        let name = world.get::<DisplayName>(e).map_or("something", |n| n.0.as_str());
        if world.get::<ProperName>(e).is_some() {
            (name.to_string(), false)
        } else {
            (format!("the {name}"), false)
        }
    }
}

pub(crate) fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

pub(crate) fn push_log(world: &mut World, text: impl Into<String>) {
    let tick = world.resource::<GameTime>().ticks;
    world.resource_mut::<MessageLog>().push(tick, text);
}

/// Can the player's side perceive something involving these entities? True if one of them is
/// player-controlled, or stands where a player can see or spiritually sense, or if nobody is
/// player-controlled at all (spectating).
pub(crate) fn witnessed(world: &World, who: &[Entity]) -> bool {
    let vision = world.resource::<PlayerVision>();
    if !vision.has_player {
        return true;
    }
    who.iter().any(|e| {
        world.get::<DirectPlayerControl>(*e).is_some() || world.get::<GridPos>(*e).is_some_and(|p| vision.perceives(*p))
    })
}

/// Log a message only if the player can see or sense one of the entities involved.
pub(crate) fn push_log_seen(world: &mut World, who: &[Entity], text: impl Into<String>) {
    if witnessed(world, who) {
        push_log(world, text);
    }
}

fn handle_attack(world: &mut World, attacker: Entity, target: Entity) {
    if !is_alive(world, attacker) || !is_alive(world, target) {
        return;
    }
    let Some(combat) = world.get::<Combat>(attacker).copied() else { return };
    // People remember who attacked them; peaceful folk fight back; betrayal & harm spread.
    let was_bonded = if let (Some(aid), Some(tid)) = (world.get::<StableId>(attacker).copied(), world.get::<StableId>(target).copied()) {
        world.resource::<crate::social::SocialGraph>().get(tid, aid).is_some_and(|r| {
            r.bonds.iter().any(|b| !matches!(b, crate::social::Bond::Enemy | crate::social::Bond::Nemesis | crate::social::Bond::Rival))
        })
    } else {
        false
    };
    let target_neutral = world.get::<NeutralAi>(target).is_some();
    if crate::social::has_memory(world, target) {
        crate::social::remember(world, target, attacker, "attacked me", -15, true);
        if was_bonded && let (Some(aid), Some(tid)) = (world.get::<StableId>(attacker).copied(), world.get::<StableId>(target).copied()) {
            let mut graph = world.resource_mut::<crate::social::SocialGraph>();
            graph.break_bond(tid, aid, crate::social::Bond::Friend);
            graph.break_bond(tid, aid, crate::social::Bond::SwornSibling);
            graph.bond(tid, aid, crate::social::Bond::Enemy);
        }
    }
    if target_neutral || was_bonded {
        crate::social::propagate_harm(world, attacker, target, false);
        cultivation::add_heart_demon(world, attacker, 15, -15);
    }
    if world.get::<NeutralAi>(target).is_some() {
        world.entity_mut(target).remove::<NeutralAi>().insert(HostileAi);
        let (t_name, _) = label(world, target);
        let (a_name, _) = label(world, attacker);
        push_log_seen(world, &[target], format!("{} turns on {a_name}!", capitalize(&t_name)));
    }
    let (a_name, a_is_player) = label(world, attacker);
    let (t_name, _) = label(world, target);
    let weapon = items::wielded_weapon(world, attacker);
    let damage = weapon.as_ref().map_or(combat.damage, |(_, _, dmg)| *dmg);
    let armor = items::total_armor(world, target);
    let body_strike = world.get::<ThreePaths>(attacker).map_or(0, |p| p.body_stage as i32);
    let target_max_hp = world.get::<Health>(target).map_or(20, |h| h.max);

    let (hit, amount, heavy_trauma) = {
        let mut rng = world.resource_mut::<SimRng>();
        let hit = rng.chance(combat.accuracy);
        let roll = rng.range_inclusive(damage.min, damage.max) + body_strike;
        let amount = (roll - armor).max(0);
        let heavy = hit && amount >= (target_max_hp * 35 / 100).max(6) && rng.chance(25);
        (hit, amount, heavy)
    };

    let with = match &weapon {
        Some((_, name, _)) => format!(" with {} {name}", if a_is_player { "your" } else { "its" }),
        None => String::new(),
    };
    let attacker_text = capitalize(&a_name);
    if hit {
        // Blows wear the weapon that lands them and the armor that absorbs them.
        if let Some((weapon_entity, _, _)) = &weapon {
            items::wear_and_report(world, attacker, *weapon_entity);
        }
        for piece in items::armor_pieces(world, target) {
            items::wear_and_report(world, target, piece);
        }
    }
    if !hit {
        let verb = if a_is_player { "miss" } else { "misses" };
        push_log_seen(world, &[attacker, target], format!("{attacker_text} {verb} {t_name}."));
    } else if amount == 0 {
        let verb = if a_is_player { "hit" } else { "hits" };
        push_log_seen(world, &[attacker, target], format!("{attacker_text} {verb} {t_name}{with}, but the blow glances off."));
    } else {
        cultivation::gain_body_exp(world, attacker, 2);
        cultivation::gain_body_exp(world, target, 2);
        let verb = if a_is_player { "hit" } else { "hits" };
        push_log_seen(world, &[attacker, target], format!("{attacker_text} {verb} {t_name}{with} for {amount} damage."));
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target, source: Some(attacker), amount });
        if heavy_trauma && let Some((part, cond, ext)) = crate::meridians::injure_limb_or_meridian(world, target) {
            let whose = if world.get::<DirectPlayerControl>(target).is_some() {
                "Your".to_string()
            } else {
                format!("{}'s", capitalize(&t_name))
            };
            let suffix = if ext && cond == PartCondition::Damaged { "crippled" } else { cond.label() };
            push_log_seen(world, &[attacker, target], format!("{whose} {part} is {suffix}!"));
        }
    }
}

fn handle_damage(world: &mut World, target: Entity, source: Option<Entity>, amount: i32) {
    if !is_alive(world, target) {
        return;
    }
    let Some(mut health) = world.get_mut::<Health>(target) else { return };
    health.current -= amount.max(0);
    if health.current <= 0 {
        world.resource_mut::<EventQueue>().push(SimEvent::Died { entity: target, killer: source });
    }
}

fn handle_death(world: &mut World, entity: Entity, killer: Option<Entity>) {
    if !is_alive(world, entity) {
        return;
    }
    if let Some(killer) = killer
        && is_alive(world, killer)
    {
        cultivation::grant_insight(world, killer, entity);
        crate::social::propagate_harm(world, killer, entity, true);
        grant_rescue_gratitude(world, killer, entity);
    }
    crate::dungeon::on_creature_death(world, entity, killer);
    let (name, is_player) = label(world, entity);
    let seen = witnessed(world, &[entity]);
    let mut e = world.entity_mut(entity);
    e.insert((Dead, Intent(None), AutoTravel(None)));
    e.remove::<BlocksMovement>();
    items::drop_everything(world, entity);
    if is_player {
        push_log(world, "You die...");
    } else if seen {
        push_log(world, format!("{} dies.", capitalize(&name)));
    }
}

/// Slaying a hostile creature that had threatened or hurt a nearby person earns a gratitude debt
/// (`"saved my life"`, permanent) and improves standing with their faction.
fn grant_rescue_gratitude(world: &mut World, killer: Entity, slain: Entity) {
    let (Some(slain_pos), Some(slain_id)) = (world.get::<GridPos>(slain).copied(), world.get::<StableId>(slain).copied()) else {
        return;
    };
    if world.get::<HostileAi>(slain).is_none() {
        return;
    }
    let slain_faction = world.get::<Faction>(slain).map(|f| f.0.clone()).unwrap_or_default();
    let now = world.resource::<GameTime>().ticks;
    let fade = world.resource::<ContentRegistry>().rules.memory_fade_ticks;

    let witnesses: Vec<(Entity, String, bool)> = {
        let mut q = world.query_filtered::<(Entity, &StableId, &GridPos, &Faction, &Health), Without<Dead>>();
        let graph = world.resource::<crate::social::SocialGraph>();
        q.iter(world)
            .filter(|(e, wid, pos, fac, hp)| {
                *e != killer
                    && *e != slain
                    && fac.0 != slain_faction
                    && pos.chebyshev(slain_pos) <= 6
                    && crate::social::has_memory(world, *e)
                    && (hp.current < hp.max
                        || graph
                            .get(**wid, slain_id)
                            .is_some_and(|r| r.opinion(now, fade) < 0))
            })
            .map(|(e, _, _, fac, _)| (e, fac.0.clone(), world.get::<NeutralAi>(e).is_some() || world.get::<Companion>(e).is_some()))
            .collect()
    };

    let killer_is_player = world.get::<DirectPlayerControl>(killer).is_some();
    if !witnesses.is_empty() {
        cultivation::add_heart_demon(world, killer, 0, 10);
        if let Some(mut cult) = world.get_mut::<Cultivation>(killer) {
            cult.heart_demon = cult.heart_demon.saturating_sub(5);
        }
    }
    for (witness, fac, peaceful) in witnesses {
        if !peaceful {
            continue;
        }
        crate::social::remember(world, witness, killer, "saved my life", 35, false);
        if killer_is_player {
            crate::social::add_reputation(world, &fac, 5);
        }
        let (w_name, _) = label(world, witness);
        push_log_seen(world, &[witness, killer], format!("{} owes you a debt of gratitude.", capitalize(&w_name)));
    }
}

/// Trigger village gossip among nearby peaceful NPCs periodically.
pub(crate) fn tick_settlement_gossip(world: &mut World) {
    if !world.resource::<GameTime>().tick_of_day().is_multiple_of(10) {
        return;
    }
    let Some(player) = world.query_filtered::<Entity, With<DirectPlayerControl>>().iter(world).next() else { return };
    let pairs: Vec<(Entity, Entity)> = {
        let mut q = world.query_filtered::<(Entity, &GridPos, &Faction), (With<NeutralAi>, Without<Dead>)>();
        let folk: Vec<(Entity, GridPos, String)> = q.iter(world).map(|(e, p, f)| (e, *p, f.0.clone())).collect();
        let mut out = Vec::new();
        for (i, (e1, p1, f1)) in folk.iter().enumerate() {
            for (e2, p2, f2) in folk.iter().skip(i + 1) {
                if f1 == f2 && p1.chebyshev(*p2) <= 4 {
                    out.push((*e1, *e2));
                }
            }
        }
        out
    };
    for (a, b) in pairs {
        crate::social::gossip_between(world, a, b, player);
        crate::social::gossip_between(world, b, a, player);
    }
}

/// Remove dead non-player creatures. Dead player bodies stay so the client can show them.
pub fn despawn_dead(mut commands: Commands, dead: Query<Entity, (With<Dead>, Without<DirectPlayerControl>)>) {
    for entity in &dead {
        commands.entity(entity).despawn();
    }
}
