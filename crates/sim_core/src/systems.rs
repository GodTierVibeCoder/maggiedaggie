//! Turn-pipeline systems. Run in a fixed chained order for the single actor whose turn it is:
//! `decide_auto_travel` → `decide_ai_action` → `resolve_intent` → `process_events` → `despawn_dead`.

use crate::components::*;
use crate::content::ContentRegistry;
use crate::events::{EventQueue, MessageLog, SimEvent};
use crate::fov::{TileSet, compute_fov_with};
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::{cultivation, items};
use crate::rng::SimRng;
use bevy_ecs::prelude::*;
use std::collections::BTreeSet;

pub const TICKS_PER_DAY: u64 = 960;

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
            0..=119 => TimeOfDay::Dawn,
            120..=539 => TimeOfDay::Day,
            540..=679 => TimeOfDay::Dusk,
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

pub(crate) fn invalidate_all_viewsheds(world: &mut World) {
    for mut vs in world.query::<&mut Viewshed>().iter_mut(world) {
        vs.computed_for = None;
    }
}

/// Refresh stale viewsheds, then rebuild the player's visible set and grow explored memory.
/// Creatures don't block sight, so a viewshed only goes stale when its owner moves, its
/// radius changes, the terrain changes, or a door opens/closes.
#[allow(clippy::too_many_arguments)]
pub fn update_vision(
    map: Res<TileMap>,
    time: Res<GameTime>,
    active_biome: Res<crate::sim::ActiveBiome>,
    content: Res<ContentRegistry>,
    cursors: Query<&GridPos, With<crate::sect::CommanderCursor>>,
    furniture_blocks: Query<(&GridPos, &PlacedFurniture)>,
    mut prev_door_hash: Local<u64>,
    mut seers: Query<(
        &GridPos,
        &Vision,
        &mut Viewshed,
        Has<DirectPlayerControl>,
        Has<crate::sect::ColonistAi>,
        Has<Dead>,
        Option<&Cultivation>,
        Option<&ThreePaths>,
        Option<&NpcSchedule>,
    )>,
    mut player_vision: ResMut<PlayerVision>,
    mut poi_dir: Option<ResMut<crate::poi_directory::PoiDirectoryState>>,
    npcs: Query<(&StableId, &GridPos), (With<CreatureKind>, Without<Dead>, Without<DirectPlayerControl>)>,
) {
    let map_changed = map.is_changed();
    let mut closed_doors = BTreeSet::new();
    let mut door_hash = 0x9E37_79B9u64;
    for (p, pf) in &furniture_blocks {
        if content.furniture.get(&pf.def_id).is_some_and(|d| {
            d.blocks_sight_when_closed && (d.category != crate::content::FurnitureCategory::Door || pf.closed)
        }) {
            closed_doors.insert(*p);
            door_hash = door_hash.rotate_left(7) ^ (((p.x as u64) << 16) ^ (p.y as u64).wrapping_mul(31));
        }
    }
    let doors_changed = *prev_door_hash != door_hash;
    *prev_door_hash = door_hash;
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
        visible.union_with(&compute_fov_with(&map, *cpos, 12, |p| closed_doors.contains(&p)));
    }
    for (pos, vision, mut viewshed, is_player, is_colonist, dead, cultivation, paths, sched) in &mut seers {
        if dead && !is_player {
            continue;
        }
        let effective_radius = if night {
            if !is_player && sched.is_some_and(|s| s.night_watch) {
                vision.radius.max(6)
            } else if !is_player && sched.is_some_and(|s| !s.night_watch && pos.chebyshev(s.bed_pos) <= 1) {
                2
            } else {
                (vision.radius - 2).max(3)
            }
        } else {
            vision.radius
        };
        let key = (*pos, effective_radius);
        if map_changed || doors_changed || viewshed.computed_for != Some(key) {
            viewshed.visible = compute_fov_with(&map, *pos, effective_radius, |p| closed_doors.contains(&p));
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
    if let Some(dir) = poi_dir.as_deref_mut() {
        for (sid, npos) in &npcs {
            if visible.contains(*npos) {
                dir.spotted_npc_sids.insert(sid.0);
            }
        }
    }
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
    content: Res<ContentRegistry>,
    world_state: Option<Res<crate::world_sim::WorldState>>,
    mut log: ResMut<MessageLog>,
    mut travellers: Query<
        (&GridPos, &Faction, Option<&Viewshed>, &mut Intent, &mut AutoTravel, Has<DirectPlayerControl>),
        Without<Dead>,
    >,
    others: Query<
        (Entity, &GridPos, &Faction, &DisplayName, &StableId, Has<HostileAi>, Option<&PlacedFurniture>),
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
        .filter(|(e, p, f, _, _, hostile, _)| *e != actor && *hostile && f.0 != faction.0 && sees(**p))
        .min_by_key(|(_, p, _, _, id, _, _)| (pos.chebyshev(**p), **id));
    if let Some((_, _, _, name, _, _, _)) = spotted {
        if is_player {
            log.push(time.ticks, format!("You stop: you spot the {}.", name.0));
        }
        travel.0 = None;
        return;
    }

    let occupied: BTreeSet<GridPos> = others
        .iter()
        .filter(|(e, .., pf)| *e != actor && !pf.is_some_and(|f| crate::furniture::is_unlocked_closed_door(&content, f)))
        .map(|(_, p, ..)| *p)
        .collect();
    let path = match world_state.as_deref() {
        Some(ws) if ws.in_overworld_map && !ws.grid.is_empty() => {
            ws.grid.find_road_preferred_path(pos, goal, &map, |p| occupied.contains(&p))
        }
        _ => map.find_dry_preferred_path(pos, goal, |p| occupied.contains(&p)),
    };
    match path {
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

/// Hostile AI: attack adjacent enemies, chase visible ones, cower/flee from unleashed *Weiya*,
/// otherwise wander.
#[allow(clippy::too_many_arguments)]
pub fn decide_ai_action(
    current: Res<CurrentActor>,
    map: Res<TileMap>,
    content: Res<ContentRegistry>,
    time: Res<GameTime>,
    social: Res<crate::social::SocialGraph>,
    ascension: Option<Res<crate::ascension_paths::AscensionPathsState>>,
    tutorial: Option<Res<crate::tutorial::TutorialState>>,
    mut telegraphs: Option<ResMut<crate::tactical_realms::PendingTelegraphs>>,
    mut rng: ResMut<SimRng>,
    mut weiya_cd: Local<std::collections::BTreeMap<(u64, u64), u64>>,
    mut log: ResMut<MessageLog>,
    mut popups: ResMut<crate::scene_popups::ScenePopupQueue>,
    mut ai: Query<
        (
            &StableId,
            &DisplayName,
            &GridPos,
            &Faction,
            &Viewshed,
            Option<&Cultivation>,
            Option<&CorpsePuppet>,
            Option<&HonorDuelist>,
            Option<&crate::dungeon::RealmGuardian>,
            Option<&CreatureKind>,
            Option<&MultiTileFootprint>,
            &mut Intent,
        ),
        (With<HostileAi>, Without<Dead>),
    >,
    others: Query<
        (
            Entity,
            &StableId,
            &DisplayName,
            &GridPos,
            &Faction,
            Option<&Cultivation>,
            Option<&AuraStance>,
            Option<&crate::persona_stats::PersonaStats>,
            Has<DirectPlayerControl>,
            Option<&MultiTileFootprint>,
        ),
        (With<BlocksMovement>, Without<Dead>),
    >,
) {
    let Some(actor) = current.0 else { return };
    let Ok((a_sid, a_name, pos, faction, viewshed, a_cult, a_puppet, a_duelist, a_boss, a_kind, a_fp, mut intent)) =
        ai.get_mut(actor)
    else {
        return;
    };
    if intent.0.is_some() {
        return;
    }
    let pos = *pos;
    let a_fp = a_fp.copied().unwrap_or(MultiTileFootprint { width: 1, height: 1 });
    let my_tier = a_cult
        .and_then(|c| content.realms.get(&c.realm))
        .map_or(0, |r| r.order);
    let immune_fear = a_puppet.is_some()
        || a_duelist.is_some()
        || a_boss.is_some()
        || a_kind.is_some_and(|k| k.0 == "bronze_puppet");

    let target = others
        .iter()
        .filter(|(e, o_sid, _, p, f, ..)| {
            *e != actor
                && viewshed.visible.contains(**p)
                && (f.0 != faction.0
                    || social.get(*a_sid, **o_sid).is_some_and(|r| {
                        r.bonds.contains(&crate::social::Bond::Enemy)
                            || r.bonds.contains(&crate::social::Bond::Nemesis)
                    }))
        })
        .min_by_key(|(_, id, _, p, ..)| (a_fp.chebyshev_to(pos, **p), **id))
        .map(|(e, o_sid, o_name, p, _, o_cult, o_stance, o_pstats, o_player, _o_fp)| {
            let mut o_tier = o_cult
                .and_then(|c| content.realms.get(&c.realm))
                .map_or(0, |r| r.order);
            if o_player
                && let Some(ap) = ascension.as_deref()
            {
                let body_equiv: u32 = match ap.tixiu.realm.tier() {
                    0 => 0,
                    1 => 1,
                    2 => 2,
                    3 => 3,
                    4 => 4,
                    5 => 5,
                    6 => 7,
                    7 => 9,
                    8 => 10,
                    _ => 11,
                };
                let soul_equiv: u32 = match ap.soul.soul_tier {
                    0 => 0,
                    1 => 2,
                    2 => 4,
                    3 => 6,
                    4 => 8,
                    5 => 10,
                    _ => 11,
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
            (e, o_sid.0, o_name.0.clone(), *p, frightened, o_player)
        });
    let occupied: BTreeSet<GridPos> = {
        let mut s = BTreeSet::new();
        for (e, _, _, p, _, _, _, _, _, fp) in others.iter() {
            if e == actor {
                continue;
            }
            if let Some(fp) = fp {
                fp.for_each_tile(*p, |t| {
                    s.insert(t);
                });
            } else {
                s.insert(*p);
            }
        }
        s
    };
    let free = |p: GridPos| {
        let mut ok = true;
        a_fp.for_each_tile(p, |t| {
            if !map.is_walkable(t) || occupied.contains(&t) {
                ok = false;
            }
        });
        ok
    };

    let in_tutorial = tutorial.as_deref().is_some_and(|t| t.active);
    if in_tutorial && a_kind.is_some_and(|k| k.0 == "bronze_puppet") {
        intent.0 = Some(Action::Wait);
        return;
    }

    let action = match target {
        Some((_, o_sid, o_name, tpos, true, o_player)) => {
            let cd = weiya_cd.get(&(a_sid.0, o_sid)).copied().unwrap_or(0);
            if time.ticks >= cd {
                weiya_cd.insert((a_sid.0, o_sid), time.ticks + 30);
                let whose = if o_player {
                    "your".to_string()
                } else {
                    format!("{o_name}'s")
                };
                log.push(
                    time.ticks,
                    format!(
                        "{} trembles before {whose} unleashed Realm Pressure and backs away!",
                        capitalize(&a_name.0)
                    ),
                );
                popups.push_floating(pos, "Cowers! (Weiya)", "weiya");
            }
            if in_tutorial {
                Action::Wait
            } else {
                best_step_away(pos, tpos, free).map_or(Action::Wait, Action::Move)
            }
        }
        Some((target, _, _, tpos, false, _)) if a_fp.chebyshev_to(pos, tpos) <= 1 => Action::Attack(target),
        Some((_, _, _, tpos, false, _)) => {
            if in_tutorial {
                Action::Wait
            } else if (a_fp.width >= 2 || a_fp.height >= 2 || a_boss.is_some())
                && a_fp.chebyshev_to(pos, tpos) <= 5
                && time.ticks.is_multiple_of(4)
                && let Some(pt) = telegraphs.as_mut()
                && !pt.entries.iter().any(|t| t.source_sid == a_sid.0)
            {
                let shape = if time.ticks.is_multiple_of(8) {
                    crate::tactical_realms::TelegraphShape::Cross5
                } else {
                    crate::tactical_realms::TelegraphShape::Ring3x3
                };
                let cells: Vec<GridPos> = shape
                    .cells_around(tpos)
                    .into_iter()
                    .filter(|p| map.in_bounds(*p))
                    .collect();
                pt.next_id = pt.next_id.wrapping_add(1);
                let tid = pt.next_id;
                let dmg = 14 + my_tier as i32 * 4;
                pt.entries.push(crate::tactical_realms::GroundTelegraph {
                    id: tid,
                    source_sid: a_sid.0,
                    label: format!("{} Crush", capitalize(&a_name.0)),
                    center: tpos,
                    cells,
                    turns_left: 2,
                    damage: dmg,
                    element: None,
                    is_tribulation: false,
                });
                log.push(
                    time.ticks,
                    format!("Danger! {} winds up a crushing strike (2 turns to dodge)!", capitalize(&a_name.0)),
                );
                popups.push_floating(tpos, "Telegraph! (2t)", "danger");
                Action::Wait
            } else {
                best_step_toward(pos, tpos, free).map_or(Action::Wait, Action::Move)
            }
        }
        None => {
            if in_tutorial || rng.chance(content.rules.ai_idle_wait_percent) {
                Action::Wait
            } else {
                let dir = Direction::ALL[rng.below(8) as usize];
                if free(pos.step(dir)) { Action::Move(dir) } else { Action::Wait }
            }
        }
    };
    intent.0 = Some(action);
}

/// Greedy single step that strictly increases distance from `threat`.
fn best_step_away(from: GridPos, threat: GridPos, free: impl Fn(GridPos) -> bool) -> Option<Direction> {
    let current = (from.chebyshev(threat), from.distance_sq(threat));
    Direction::ALL
        .into_iter()
        .map(|d| (d, from.step(d)))
        .filter(|(_, p)| free(*p))
        .map(|(d, p)| (d, (p.chebyshev(threat), p.distance_sq(threat))))
        .filter(|(_, score)| *score > current)
        .max_by_key(|(_, score)| *score)
        .map(|(d, _)| d)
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
/// return indoors to sleep at night). Unresolved obsessives silently shadow their target at range 3..=4.
pub fn decide_neutral_action(
    current: Res<CurrentActor>,
    map: Res<TileMap>,
    time: Res<GameTime>,
    content: Res<ContentRegistry>,
    obsession: Res<crate::oaths::ObsessionLedger>,
    tutorial: Option<Res<crate::tutorial::TutorialState>>,
    mut rng: ResMut<SimRng>,
    mut ai: Query<(&GridPos, &StableId, Option<&Home>, Option<&NpcSchedule>, &mut Intent), (With<NeutralAi>, Without<Dead>)>,
    blockers: Query<(Entity, &StableId, &GridPos, Option<&PlacedFurniture>), (With<BlocksMovement>, Without<Dead>)>,
) {
    let Some(actor) = current.0 else { return };
    let Ok((pos, sid, home, sched_opt, mut intent)) = ai.get_mut(actor) else { return };
    if intent.0.is_some() {
        return;
    }
    if tutorial.as_deref().is_some_and(|t| t.active) {
        intent.0 = Some(Action::Wait);
        return;
    }
    let pos = *pos;
    let home = home.map_or(pos, |h| h.0);
    let sched = sched_opt.copied();
    let square = map.find(Tile::StairsDown).unwrap_or(home);
    let occupied: BTreeSet<GridPos> = blockers
        .iter()
        .filter(|(e, .., pf)| *e != actor && !pf.is_some_and(|f| crate::furniture::is_unlocked_closed_door(&content, f)))
        .map(|(_, _, p, _)| *p)
        .collect();
    let free = |p: GridPos| map.is_walkable(p) && !map.get(p).is_water() && !occupied.contains(&p);

    let path_step = |goal: GridPos| -> Option<Action> {
        map.find_dry_preferred_path(pos, goal, |p| p != goal && occupied.contains(&p))
            .and_then(|path| path.first().copied())
            .and_then(|next| Direction::toward(pos, next).map(Action::Move))
    };
    let stalk_pos = obsession
        .0
        .get(&sid.0)
        .filter(|e| {
            e.obsession >= 35
                && !matches!(
                    e.resolution,
                    Some(crate::oaths::ObsessionResolution::Tempered | crate::oaths::ObsessionResolution::RideOrDie)
                )
        })
        .and_then(|e| blockers.iter().find(|(_, id, ..)| id.0 == e.target).map(|(_, _, p, _)| *p));
    if let Some(tp) = stalk_pos {
        let d = pos.chebyshev(tp);
        let action = if d > 4 {
            path_step(tp).unwrap_or(Action::Wait)
        } else if d < 3 {
            Direction::ALL
                .into_iter()
                .map(|dir| (dir, pos.step(dir)))
                .find(|(_, p)| free(*p) && p.chebyshev(tp) >= 3 && p.chebyshev(tp) <= 4)
                .map_or(Action::Wait, |(dir, _)| Action::Move(dir))
        } else {
            Action::Wait
        };
        intent.0 = Some(action);
        return;
    }

    let action = if let Some(s) = sched {
        match time.time_of_day() {
            TimeOfDay::Night => {
                if s.night_watch {
                    let route = [s.work_pos, square, s.leisure_pos];
                    let target = route[((time.ticks / 25) as usize + sid.0 as usize) % route.len()];
                    if pos.chebyshev(target) > 1 {
                        path_step(target).unwrap_or(Action::Wait)
                    } else {
                        Action::Wait
                    }
                } else if pos.chebyshev(s.bed_pos) <= 1 {
                    Action::Wait
                } else {
                    path_step(s.bed_pos).unwrap_or(Action::Wait)
                }
            }
            TimeOfDay::Dusk => {
                if pos.chebyshev(s.leisure_pos) > 2 {
                    path_step(s.leisure_pos).unwrap_or(Action::Wait)
                } else if rng.chance(65) {
                    Action::Wait
                } else {
                    let dir = Direction::ALL[rng.below(8) as usize];
                    let to = pos.step(dir);
                    if free(to) && to.chebyshev(s.leisure_pos) <= 3 {
                        Action::Move(dir)
                    } else {
                        Action::Wait
                    }
                }
            }
            TimeOfDay::Dawn | TimeOfDay::Day => {
                if pos.chebyshev(s.work_pos) > 1 {
                    path_step(s.work_pos).unwrap_or(Action::Wait)
                } else if rng.chance(75) {
                    Action::Wait
                } else {
                    let dir = Direction::ALL[rng.below(8) as usize];
                    let to = pos.step(dir);
                    if free(to) && to.chebyshev(s.work_pos) <= 1 {
                        Action::Move(dir)
                    } else {
                        Action::Wait
                    }
                }
            }
        }
    } else {
        match time.time_of_day() {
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
        }
    };
    intent.0 = Some(action);
}

/// Companion AI: delegates to `crate::companions::decide_companion_turn` (auto-pill healing,
/// active Heavenly Tribulation lightning evasion, & 4 Tactical Doctrines).
pub fn decide_companion_action(world: &mut World) {
    let Some(actor) = world.resource::<CurrentActor>().0 else { return };
    if world.get::<Dead>(actor).is_some() {
        return;
    }
    if world.get::<Companion>(actor).is_some() {
        crate::companions::decide_companion_turn(world, actor);
    }
}

/// Reset per-turn bookkeeping. First system of every actor turn.
pub fn begin_turn(mut outcome: ResMut<TurnOutcome>) {
    outcome.spent = false;
}

#[derive(bevy_ecs::system::SystemParam)]
pub struct ResolveEnv<'w> {
    current: Res<'w, CurrentActor>,
    map: ResMut<'w, TileMap>,
    content: Res<'w, ContentRegistry>,
    time: Res<'w, GameTime>,
    dungeon: Res<'w, crate::dungeon::Dungeon>,
    world_state: Res<'w, crate::world_sim::WorldState>,
    crime: Option<Res<'w, crate::crime_justice::CrimeJusticeState>>,
    med: Option<ResMut<'w, crate::martial_medicine::MartialMedicineState>>,
    asc: Option<Res<'w, crate::ascension_paths::AscensionPathsState>>,
}

/// Turn the current actor's [`Intent`] into events.
#[allow(clippy::too_many_arguments)]
pub fn resolve_intent(
    env: ResolveEnv,
    mut commands: Commands,
    mut queue: ResMut<EventQueue>,
    mut outcome: ResMut<TurnOutcome>,
    mut log: ResMut<MessageLog>,
    mut pending_floor: ResMut<crate::dungeon::PendingFloorChange>,
    mut pending_overland: ResMut<crate::world_sim::PendingOverlandStep>,
    mut actors: Query<
        (
            &GridPos,
            &StableId,
            &Faction,
            &mut Intent,
            &mut AutoTravel,
            Has<DirectPlayerControl>,
            Has<HostileAi>,
            Has<crate::sect::CommanderCursor>,
            Option<&QiMishap>,
            Option<&MultiTileFootprint>,
            Option<&mut CombatStatus>,
        ),
        Without<Dead>,
    >,
    occupants: Query<
        (Entity, &GridPos, &Faction, &DisplayName, Has<HostileAi>, Option<&MultiTileFootprint>),
        (With<BlocksMovement>, Without<Dead>, Without<PlacedFurniture>, Without<HarvestableNode>),
    >,
    mut furn_props: Query<(Entity, &GridPos, &DisplayName, &mut PlacedFurniture, &mut Appearance), (Without<Dead>, Without<HarvestableNode>)>,
    harvest_nodes: Query<(&GridPos, &DisplayName), With<HarvestableNode>>,
    mut cages: Query<(Entity, &GridPos, &mut PlacedFormation)>,
    prison_doors: Query<&GridPos, With<PrisonDoor>>,
) {
    let ResolveEnv { current, mut map, content, time, dungeon, world_state, crime, mut med, asc } = env;
    let Some(actor) = current.0 else { return };
    let Ok((pos, sid, faction, mut intent, mut travel, is_player, actor_hostile, is_cursor, mishap, actor_fp, mut combat_status)) = actors.get_mut(actor) else {
        return;
    };
    let pos = *pos;
    let actor_fp = actor_fp.copied().unwrap_or(MultiTileFootprint { width: 1, height: 1 });
    let Some(mut action) = intent.0.take() else { return };
    if !is_cursor
        && let Some(st) = combat_status.as_mut()
    {
        if st.stunned_turns > 0 {
            st.stunned_turns -= 1;
            if is_player {
                log.push(time.ticks, "You are stunned by crackling qi and lose your turn!");
                travel.0 = None;
            }
            outcome.spent = true;
            return;
        }
        if st.rooted_turns > 0 {
            st.rooted_turns -= 1;
            if matches!(action, Action::Move(_)) {
                if is_player {
                    log.push(time.ticks, "Sword-array pins hold you fast! You cannot step away.");
                    travel.0 = None;
                }
                action = Action::Wait;
            }
        }
    }

    match action {
        Action::Wait => outcome.spent = true,
        Action::Move(dir) => {
            let eff_dir = if !is_cursor && mishap.is_some_and(|m| m.reversed_turns > 0) {
                dir.opposite()
            } else {
                dir
            };
            let to = pos.step(eff_dir);
            if is_cursor {
                if map.in_bounds(to) {
                    queue.push(SimEvent::Moved { entity: actor, from: pos, to });
                    outcome.spent = true;
                }
                return;
            }
            if let Some(m_res) = med.as_mut()
                && let Some(st) = m_res.target_states.get_mut(&sid.0)
                && st.root_turns > 0
            {
                let legs_tier = asc
                    .as_ref()
                    .map_or(0, |a| a.tixiu.region_tiers[crate::ascension_paths::BodyRegion::Legs.idx()]);
                if is_player && legs_tier >= 3 {
                    st.root_turns = 0;
                    log.push(time.ticks, "Your forged Legs shrug off the Yongquan acupoint pin!");
                } else {
                    st.root_turns -= 1;
                    if is_player {
                        log.push(time.ticks, "Yongquan acupoint seal locks your ankles to the ground!");
                        travel.0 = None;
                    }
                    outcome.spent = true;
                    return;
                }
            }
            if is_player
                && !is_cursor
                && crime.as_deref().is_some_and(|c| c.snared_until_tick > time.ticks)
            {
                log.push(time.ticks, "Rooting chain-bolas pin your legs, you struggle against the iron links!".to_string());
                outcome.spent = true;
                return;
            }
            if crate::sealing::check_sealing_array_step(sid.0, pos, to, &content, &cages) {
                if is_player {
                    log.push(time.ticks, "An active Sealing Array locks every exit across this boundary!");
                    travel.0 = None;
                }
                outcome.spent = true;
                return;
            }
            if let Some(rem) = crate::oaths::check_sealing_cage_step(sid.0, pos, to, &content, &mut cages, &mut commands) {
                if is_player {
                    log.push(time.ticks, format!("Crimson barrier threads block your escape! ({rem} layer(s) remaining)"));
                    travel.0 = None;
                }
                outcome.spent = true;
                return;
            }
            if is_player && prison_doors.iter().any(|dp| *dp == to) {
                let is_yin = asc.as_ref().is_some_and(|a| a.soul.yin_soul_turns > 0);
                if is_yin {
                    log.push(time.ticks, "Your out-of-body Yin-Soul drifts straight through the iron bars!");
                    queue.push(SimEvent::Moved { entity: actor, from: pos, to });
                    outcome.spent = true;
                    return;
                }
                log.push(
                    time.ticks,
                    "Locked spirit-iron bars block the cell! Right-click the bars or jailer to escape, or meditate to erode your seal.",
                );
                travel.0 = None;
                return;
            }
            if let Some((fe, _, fname, mut pf, mut app)) = furn_props.iter_mut().find(|(_, p, ..)| **p == to) {
                let is_door = content
                    .furniture
                    .get(&pf.def_id)
                    .is_some_and(|d| d.category == crate::content::FurnitureCategory::Door);
                let blocks_furn = content
                    .furniture
                    .get(&pf.def_id)
                    .is_some_and(|d| d.blocks_movement);
                if is_door && pf.closed {
                    if is_player && asc.as_ref().is_some_and(|a| a.soul.yin_soul_turns > 0) {
                        log.push(time.ticks, format!("Your out-of-body Yin-Soul drifts through the {}!", fname.0));
                        queue.push(SimEvent::Moved { entity: actor, from: pos, to });
                        outcome.spent = true;
                    } else if pf.locked {
                        let arms_tier = asc
                            .as_ref()
                            .map_or(0, |a| a.tixiu.region_tiers[crate::ascension_paths::BodyRegion::Arms.idx()]);
                        if is_player && arms_tier >= 4 {
                            pf.locked = false;
                            pf.closed = false;
                            app.sprite = Some("furn_door_open".to_string());
                            commands.entity(fe).remove::<BlocksMovement>();
                            log.push(time.ticks, format!("Your forged Arms smash the bolted {} open!", fname.0));
                            outcome.spent = true;
                        } else if is_player {
                            log.push(time.ticks, format!("The {} is bolted shut.", fname.0));
                            travel.0 = None;
                        }
                    } else {
                        pf.closed = false;
                        app.sprite = Some("furn_door_open".to_string());
                        commands.entity(fe).remove::<BlocksMovement>();
                        if is_player {
                            log.push(time.ticks, format!("You push the {} open.", fname.0));
                        }
                        outcome.spent = true;
                    }
                    return;
                } else if blocks_furn {
                    if is_player {
                        log.push(time.ticks, format!("The {} is in the way.", fname.0));
                        travel.0 = None;
                    }
                    return;
                }
            }
            if let Some((_, nname)) = harvest_nodes.iter().find(|(p, _)| **p == to) {
                if is_player {
                    log.push(time.ticks, format!("The {} blocks your path (right-click to harvest).", nname.0));
                    travel.0 = None;
                }
                return;
            }
            let occupant = occupants.iter().find(|(e, p, _, _, _, fp)| {
                if *e == actor {
                    return false;
                }
                let ofp = fp.copied().unwrap_or(MultiTileFootprint { width: 1, height: 1 });
                let mut hit = false;
                actor_fp.for_each_tile(to, |t| {
                    if ofp.covers(**p, t) {
                        hit = true;
                    }
                });
                hit
            });
            match occupant {
                // Bumping only attacks when one side is hostile (never a peaceful villager).
                Some((other, _, other_faction, _, other_hostile, _))
                    if other_faction.0 != faction.0 && (other_hostile || actor_hostile) =>
                {
                    queue.push(SimEvent::AttackAttempt { attacker: actor, target: other });
                    outcome.spent = true;
                }
                Some((_, _, _, name, _, _)) => {
                    if is_player {
                        log.push(time.ticks, format!("The {} is in the way.", name.0));
                        travel.0 = None;
                    }
                }
                None if {
                    let mut walkable = true;
                    actor_fp.for_each_tile(to, |t| {
                        if !map.is_walkable(t) {
                            walkable = false;
                        }
                    });
                    walkable
                } => {
                    queue.push(SimEvent::Moved { entity: actor, from: pos, to });
                    outcome.spent = true;
                }
                None => {
                    if is_player
                        && !is_cursor
                        && dungeon.floor == 0
                        && world_state.overland_active
                        && !world_state.in_overworld_map
                        && !world_state.sites.is_empty()
                    {
                        if !map.in_bounds(to) {
                            let dx = if to.x < 0 {
                                -1
                            } else if to.x >= map.width() {
                                1
                            } else {
                                0
                            };
                            let dy = if to.y < 0 {
                                -1
                            } else if to.y >= map.height() {
                                1
                            } else {
                                0
                            };
                            pending_overland.0 = Some((dx, dy, pos));
                            travel.0 = None;
                            return;
                        }
                        if pos.x > 0
                            && pos.x < map.width() - 1
                            && pos.y > 0
                            && pos.y < map.height() - 1
                            && (to.x == 0 || to.x == map.width() - 1 || to.y == 0 || to.y == map.height() - 1)
                        {
                            let dx = if to.x == 0 {
                                -1
                            } else if to.x == map.width() - 1 {
                                1
                            } else {
                                0
                            };
                            let dy = if to.y == 0 {
                                -1
                            } else if to.y == map.height() - 1 {
                                1
                            } else {
                                0
                            };
                            pending_overland.0 = Some((dx, dy, pos));
                            travel.0 = None;
                            return;
                        }
                    }
                    if is_player {
                        let arms_tier = asc
                            .as_ref()
                            .map_or(0, |a| a.tixiu.region_tiers[crate::ascension_paths::BodyRegion::Arms.idx()]);
                        if arms_tier >= 4
                            && map.in_bounds(to)
                            && map.get(to) == Tile::Wall
                            && to.x > 0
                            && to.y > 0
                            && to.x + 1 < map.width()
                            && to.y + 1 < map.height()
                        {
                            map.set(to, Tile::Floor);
                            log.push(time.ticks, "Your forged Arms shatter the stone wall to rubble!");
                            outcome.spent = true;
                        } else {
                            log.push(time.ticks, format!("You bump into the {}.", map.get(to).label()));
                        }
                        travel.0 = None;
                    }
                }
            }
        }
        Action::Attack(target) => match occupants.get(target) {
            Ok((_, tpos, _, _, _, tfp))
                if target != actor
                    && tfp
                        .copied()
                        .unwrap_or(MultiTileFootprint { width: 1, height: 1 })
                        .chebyshev_to(*tpos, pos)
                        <= actor_fp.width.max(actor_fp.height).max(1) as i32 =>
            {
                queue.push(SimEvent::AttackAttempt { attacker: actor, target });
                outcome.spent = true;
            }
            _ => {
                if is_player {
                    log.push(time.ticks, "There is nothing there to attack.");
                }
            }
        },
        Action::AimedAttack(target, aim) => match occupants.get(target) {
            Ok((_, tpos, _, _, _, tfp))
                if target != actor
                    && tfp
                        .copied()
                        .unwrap_or(MultiTileFootprint { width: 1, height: 1 })
                        .chebyshev_to(*tpos, pos)
                        <= actor_fp.width.max(actor_fp.height).max(1) as i32 =>
            {
                queue.push(SimEvent::AimedAttackAttempt { attacker: actor, target, aim });
                outcome.spent = true;
            }
            _ => {
                if is_player {
                    log.push(time.ticks, "There is nothing adjacent there to strike.");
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
        | Action::Probe(_)
        | Action::BuyItem(..)
        | Action::SellItem(..)
        | Action::UseTeleportArray
        | Action::ChooseTechniqueEvolution(..)
        | Action::SwearOath(..)
        | Action::ImpartDao(_)
        | Action::EmbraceDevotion(_)
        | Action::RebukeObsession(_)
        | Action::OfferIncense(_) => {}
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
                crate::mishaps::trigger_leaky_sword_qi(world, entity, None);
                crate::weiya::check_player_overlord_pressure(world, entity);
                if matches!(world.resource::<GameTime>().time_of_day(), TimeOfDay::Dusk | TimeOfDay::Night)
                    && world.get::<crate::skills::LearnedSkills>(entity).is_some()
                {
                    let my_fac = world.get::<Faction>(entity).map(|f| f.0.clone()).unwrap_or_default();
                    let near_hostile = {
                        let mut q = world.query_filtered::<(&GridPos, &Faction), (With<HostileAi>, Without<Dead>)>();
                        q.iter(world).any(|(p, f)| f.0 != my_fac && p.chebyshev(to) <= 10)
                    };
                    if near_hostile {
                        crate::skills::practice(world, entity, crate::skills::SkillId::BreathStealth, 1);
                    }
                    crate::sect_trials::tick_sect_trial(world);
                    crate::biaoju_caravan::tick_biaoju_skirmish_world(world);
                    crate::continuity::tick_diyu_trial_world(world);
                }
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
            SimEvent::AttackAttempt { attacker, target } => handle_attack(world, attacker, target, None),
            SimEvent::AimedAttackAttempt { attacker, target, aim } => handle_attack(world, attacker, target, Some(aim)),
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

fn handle_attack(world: &mut World, attacker: Entity, target: Entity, aim: Option<AimTarget>) {
    if !is_alive(world, attacker) || !is_alive(world, target) {
        return;
    }
    let Some(combat) = world.get::<Combat>(attacker).copied() else { return };
    if let Some(aim_part) = aim {
        let cost = aim_part.qi_cost();
        if let Some((cur_qi, has_max)) = world.get::<Qi>(attacker).map(|q| (q.current, q.max > 0))
            && has_max
        {
            if cur_qi < cost {
                if world.get::<DirectPlayerControl>(attacker).is_some() {
                    push_log(world, format!("Not enough qi for aimed {} strike ({cur_qi}/{cost}).", aim_part.label()));
                }
                return;
            }
            if let Some(mut qi) = world.get_mut::<Qi>(attacker) {
                qi.current -= cost;
            }
        }
    }

    // People remember who attacked them; peaceful folk fight back; betrayal & harm spread.
    provoke_on_attack(world, attacker, target);
    if world.get::<DirectPlayerControl>(attacker).is_some() {
        crate::knowledge::reveal_to_player(world, target, crate::knowledge::KNOW_REALM_HP | crate::knowledge::KNOW_GEAR_WALLET);
    }
    crate::oaths::check_direct_harm_oath_violation(world, attacker, target);

    let (a_name, a_is_player) = label(world, attacker);
    let (t_name, _) = label(world, target);
    let weapons = items::wielded_weapons(world, attacker);
    let multi_wield = aim.is_none() && weapons.len() >= 2;
    let dw_lv = crate::skills::effective_skill_power(crate::skills::skill_level(world, attacker, crate::skills::SkillId::DualWielding)) as u16;
    let iron_fist_lv = crate::skills::effective_skill_power(crate::skills::skill_level(world, attacker, crate::skills::SkillId::IronFist)) as u16;
    let one_arm_lv = crate::skills::effective_skill_power(crate::skills::skill_level(world, attacker, crate::skills::SkillId::OneArmedBalance)) as u16;
    let heavy_lv = crate::skills::effective_skill_power(crate::skills::skill_level(world, attacker, crate::skills::SkillId::HeavyImpact)) as u16;
    let has_severed_arm = world.get::<Body>(attacker).is_some_and(|b| {
        b.parts
            .iter()
            .any(|p| !p.internal && matches!(p.kind.as_str(), "arm" | "hand") && p.condition == PartCondition::Severed)
    });

    // Deadpan systemic quirk: an awakened primary Artifact Spirit can grow jealous of sharing grips!
    let mut jealous_offhand_penalty = 0i32;
    if multi_wield
        && let Some(spirit_sid) = world.get::<ItemInstance>(weapons[0].0).and_then(|i| i.spirit_id)
        && let Some(att_sid) = world.get::<StableId>(attacker).copied()
    {
        let now = world.resource::<GameTime>().ticks;
        let fade = world.resource::<ContentRegistry>().rules.memory_fade_ticks;
        let op = world
            .resource::<crate::social::SocialGraph>()
            .get(StableId(spirit_sid), att_sid)
            .map_or(0, |r| r.opinion(now, fade));
        if op < 60 && world.resource_mut::<SimRng>().chance(15) {
            jealous_offhand_penalty = -5;
            push_log_seen(world, &[attacker], format!("Your blood-bound {} hums coldly at sharing your grip.", weapons[0].1));
        }
    }

    let strikes: Vec<(Option<Entity>, Option<String>, crate::content::IntRange, i32, u32)> = if weapons.is_empty() {
        let acc_bonus = if iron_fist_lv >= 1 { iron_fist_lv as i32 * 2 } else { 0 };
        let dmg_bonus = if iron_fist_lv >= 1 { iron_fist_lv as i32 / 2 } else { 0 };
        let dmg = crate::content::IntRange { min: combat.damage.min + dmg_bonus, max: combat.damage.max + dmg_bonus };
        vec![(None, None, dmg, acc_bonus, 100)]
    } else if multi_wield {
        weapons
            .iter()
            .enumerate()
            .map(|(idx, (e, name, dmg))| {
                if idx == 0 {
                    let acc_mod = if dw_lv == 0 { -18 } else { (-18 + dw_lv as i32 * 2).min(4) };
                    (Some(*e), Some(name.clone()), *dmg, acc_mod, 100)
                } else {
                    let extra_arm_pen = if idx >= 2 && dw_lv < 6 { -10 } else { 0 };
                    let acc_mod = (if dw_lv == 0 { -32 } else { (-32 + dw_lv as i32 * 3).min(0) }) + extra_arm_pen + jealous_offhand_penalty;
                    let dmg_pct = if dw_lv == 0 { 50 } else { (50 + dw_lv as u32 * 5).min(100) };
                    (Some(*e), Some(name.clone()), *dmg, acc_mod, dmg_pct)
                }
            })
            .collect()
    } else {
        let (e, name, dmg) = &weapons[0];
        let mut acc_mod = 0i32;
        let mut dmg_mod = *dmg;
        if has_severed_arm && one_arm_lv >= 1 {
            acc_mod += one_arm_lv as i32 * 2;
            let b = one_arm_lv as i32 / 3;
            dmg_mod.min += b;
            dmg_mod.max += b;
        }
        vec![(Some(*e), Some(name.clone()), dmg_mod, acc_mod, 100)]
    };

    let att_gear = crate::gear::equipped_gear_summary(world, attacker);
    let def_gear = crate::gear::equipped_gear_summary(world, target);
    let armor_base = items::total_armor(world, target);
    let pierce_lv = crate::skills::effective_skill_power(crate::skills::max_rider_level(world, attacker, crate::skills::SkillRider::ArmorPierce));
    let armor_after_pierce = (armor_base - pierce_lv).max(0);
    let armor = if att_gear.armor_rend_pct > 0 {
        ((armor_after_pierce as i64) * (100 - att_gear.armor_rend_pct as i64) / 100).max(0) as i32
    } else {
        armor_after_pierce
    };
    let frenzy_lv = crate::skills::effective_skill_power(crate::skills::max_rider_level(world, attacker, crate::skills::SkillRider::LowHpFrenzy));
    let attacker_low = world.get::<Health>(attacker).is_some_and(|h| h.current * 2 <= h.max);
    let bleed_lv = crate::skills::effective_skill_power(crate::skills::max_rider_level(world, attacker, crate::skills::SkillRider::BleedFlurry));
    let mad_dodge = crate::persona_stats::mad_daoist_evasion_bonus(world, target);
    let evasion_lv = (crate::skills::effective_skill_power(crate::skills::skill_level(world, target, crate::skills::SkillId::SevenStarEvasion))
        + crate::skills::effective_skill_power(crate::skills::max_rider_level(world, target, crate::skills::SkillRider::RiposteOnDodge))
        + mad_dodge)
        .max(0) as u16;
    let weapon_skill = weapons.first().and_then(|(we, wname, _)| {
        let fam = items::item_def(world, *we).and_then(|d| d.weapon_family.as_deref());
        match fam {
            Some("jian") => return Some(crate::skills::SkillId::Swordplay),
            Some("dao") => return Some(crate::skills::SkillId::SabreCleaving),
            Some("spear" | "halberd" | "staff") => return Some(crate::skills::SkillId::SpearReach),
            Some("fist") => return Some(crate::skills::SkillId::IronFist),
            Some("fan" | "zither") => return Some(crate::skills::SkillId::GuqinMusic),
            Some("needle") => return Some(crate::skills::SkillId::HiddenWeapons),
            _ => {}
        }
        let kind = world.get::<ItemKind>(*we).map(|k| k.0.as_str()).unwrap_or("");
        let lower = wname.to_lowercase();
        if kind.contains("jian") || lower.contains("sword") || lower.contains("jian") {
            Some(crate::skills::SkillId::Swordplay)
        } else if kind.contains("dao") || lower.contains("sabre") || lower.contains("dao") {
            Some(crate::skills::SkillId::SabreCleaving)
        } else if kind.contains("halberd") || kind.contains("spear") || lower.contains("halberd") || lower.contains("spear") {
            Some(crate::skills::SkillId::SpearReach)
        } else {
            None
        }
    });
    let weapon_skill_lv = weapon_skill.map_or(0, |sk| crate::skills::effective_skill_power(crate::skills::skill_level(world, attacker, sk)));
    let body_strike = world.get::<ThreePaths>(attacker).map_or(0, |p| p.body_stage as i32);
    let (_, _, species_dmg, _, _) = crate::species::stat_modifiers_for(world, attacker);
    let (war_dmg, _) = crate::mortal_empire::war_formation_combat_bonus(world, attacker);
    let (_, path_dmg, _, _) = crate::ascension_paths::tixiu_and_soul_bonuses(world, attacker);
    let (fabao_dmg, _) = crate::natal_alchemy::natal_fabao_combat_bonus(world, attacker);
    let (_, _, _, _, target_species_armor) = crate::species::stat_modifiers_for(world, target);
    let armor = armor + target_species_armor;
    let demonic_pct = cultivation::demonic_power_bonus_pct(world, attacker)
        + if world.get::<DirectPlayerControl>(attacker).is_some() && crate::sect_politics::is_mad_monk_asura(world) {
            35
        } else {
            0
        };
    let ride_or_die = world
        .get::<Companion>(attacker)
        .and_then(|c| world.resource::<crate::social::StableIndex>().get(StableId(c.leader)).map(|e| (c, e)))
        .is_some_and(|(_, leader_e)| {
            crate::oaths::is_ride_or_die_for(world, attacker, leader_e)
                && matches!(
                    (world.get::<GridPos>(attacker), world.get::<GridPos>(leader_e)),
                    (Some(ap), Some(lp)) if ap.chebyshev(*lp) <= 6
                )
        });
    let fervor_dmg_pct = (if ride_or_die { 20 } else { 0 })
        + if attacker_low && frenzy_lv > 0 { 15 + frenzy_lv * 5 } else { 0 }
        + bleed_lv * 6;
    let fervor_acc = (if ride_or_die { 10 } else { 0 })
        + weapon_skill_lv * 2
        + if attacker_low && frenzy_lv > 0 { 8 + frenzy_lv * 2 } else { 0 };
    let target_max_hp = world.get::<Health>(target).map_or(20, |h| h.max);
    let aim_penalty = aim.map_or(0, AimTarget::acc_penalty);
    let mut dealt_damage = false;

    let innate_atk_base = if weapons.is_empty() {
        0
    } else {
        cultivation::innate_attack_bonus(world, attacker) as i64
    };
    let innate_atk = innate_atk_base
        + (cultivation::innate_attack_bonus(world, attacker) as i64 * att_gear.atk_resonance_pct as i64) / 100;
    for (w_entity, w_name, damage, acc_mod, dmg_pct) in strikes {
        if !is_alive(world, target) {
            break;
        }
        let pierce = w_entity
            .and_then(|we| crate::weiya::weapon_or_item_pierces_weiya(world, we))
            .or_else(|| att_gear.weiya_pierce.then_some(crate::weiya::WeiyaPierceSource::HeavenlyImmortalRelic));
        let effective_acc = (combat.accuracy as i32 + acc_mod + aim_penalty + fervor_acc - evasion_lv as i32 * 2).clamp(5, 100) as u32;
        let (hit, is_crit, pre_armor, post_armor, heavy_trauma) = {
            let mut rng = world.resource_mut::<SimRng>();
            let hit = rng.chance(effective_acc);
            let crit = hit && att_gear.crit_chance > 0 && rng.chance(att_gear.crit_chance as u32);
            let roll = rng.range_inclusive(damage.min, damage.max) as i64
                + innate_atk
                + body_strike as i64
                + (weapon_skill_lv / 2) as i64
                + species_dmg as i64
                + war_dmg as i64
                + path_dmg as i64
                + fabao_dmg as i64;
            let eff_dmg_pct = (dmg_pct as i32 + demonic_pct + fervor_dmg_pct) as i64;
            let base_scaled = if eff_dmg_pct == 100 { roll } else { (roll * eff_dmg_pct + 50) / 100 };
            let scaled = if crit { base_scaled * 150 / 100 } else { base_scaled };
            let amount = (scaled - armor as i64).clamp(0, i32::MAX as i64) as i32;
            let heavy = hit && (amount as i64) >= ((target_max_hp as i64) * 35 / 100).max(6) && rng.chance(25);
            (hit, crit, scaled.clamp(0, i32::MAX as i64) as i32, amount, heavy)
        };
        let amount = if hit && (post_armor > 0 || pre_armor > 0) {
            crate::weiya::resolve_combat_weiya(world, attacker, target, post_armor, pre_armor, pierce).0
        } else {
            post_armor
        };
        let target_bell_turns = crate::ascension_paths::active_vajra_bell_turns(world, target);
        let amount = if hit && amount > 0 && target_bell_turns > 0 {
            let t_unbound = crate::ascension_paths::unbound_flesh_tier_of(world, target);
            let red = if t_unbound >= 1 { 50 + (t_unbound as i32 * 5).min(20) } else { 35 };
            ((amount as i64) * (100 - red as i64) / 100).max(1) as i32
        } else {
            amount
        };

        let with = match &w_name {
            Some(name) => format!(" with {} {name}", if a_is_player { "your" } else { "its" }),
            None => String::new(),
        };
        let attacker_text = capitalize(&a_name);
        if hit {
            if let Some(we) = w_entity {
                items::wear_and_report(world, attacker, we);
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
            dealt_damage = true;
            crate::ascension_paths::on_shackled_exertion(world, attacker);
            let target_blood_furnace = crate::ascension_paths::tixiu_incinerates_poison_and_possession(world, target);
            crate::ascension_paths::apply_xinmo_counter_exposure(world, attacker, target_blood_furnace);
            cultivation::gain_body_exp(world, attacker, 2);
            cultivation::gain_body_exp(world, target, 2);
            let verb = if a_is_player { "hit" } else { "hits" };
            let aim_note = aim.map_or_else(String::new, |a| format!(" (aimed at {})", a.label()));
            let crit_note = if is_crit { " Critical strike!" } else { "" };
            push_log_seen(world, &[attacker, target], format!("{attacker_text} {verb} {t_name}{with}{aim_note} for {amount} damage.{crit_note}"));
            if let Some(we) = w_entity
                && let Some(inst) = world.get::<ItemInstance>(we).cloned()
            {
                let mut weapon_elems = Vec::new();
                let reg = world.resource::<ContentRegistry>();
                for eid in &inst.enchantments {
                    if let Some(el) = reg.enchantments.get(eid).and_then(|ed| ed.element) {
                        weapon_elems.push(el.label().to_string());
                    }
                }
                for el in weapon_elems {
                    match world.get_mut::<ElementalDamageTaken>(target) {
                        Some(mut track) => *track.0.entry(el).or_insert(0) += amount,
                        None => {
                            let mut m = std::collections::BTreeMap::new();
                            m.insert(el, amount);
                            world.entity_mut(target).insert(ElementalDamageTaken(m));
                        }
                    }
                }
            }
            world.resource_mut::<EventQueue>().push(SimEvent::Damage { target, source: Some(attacker), amount });
            crate::gear::trigger_combat_gear_procs(world, attacker, target, amount, &att_gear, &def_gear);
            crate::crucible_soul_depth::on_arms_counter_shock(world, target, attacker, amount);
            if target_bell_turns > 0 && is_alive(world, attacker) {
                let t_unbound = crate::ascension_paths::unbound_flesh_tier_of(world, target);
                let refl_pct: i64 = if t_unbound >= 1 { 85 + t_unbound as i64 * 10 } else { 45 };
                let refl_base = ((pre_armor.max(amount) as i64) * refl_pct / 100)
                    + (cultivation::innate_attack_bonus(world, target) as i64 / 2);
                let refl_dmg = refl_base.clamp(1, i32::MAX as i64) as i32;
                world.resource_mut::<EventQueue>().push(SimEvent::Damage {
                    target: attacker,
                    source: Some(target),
                    amount: refl_dmg,
                });
                let bell_name = if t_unbound >= 1 { "Indestructible Vajra Bell" } else { "Iron-Bell Counter" };
                push_log_seen(
                    world,
                    &[attacker, target],
                    format!("GONG! {bell_name} rebounds {refl_dmg} shockwave damage back into {attacker_text}!"),
                );
                if t_unbound >= 1 {
                    knockback_entity(world, target, attacker, refl_dmg, true);
                }
            }

            if let Some(aim_part) = aim {
                resolve_aimed_effect(world, attacker, target, aim_part, amount);
            } else {
                if heavy_trauma && let Some((part, cond, ext)) = crate::meridians::injure_limb_or_meridian(world, target) {
                    let whose = if world.get::<DirectPlayerControl>(target).is_some() {
                        "Your".to_string()
                    } else {
                        format!("{}'s", capitalize(&t_name))
                    };
                    let suffix = if ext && cond == PartCondition::Damaged { "crippled" } else { cond.label() };
                    push_log_seen(world, &[attacker, target], format!("{whose} {part} is {suffix}!"));
                }
                let att_unbound = crate::ascension_paths::unbound_flesh_tier_of(world, attacker);
                if att_unbound >= 1
                    && let Some(mut ap) = world.get_resource_mut::<crate::ascension_paths::AscensionPathsState>()
                {
                    ap.tixiu.blood_vitality = (ap.tixiu.blood_vitality + 2).min(ap.tixiu.max_blood_vitality);
                }
                let do_kb = ((amount as i64) >= ((target_max_hp as i64) * 45 / 100).max(10) && body_strike >= 2)
                    || (heavy_lv >= 1 && world.resource_mut::<SimRng>().chance(heavy_lv as u32 * 4))
                    || (att_unbound >= 1 && world.resource_mut::<SimRng>().chance(50));
                if do_kb {
                    knockback_entity(world, attacker, target, amount + body_strike + heavy_lv as i32, false);
                }
            }
        }
    }

    if dealt_damage {
        if world.get::<DirectPlayerControl>(attacker).is_some() {
            crate::tutorial::mark_ch1_step(world, crate::tutorial::BIT_COMBAT_TECH);
        }
        if let Some(sk) = weapon_skill {
            crate::skills::practice(world, attacker, sk, 1);
        }
        if evasion_lv > 0 {
            crate::skills::practice(world, target, crate::skills::SkillId::SevenStarEvasion, 1);
        }
        if let Some((uid, _, _)) = crate::skills::active_unique_skill(world, attacker)
            && world.get::<DirectPlayerControl>(target).is_some()
        {
            crate::skills::record_unique_combat_witness(world, target, attacker, uid);
        }
        if multi_wield {
            crate::skills::practice(world, attacker, crate::skills::SkillId::DualWielding, 1);
        } else if weapons.is_empty() {
            crate::skills::practice(world, attacker, crate::skills::SkillId::IronFist, 1);
        } else if has_severed_arm {
            crate::skills::practice(world, attacker, crate::skills::SkillId::OneArmedBalance, 1);
        }
    }
}

fn resolve_aimed_effect(world: &mut World, attacker: Entity, target: Entity, aim: AimTarget, amount: i32) {
    let (t_name, _) = label(world, target);
    let whose = if world.get::<DirectPlayerControl>(target).is_some() {
        "Your".to_string()
    } else {
        format!("{}'s", capitalize(&t_name))
    };
    match aim {
        AimTarget::Arm if amount >= 2 && world.resource_mut::<SimRng>().chance(65) => {
            if let Some((part, cond)) = crate::meridians::injure_specific_part_kind(world, target, &["arm", "hand"]) {
                let suffix = if cond == PartCondition::Damaged { "crippled" } else { cond.label() };
                push_log_seen(world, &[attacker, target], format!("Targeted strike! {whose} {part} is {suffix}!"));
            }
        }
        AimTarget::Legs if amount >= 2 && world.resource_mut::<SimRng>().chance(70) => {
            if let Some((part, cond)) = crate::meridians::injure_specific_part_kind(world, target, &["legs", "feet"]) {
                let suffix = if cond == PartCondition::Damaged { "crippled" } else { cond.label() };
                push_log_seen(world, &[attacker, target], format!("Sweep strike! {whose} {part} is {suffix}!"));
            }
        }
        AimTarget::Head if amount >= 2 => {
            if world.resource_mut::<SimRng>().chance(40)
                && let Some((part, _)) = crate::meridians::injure_specific_part_kind(world, target, &["head"])
            {
                push_log_seen(world, &[attacker, target], format!("Ringing blow leaves {whose} {part} concussed!"));
            }
            knockback_entity(world, attacker, target, amount + 6, true);
        }
        AimTarget::Dantian if amount >= 3 && world.resource_mut::<SimRng>().chance(60) => {
            if let Some(cond) = crate::meridians::injure_dantian(world, target) {
                if cond == PartCondition::Severed {
                    push_log_seen(
                        world,
                        &[attacker, target],
                        format!("{whose} lower dantian shatters, their cultivation qi scatters to the winds!"),
                    );
                } else {
                    push_log_seen(world, &[attacker, target], format!("{whose} lower dantian is {}!", cond.label()));
                }
            }
        }
        _ => {}
    }
}

/// Push `target` 1 tile away from `attacker`, smashing through destructible interior walls under heavy impact.
pub fn knockback_entity(world: &mut World, attacker: Entity, target: Entity, force: i32, forced_slam: bool) {
    if !is_alive(world, target) {
        return;
    }
    let (Some(apos), Some(tpos)) = (world.get::<GridPos>(attacker).copied(), world.get::<GridPos>(target).copied()) else {
        return;
    };
    let Some(dir) = Direction::toward(apos, tpos) else { return };
    let dest = tpos.step(dir);
    let occupied = {
        let mut q = world.query_filtered::<(Entity, &GridPos), (With<BlocksMovement>, Without<Dead>)>();
        q.iter(world).any(|(e, p)| e != target && *p == dest)
    };
    let (w, h, tile) = {
        let map = world.resource::<TileMap>();
        if !map.in_bounds(dest) {
            return;
        }
        (map.width(), map.height(), map.get(dest))
    };
    let (t_name, _) = label(world, target);
    if tile.is_walkable() && !occupied {
        if let Some(mut p) = world.get_mut::<GridPos>(target) {
            *p = dest;
        }
        crate::skills::practice(world, attacker, crate::skills::SkillId::HeavyImpact, 1);
        push_log_seen(world, &[attacker, target], format!("The force knocks {} backward!", t_name));
    } else if tile == Tile::Wall && dest.x > 0 && dest.y > 0 && dest.x + 1 < w && dest.y + 1 < h && (forced_slam || force >= 10) {
        world.resource_mut::<TileMap>().set(dest, Tile::Floor);
        if let Some(mut p) = world.get_mut::<GridPos>(target) {
            *p = dest;
        }
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target, source: Some(attacker), amount: 4 });
        crate::skills::practice(world, attacker, crate::skills::SkillId::HeavyImpact, 2);
        push_log_seen(
            world,
            &[attacker, target],
            format!("{} crashes straight through the wall in a shower of splinters and dust!", capitalize(&t_name)),
        );
    }
}

fn handle_damage(world: &mut World, target: Entity, source: Option<Entity>, amount: i32) {
    if !is_alive(world, target) || crate::nemesis::player_is_captive(world, target) {
        return;
    }
    let amount = crate::heaven_court_depth::absorb_faith_shield(world, target, amount);
    let Some(mut health) = world.get_mut::<Health>(target) else { return };
    let hp_before = health.current;
    health.current -= amount.max(0);
    let (hp_after, hp_max) = (health.current, health.max);
    let low_hp = health.current > 0 && (health.current as i64) * 100 <= (health.max as i64) * 35;
    let dead = health.current <= 0;
    if low_hp && amount > 0 {
        crate::skills::practice(world, target, crate::skills::SkillId::ScarBody, 1);
    }
    if !dead && amount > 0 && (1..=2).contains(&hp_after) {
        crate::skills::trigger_fortuitous_encounter(
            world,
            target,
            crate::skills::FortuitousTrigger::NearDeathSurvival,
        );
        crate::persona_stats::grow_persona_stat(
            world,
            target,
            crate::persona_stats::PersonaAttr::Fortune,
            1,
            "surviving the brink of death",
        );
    }
    if amount > 0
        && let Some(src) = source
    {
        crate::nemesis::record_mistreatment(world, src, target);
    }
    if crate::sect_trials::try_resolve_sect_trial_combat(world, target, source) {
        return;
    }
    if crate::duels::try_resolve_honor_duel_yield(world, target, source) {
        return;
    }
    if dead {
        if !crate::heaven_court_depth::try_phoenix_nirvana_revive(world, target)
            && !crate::crucible_soul_depth::try_soul_fenshen_vessel_revive(world, target)
            && !crate::gu_worms::try_spring_autumn_cicada_revive(world, target)
            && !crate::possession::try_ring_bailout(world, target)
        {
            world.resource_mut::<EventQueue>().push(SimEvent::Died { entity: target, killer: source });
        }
    } else if amount > 0 {
        crate::crucible_soul_depth::on_yin_soul_anchor_or_decoy_hit(world, target, source, amount);
        crate::tianji_scrolls::on_wearer_heavy_hit(world, target, amount, hp_max);
        crate::nemesis::try_flee(world, target, source, hp_before, hp_after, hp_max);
    }
}

pub(crate) fn handle_death(world: &mut World, entity: Entity, killer: Option<Entity>) {
    if !is_alive(world, entity) {
        return;
    }
    if crate::tutorial::try_safe_practice_rescue(world, entity) {
        return;
    }
    if crate::crime_justice::try_constable_capture_player(world, entity, killer) {
        return;
    }
    if crate::nemesis::try_capture_player(world, entity, killer) {
        return;
    }
    if crate::possession::try_player_duoshe_on_death(world, entity) {
        return;
    }
    crate::nemesis::on_death(world, entity, killer);
    if let Some(killer) = killer
        && is_alive(world, killer)
    {
        crate::commerce::award_kill_merit(world, killer, entity);
        if world.get::<DirectPlayerControl>(killer).is_some() {
            crate::quests::on_kill_quest_progress(world);
            if world.get::<HostileAi>(entity).is_none() {
                crate::sect_politics::record_monastic_precept_breach(world, killer, "slaying the innocent");
            }
            let demon_slayer = world.get::<Faction>(entity).is_some_and(|f| f.0 == "willow_ford" || f.0 == "mortal_imperial_court");
            crate::tianji_scrolls::on_witnessed_feat(world, 5, demon_slayer);
        }
        cultivation::grant_insight(world, killer, entity);
        crate::social::propagate_harm(world, killer, entity, true);
        grant_rescue_gratitude(world, killer, entity);
        let is_beast_or_guardian = world.get::<Faction>(entity).is_some_and(|f| f.0 == "beasts")
            || world.get::<crate::dungeon::RealmGuardian>(entity).is_some();
        if is_beast_or_guardian || world.get::<crate::nemesis::NemesisMark>(entity).is_some() {
            let victim_name = label(world, entity).0;
            let day = (world.resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
            let (kname, yr, era_name) = {
                let kn = label(world, killer).0;
                let (yr, era) = world
                    .get_resource::<crate::world_sim::WorldState>()
                    .map_or_else(|| (1, "Age of Dawning Meridians".to_string()), |ws| (ws.history.current_year, ws.history.active_era_name().to_string()));
                (kn, yr, era)
            };
            if let Some(wep) = world.get::<Body>(killer).and_then(|b| b.equipped().next())
                && let Some(mut inst) = world.get_mut::<ItemInstance>(wep)
            {
                let h = inst.history.get_or_insert_with(|| crate::world_history::ItemHistory {
                    artifact_title: None,
                    creator: kname.clone(),
                    forged_year: yr,
                    era_name,
                    past_owners: vec![kname.clone()],
                    notable_kills: Vec::new(),
                    provenance_events: Vec::new(),
                });
                h.notable_kills.push(format!("Slew {} (Day {day})", capitalize(&victim_name)));
            }
        }
        if is_beast_or_guardian {
            crate::skills::practice(world, killer, crate::skills::SkillId::OrganButchery, 1);
        }
        if world.get::<crate::dungeon::RealmGuardian>(entity).is_some()
            || world.get::<crate::nemesis::NemesisMark>(entity).is_some()
        {
            crate::persona_stats::grow_persona_stat(
                world,
                killer,
                crate::persona_stats::PersonaAttr::Presence,
                1,
                "slaying a renowned foe",
            );
        }
        if world.get::<Faction>(entity).is_some_and(|f| matches!(f.0.as_str(), "bandits" | "blood_saber_cult" | "heart_demons")) {
            cultivation::add_heart_demon(world, killer, 0, 2);
        }
        if world.get::<CreatureKind>(entity).is_some_and(|k| k.0 == "heart_demon_shadow")
            && let Some(mut cult) = world.get_mut::<Cultivation>(killer)
        {
            let before = cult.heart_demon;
            cult.heart_demon = cult.heart_demon.saturating_sub(20);
            if before > cult.heart_demon {
                push_log_seen(world, &[killer], "Shattering your Heart-Demon Shadow clears your Dao heart (-20 heart demon)!");
            }
            crate::persona_stats::grow_persona_stat(
                world,
                killer,
                crate::persona_stats::PersonaAttr::Willpower,
                1,
                "shattering your Heart-Demon Shadow",
            );
        }
    }
    crate::oaths::record_fallen_elder_ancestor(world, entity);
    if let Some(killer) = killer
        && is_alive(world, killer)
    {
        crate::mortal_empire::on_imperial_casualty(world, killer, entity);
    }
    crate::dungeon::on_creature_death(world, entity, killer);
    let (name, is_player) = label(world, entity);
    let seen = witnessed(world, &[entity]);
    let corpse = if is_player { None } else { crate::organs::should_leave_corpse(world, entity) };
    let mut e = world.entity_mut(entity);
    e.insert((Dead, Intent(None), AutoTravel(None)));
    e.remove::<BlocksMovement>()
        .remove::<HostileAi>()
        .remove::<NeutralAi>()
        .remove::<Meditating>()
        .remove::<crate::explore::AutoExplore>();
    if let Some(c) = corpse {
        e.insert(c);
    }
    crate::gear::drop_boss_unique_or_set_gear(world, entity, killer);
    items::drop_everything(world, entity);
    if is_player {
        crate::continuity::on_player_death(world, entity);
        push_log(world, "You die...");
    } else if seen {
        if let Some(killer) = killer
            && world.get::<Companion>(killer).is_some()
        {
            crate::companions::grant_companion_xp(world, killer, 28);
        }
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
        crate::oaths::nudge_obsession(world, witness, killer, 25, false);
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

/// Shared provocation hook for melee attacks, martial/qi techniques, and thrown weapons.
/// Turns neutral victims hostile, inscribes `Bond::Enemy`, and rallies nearby same-faction guards/witnesses.
pub(crate) fn provoke_on_attack(world: &mut World, attacker: Entity, target: Entity) {
    if attacker == target || !is_alive(world, target) {
        return;
    }
    if crate::sect_trials::is_active_trial_combatant(world, target)
        || crate::sect_trials::is_active_trial_combatant(world, attacker)
    {
        return;
    }
    let (Some(aid), Some(tid)) = (world.get::<StableId>(attacker).copied(), world.get::<StableId>(target).copied()) else {
        return;
    };
    let was_bonded = world.resource::<crate::social::SocialGraph>().get(tid, aid).is_some_and(|r| {
        r.bonds.iter().any(|b| !matches!(b, crate::social::Bond::Enemy | crate::social::Bond::Nemesis | crate::social::Bond::Rival))
    });
    let target_neutral = world.get::<NeutralAi>(target).is_some();
    let target_faction = world.get::<Faction>(target).map(|f| f.0.clone());
    let target_pos = world.get::<GridPos>(target).copied();
    if crate::social::has_memory(world, target) {
        crate::social::remember(world, target, attacker, "attacked me", -25, true);
        let mut graph = world.resource_mut::<crate::social::SocialGraph>();
        if was_bonded {
            graph.break_bond(tid, aid, crate::social::Bond::Friend);
            graph.break_bond(tid, aid, crate::social::Bond::SwornSibling);
        }
        graph.bond(tid, aid, crate::social::Bond::Enemy);
    }
    if target_neutral || was_bonded {
        crate::social::propagate_harm(world, attacker, target, false);
        cultivation::add_heart_demon(world, attacker, 15, -15);
        if target_neutral && world.get::<DirectPlayerControl>(attacker).is_some() && world.get::<HonorDuelist>(target).is_none() {
            crate::duels::breach_honor_duel(world, "striking an outsider during an honor duel");
        }
    }
    if world.get::<NeutralAi>(target).is_some() {
        world
            .entity_mut(target)
            .remove::<NeutralAi>()
            .insert((HostileAi, AuraStance::Unleashed));
        let (t_name, _) = label(world, target);
        let (a_name, _) = label(world, attacker);
        push_log_seen(world, &[target], format!("{} turns on {a_name}!", capitalize(&t_name)));
    }
    // Alert nearby same-faction guards, elders, disciples, and deeply outraged witnesses!
    if target_neutral
        && let (Some(tfac), Some(tpos)) = (target_faction, target_pos)
    {
        let now = world.resource::<GameTime>().ticks;
        let fade = world.resource::<ContentRegistry>().rules.memory_fade_ticks;
        let helpers: Vec<Entity> = world
            .iter_entities()
            .filter(|e| {
                e.id() != attacker
                    && e.id() != target
                    && e.contains::<NeutralAi>()
                    && !e.contains::<Dead>()
                    && e.get::<Faction>().is_some_and(|f| f.0 == tfac)
                    && e.get::<GridPos>().is_some_and(|p| p.chebyshev(tpos) <= 7)
            })
            .filter(|e| {
                let kind_defends = e.get::<CreatureKind>().is_some_and(|k| {
                    let s = k.0.as_str();
                    s.contains("guard") || s.contains("inquisitor") || s.contains("elder") || s.contains("disciple") || s.contains("chief")
                });
                let outraged = e.get::<StableId>().copied().is_some_and(|wsid| {
                    world.resource::<crate::social::SocialGraph>().get(wsid, aid).is_some_and(|r| r.opinion(now, fade) <= -15)
                });
                kind_defends || outraged
            })
            .map(|e| e.id())
            .collect();
        for he in helpers {
            if let Some(hsid) = world.get::<StableId>(he).copied() {
                world.resource_mut::<crate::social::SocialGraph>().bond(hsid, aid, crate::social::Bond::Enemy);
            }
            world
                .entity_mut(he)
                .remove::<NeutralAi>()
                .insert((HostileAi, AuraStance::Unleashed));
        }
    }
}

/// Remove dead non-player creatures without a preserved [`Corpse`].
pub fn despawn_dead(mut commands: Commands, dead: Query<Entity, (With<Dead>, Without<DirectPlayerControl>, Without<Corpse>)>) {
    for entity in &dead {
        commands.entity(entity).despawn();
    }
}
