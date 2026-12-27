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
    mut closed_doors: Local<TileSet>,
    surfaces: Option<Res<crate::surfaces::SurfaceMap>>,
    wd_state: Option<Res<crate::world_depth::WorldDepthState>>,
    ws_res: Option<Res<crate::world_sim::WorldState>>,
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
    if map_changed || closed_doors.dims() != (map.width(), map.height()) {
        *closed_doors = TileSet::for_map(&map);
    } else {
        closed_doors.clear();
    }
    let mut door_hash = 0x9E37_79B9u64;
    for (p, pf) in &furniture_blocks {
        if content.furniture.get(&pf.def_id).is_some_and(|d| {
            d.blocks_sight_when_closed && (d.category != crate::content::FurnitureCategory::Door || pf.closed)
        }) {
            closed_doors.insert(*p);
            door_hash = door_hash.rotate_left(7) ^ (((p.x as u64) << 16) ^ (p.y as u64).wrapping_mul(31));
        }
    }
    if let Some(smap) = surfaces.as_deref() {
        for (p, sc) in &smap.0 {
            if sc.kind == crate::surfaces::SurfaceKind::SteamFog {
                closed_doors.insert(*p);
                door_hash = door_hash.rotate_left(5) ^ (((p.x as u64) << 20) ^ (p.y as u64).wrapping_mul(47));
            }
        }
    }
    let doors_changed = *prev_door_hash != door_hash;
    *prev_door_hash = door_hash;
    let weather_fov_pen = if let (Some(wd), Some(ws)) = (wd_state.as_deref(), ws_res.as_deref()) {
        if !ws.overland_active {
            if let Some(ov) = wd.weather_override {
                ov.fov_penalty()
            } else if wd.province_weather.is_empty() {
                crate::world_depth::WeatherKind::Clear.fov_penalty()
            } else {
                let (wx, wy) = ws.player_overworld_pos();
                let pkey = format!("{:?}", ws.grid.province_at(wx, wy));
                wd.province_weather
                    .get(&pkey)
                    .copied()
                    .unwrap_or(crate::world_depth::WeatherKind::Clear)
                    .fov_penalty()
            }
        } else {
            0
        }
    } else {
        0
    };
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
        visible.union_with(&compute_fov_with(&map, *cpos, 12, |p| closed_doors.contains(p)));
    }
    for (pos, vision, mut viewshed, is_player, is_colonist, dead, cultivation, paths, sched) in &mut seers {
        if dead && !is_player {
            continue;
        }
        let base_r = if night {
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
        let sense_mit = cultivation.and_then(|c| content.realms.get(&c.realm)).map_or(0, |r| r.sense_radius)
            + paths.map_or(0, |p| p.soul_stage as i32 * 2);
        let effective_radius = if weather_fov_pen > 0 && surface && sense_mit < 4 {
            (base_r - weather_fov_pen).max(2)
        } else {
            base_r
        };
        let key = (*pos, effective_radius);
        if map_changed || doors_changed || viewshed.computed_for != Some(key) {
            viewshed.visible = compute_fov_with(&map, *pos, effective_radius, |p| closed_doors.contains(p));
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
    mut occupied: Local<TileSet>,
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

    if occupied.dims() != (map.width(), map.height()) {
        *occupied = TileSet::for_map(&map);
    } else {
        occupied.clear();
    }
    for (e, p, .., pf) in &others {
        if e != actor && !pf.is_some_and(|f| crate::furniture::is_unlocked_closed_door(&content, f)) {
            occupied.insert(*p);
        }
    }
    let path = match world_state.as_deref() {
        Some(ws) if ws.in_overworld_map && !ws.grid.is_empty() => {
            ws.grid.find_road_preferred_path(pos, goal, &map, |p| occupied.contains(p))
        }
        _ => map.find_dry_preferred_path(pos, goal, |p| occupied.contains(p)),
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

/// Hostile AI: delegates to `tactical_ai::decide_hostile_turn` (8 data-driven archetypes,
/// 1-turn windup intents, Weiya fear, giant-boss telegraphs, and elite quirks).
pub fn decide_ai_action(
    world: &mut World,
    mut weiya_cd: Local<std::collections::BTreeMap<(u64, u64), u64>>,
) {
    crate::tactical_ai::decide_hostile_turn(world, &mut weiya_cd);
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
    ascension: Option<Res<crate::ascension_paths::AscensionPathsState>>,
    mut rng: ResMut<SimRng>,
    mut occupied: Local<TileSet>,
    mut ai: Query<(&GridPos, &StableId, Option<&Home>, Option<&NpcSchedule>, Option<&SignatureCompanionMark>, &mut Intent), (With<NeutralAi>, Without<Dead>)>,
    blockers: Query<(Entity, &StableId, &GridPos, Option<&PlacedFurniture>), (With<BlocksMovement>, Without<Dead>)>,
) {
    let Some(actor) = current.0 else { return };
    let Ok((pos, sid, home, sched_opt, sig_mark, mut intent)) = ai.get_mut(actor) else { return };
    if intent.0.is_some() {
        return;
    }
    if tutorial.as_deref().is_some_and(|t| t.active) || sig_mark.is_some() {
        intent.0 = Some(Action::Wait);
        return;
    }
    let pos = *pos;
    let home = home.map_or(pos, |h| h.0);
    let sched = sched_opt.copied();
    let square = map.find(Tile::StairsDown).unwrap_or(home);
    if occupied.dims() != (map.width(), map.height()) {
        *occupied = TileSet::for_map(&map);
    } else {
        occupied.clear();
    }
    for (e, .., p, pf) in &blockers {
        if e != actor && !pf.is_some_and(|f| crate::furniture::is_unlocked_closed_door(&content, f)) {
            occupied.insert(*p);
        }
    }
    let free = |p: GridPos| map.is_walkable(p) && !map.get(p).is_water() && !occupied.contains(p);

    let path_step = |goal: GridPos| -> Option<Action> {
        map.find_dry_preferred_path(pos, goal, |p| p != goal && occupied.contains(p))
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

    let xinmo_impulse = ascension
        .as_deref()
        .filter(|a| a.xinmo.riding_host && a.xinmo.host_sid == Some(sid.0))
        .map(|a| a.xinmo.whisper_impulse);
    if let Some(imp) = xinmo_impulse {
        use crate::ascension_paths::XinmoHostImpulse;
        if imp == XinmoHostImpulse::Observe {
            intent.0 = Some(Action::Wait);
            return;
        }
        let target_opt = match imp {
            XinmoHostImpulse::SeekSolitude => Some(sched.map_or(home, |s| s.bed_pos)),
            XinmoHostImpulse::HoardGreed => Some(sched.map_or(square, |s| s.work_pos)),
            XinmoHostImpulse::ProvokeRival => blockers
                .iter()
                .filter(|(e, osid, _, pf)| *e != actor && osid.0 != sid.0 && pf.is_none())
                .min_by_key(|(_, _, p, _)| p.chebyshev(pos))
                .map(|(_, _, p, _)| *p),
            XinmoHostImpulse::Observe => None,
        };
        if let Some(tg) = target_opt {
            if pos.chebyshev(tg) > 1 {
                intent.0 = Some(path_step(tg).unwrap_or(Action::Wait));
            } else {
                intent.0 = Some(Action::Wait);
            }
            return;
        }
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
    biome: Res<'w, crate::sim::ActiveBiome>,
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
            (Option<&Qi>, Option<&Techniques>, Option<&crate::skills::LearnedSkills>, Option<&Cultivation>),
        ),
        Without<Dead>,
    >,
    occupants: Query<
        (Entity, &GridPos, &Faction, &DisplayName, Has<HostileAi>, Option<&MultiTileFootprint>),
        (With<BlocksMovement>, Without<Dead>, Without<PlacedFurniture>, Without<HarvestableNode>),
    >,
    mut furn_props: Query<(Entity, &GridPos, &DisplayName, &mut PlacedFurniture, &mut Appearance), (Without<Dead>, Without<HarvestableNode>)>,
    mut cages: Query<(Entity, &GridPos, &mut PlacedFormation)>,
    prison_doors: Query<&GridPos, With<PrisonDoor>>,
) {
    let ResolveEnv { current, mut map, content, biome, time, dungeon, world_state, crime, mut med, asc } = env;
    let Some(actor) = current.0 else { return };
    let Ok((pos, sid, faction, mut intent, mut travel, is_player, actor_hostile, is_cursor, mishap, actor_fp, mut combat_status, vault_extra)) = actors.get_mut(actor) else {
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
                        } else if is_player
                            && content
                                .biomes
                                .get(&biome.0)
                                .is_some_and(|b| b.kind == crate::content::BiomeKind::Realm)
                            && pf.basement_id.is_none()
                            && !crate::furniture::is_protected_furniture_id(&pf.def_id)
                            && !content
                                .furniture
                                .get(&pf.def_id)
                                .is_some_and(|d| d.category == crate::content::FurnitureCategory::Trapdoor)
                        {
                            queue.push(SimEvent::SmashProp { actor, target: fe, damage: 24 });
                            travel.0 = None;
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
                    let in_realm = content
                        .biomes
                        .get(&biome.0)
                        .is_some_and(|b| b.kind == crate::content::BiomeKind::Realm);
                    let smashable = pf.basement_id.is_none()
                        && !crate::furniture::is_protected_furniture_id(&pf.def_id)
                        && !content
                            .furniture
                            .get(&pf.def_id)
                            .is_some_and(|d| d.category == crate::content::FurnitureCategory::Trapdoor);
                    if is_player && in_realm && smashable {
                        queue.push(SimEvent::SmashProp { actor, target: fe, damage: 24 });
                        travel.0 = None;
                        outcome.spent = true;
                    } else if is_player {
                        log.push(time.ticks, format!("The {} is in the way (right-click to smash).", fname.0));
                        travel.0 = None;
                    }
                    return;
                }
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
                    if is_player
                        && !is_cursor
                        && actor_fp.width == 1
                        && actor_fp.height == 1
                        && map.in_bounds(to)
                    {
                        let (qi_opt, techs_opt, skills_opt, cult_opt) = vault_extra;
                        let foundation = content.realms.get("foundation_establishment").map_or(3, |r| r.order);
                        let is_foundation = cult_opt
                            .and_then(|c| content.realms.get(&c.realm))
                            .is_some_and(|r| r.order >= foundation);
                        let has_cloud_step = techs_opt.is_some_and(|t| t.0.iter().any(|id| id == "cloud_step"));
                        let qg_lv = skills_opt.map_or(0, |s| s.level(crate::skills::SkillId::QinggongLightness));
                        let can_water_stride = has_cloud_step || qg_lv >= 3 || is_foundation;
                        if can_water_stride && map.get(to) == Tile::LotusPond {
                            queue.push(SimEvent::Moved { entity: actor, from: pos, to });
                            outcome.spent = true;
                            return;
                        }
                        let can_vault = has_cloud_step || qg_lv >= 2 || is_foundation;
                        let allow_wall = qg_lv >= 5 || is_foundation;
                        if can_vault && crate::martial_arts::is_vaultable_tile(&map, to, allow_wall) {
                            let dx = (to.x - pos.x).signum();
                            let dy = (to.y - pos.y).signum();
                            let land = GridPos::new(to.x + dx, to.y + dy);
                            let land_occ = occupants.iter().any(|(e, p, _, _, _, fp)| {
                                e != actor
                                    && fp
                                        .copied()
                                        .unwrap_or(MultiTileFootprint { width: 1, height: 1 })
                                        .covers(*p, land)
                            });
                            let land_furn = furn_props.iter().any(|(_, p, _, pf, _)| {
                                *p == land
                                    && content.furniture.get(&pf.def_id).is_some_and(|d| {
                                        if d.category == crate::content::FurnitureCategory::Door {
                                            pf.closed
                                        } else {
                                            d.blocks_movement
                                        }
                                    })
                            });
                            let unbound_free = asc.as_ref().is_some_and(|a| a.tixiu.unbound_flesh_tier >= 1);
                            let has_qi = unbound_free || qi_opt.is_some_and(|q| q.current >= 2);
                            if map.in_bounds(land) && map.is_walkable(land) && !land_occ && !land_furn && has_qi {
                                queue.push(SimEvent::CloudVault { actor, from: pos, obstacle: to });
                                travel.0 = None;
                                outcome.spent = true;
                                return;
                            }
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
            SimEvent::Moved { entity, from, to } => {
                if let Some(mut pos) = world.get_mut::<GridPos>(entity) {
                    *pos = to;
                }
                crate::martial_arts::on_water_stride_step(world, entity, to);
                crate::surfaces::resolve_ice_sheet_slide(world, entity, from, to);
                crate::heaven_court_depth::on_true_body_step(world, entity, to);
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
            SimEvent::CloudVault { actor, from, obstacle } => {
                if let Some(land) = crate::martial_arts::try_cloud_vault(world, actor, from, obstacle) {
                    crate::martial_arts::on_water_stride_step(world, actor, land);
                    crate::surfaces::resolve_ice_sheet_slide(world, actor, from, land);
                    crate::heaven_court_depth::on_true_body_step(world, actor, land);
                    items::absorb_ground_currency(world, actor, land);
                    crate::weiya::check_player_overlord_pressure(world, actor);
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
            SimEvent::SmashProp { actor, target, damage } => {
                if let Ok((true, _)) = crate::furniture::damage_destructible_furniture(world, actor, target, damage) {
                    invalidate_all_viewsheds(world);
                }
            }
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
    if crate::martial_medicine::trigger_latent_flaw(world, attacker) {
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
    let att_stealth_bonus = world.get::<TacticalState>(attacker).is_some_and(|t| t.stealth_ready);
    if att_stealth_bonus
        && let Some(mut ts) = world.get_mut::<TacticalState>(attacker)
    {
        ts.stealth_ready = false;
        ts.cooldown = ts.cooldown.max(2);
    }
    let att_is_flanker = world
        .get::<CreatureKind>(attacker)
        .and_then(|k| world.resource::<ContentRegistry>().creatures.get(&k.0))
        .is_some_and(|d| d.tactic == crate::content::TacticalArchetype::PackFlanker);
    let flank_bonus = if att_is_flanker
        && let (Some(ap), Some(tp), Some(afac)) = (
            world.get::<GridPos>(attacker).copied(),
            world.get::<GridPos>(target).copied(),
            world.get::<Faction>(attacker).map(|f| f.0.clone()),
        )
    {
        world.iter_entities().any(|er| {
            er.id() != attacker
                && er.id() != target
                && er.get::<Dead>().is_none()
                && er.get::<Faction>().is_some_and(|f| f.0 == afac)
                && er.get::<GridPos>().is_some_and(|op| {
                    op.chebyshev(tp) <= 1
                        && (ap.x - tp.x) * (op.x - tp.x) + (ap.y - tp.y) * (op.y - tp.y) <= 0
                })
        })
    } else {
        false
    };
    let fervor_dmg_pct = (if ride_or_die { 20 } else { 0 })
        + if attacker_low && frenzy_lv > 0 { 15 + frenzy_lv * 5 } else { 0 }
        + if att_stealth_bonus { 45 } else { 0 }
        + if flank_bonus { 25 } else { 0 }
        + bleed_lv * 6;
    let fervor_acc = (if ride_or_die { 10 } else { 0 })
        + weapon_skill_lv * 2
        + if flank_bonus { 15 } else { 0 }
        + if attacker_low && frenzy_lv > 0 { 8 + frenzy_lv * 2 } else { 0 };
    let target_max_hp = world.get::<Health>(target).map_or(20, |h| h.max);
    let aim_penalty = aim.map_or(0, AimTarget::acc_penalty);
    let mut dealt_damage = false;

    let innate_atk_base = if weapons.is_empty() {
        0
    } else {
        cultivation::innate_attack_bonus(world, attacker) as i64
    };
    let innate_atk = if weapons.is_empty() {
        0
    } else {
        innate_atk_base + (innate_atk_base * att_gear.atk_resonance_pct as i64) / 100
    };
    for (strike_idx, (w_entity, w_name, damage, acc_mod, dmg_pct)) in strikes.into_iter().enumerate() {
        let strike_innate_atk = if strike_idx == 0 {
            innate_atk
        } else {
            // Extra off-hand/multi-arm limbs still feel awesome without multiplying innate ATK 4x.
            innate_atk * 40 / 100
        };
        if !is_alive(world, target) {
            break;
        }
        let pierce = w_entity
            .and_then(|we| crate::weiya::weapon_or_item_pierces_weiya(world, we))
            .or_else(|| att_gear.weiya_pierce.then_some(crate::weiya::WeiyaPierceSource::HeavenlyImmortalRelic));
        let att_yin_acc = if crate::continuity::is_yin_chilled(world, attacker) { -10 } else { 0 };
        let att_intox = world
            .get::<crate::persona_stats::PersonaStats>(attacker)
            .map_or(0, |p| p.intoxication);
        let tgt_intox = world
            .get::<crate::persona_stats::PersonaStats>(target)
            .map_or(0, |p| p.intoxication);
        let intox_acc_mod = (if att_intox >= 35 { -5 } else { 0 }) + (if tgt_intox >= 35 { -6 } else { 0 });
        let intox_dmg_pct = if att_intox >= 35 { 10 } else { 0 };
        let sword_heart_pct = if weapon_skill == Some(crate::skills::SkillId::Swordplay)
            && crate::dao_creation::active_custom_method(world, attacker)
                .is_some_and(|m| m.dao_law == crate::dao_creation::ScriptureLaw::SwordHeart)
        {
            10
        } else {
            0
        } + if weapon_skill == Some(crate::skills::SkillId::Swordplay) {
            crate::main_saga::signature_companion_sword_dmg_pct(world, attacker)
        } else {
            0
        };
        let att_weaken_pct = crate::martial_medicine::acupoint_weaken_pct(world, attacker);
        let spirit_pct = crate::chaos::sword_spirit_damage_pct(world, attacker, w_entity);
        let target_yin_pct = if crate::continuity::is_yin_chilled(world, target) { 20 } else { 0 };
        let (title_dmg_pct, _, _, _) = crate::titles_epithets::active_official_title_perk(world, attacker);
        let victim_meridian_broken = world.get::<Body>(target).is_some_and(|b| {
            b.parts.iter().any(|p| p.internal && matches!(p.condition, PartCondition::Damaged | PartCondition::Blocked))
        });
        let meridian_breaker_hit = victim_meridian_broken
            && crate::cultivation::has_keystone(world, attacker, crate::cultivation::BuildKeystone::MeridianBreaker);
        let att_tactic = world
            .get::<CreatureKind>(attacker)
            .and_then(|k| world.resource::<ContentRegistry>().creatures.get(&k.0))
            .map(|d| d.tactic);
        let victim_cc = world
            .get::<CombatStatus>(target)
            .is_some_and(|cs| cs.stunned_turns > 0 || cs.rooted_turns > 0);
        let punish_pct = if victim_cc
            && matches!(
                att_tactic,
                Some(crate::content::TacticalArchetype::Ambusher | crate::content::TacticalArchetype::PackFlanker)
            )
        {
            30
        } else {
            0
        };
        let att_stance = crate::martial_arts::active_stance(world, attacker);
        let def_stance = crate::martial_arts::active_stance(world, target);
        let still_charges = if att_stance == crate::martial_arts::MartialStance::Still {
            crate::martial_arts::still_draw_charges(world, attacker)
        } else {
            0
        };
        let swift_mom = if att_stance == crate::martial_arts::MartialStance::Swift {
            crate::martial_arts::swift_momentum_turns(world, attacker)
        } else {
            0
        };
        let intent_kind = crate::martial_arts::intent_kind_from_skill(weapon_skill);
        let intent_tier = crate::martial_arts::weapon_intent_tier(world, attacker, intent_kind);
        let stance_acc_mod = match att_stance {
            crate::martial_arts::MartialStance::Fierce => -8,
            crate::martial_arts::MartialStance::Swift => 8,
            crate::martial_arts::MartialStance::Still => still_charges as i32 * 10,
            crate::martial_arts::MartialStance::Yielding => 0,
        } + intent_tier as i32 * 3
            - if def_stance == crate::martial_arts::MartialStance::Yielding { 10 } else { 0 };
        let stance_dmg_pct = match att_stance {
            crate::martial_arts::MartialStance::Fierce => 15,
            crate::martial_arts::MartialStance::Yielding => -10,
            crate::martial_arts::MartialStance::Swift => if swift_mom > 0 { 15 } else { 0 },
            crate::martial_arts::MartialStance::Still => still_charges as i32 * 20,
        } + intent_tier as i32 * 8;
        let stance_crit_bonus = if att_stance == crate::martial_arts::MartialStance::Swift { 10 } else { 0 };
        let teahouse_dmg = crate::teahouse::active_drink_melee_bonus(world, attacker) as i64;
        let rev_burst_pct = crate::manuals::mode_combat_burst_pct(world, attacker);
        let effective_acc = (combat.accuracy as i32 + acc_mod + aim_penalty + fervor_acc + att_yin_acc + intox_acc_mod + stance_acc_mod - evasion_lv as i32 * 2).clamp(5, 100) as u32;
        let (hit, is_crit, pre_armor, post_armor, heavy_trauma) = {
            let mut rng = world.resource_mut::<SimRng>();
            let hit = rng.chance(effective_acc);
            let crit_chance = (att_gear.crit_chance + stance_crit_bonus).clamp(0, 95) as u32;
            let crit = hit && crit_chance > 0 && rng.chance(crit_chance);
            let roll = rng.range_inclusive(damage.min, damage.max) as i64
                + strike_innate_atk
                + body_strike as i64
                + (weapon_skill_lv / 2) as i64
                + species_dmg as i64
                + war_dmg as i64
                + path_dmg as i64
                + fabao_dmg as i64
                + teahouse_dmg;
            let eff_dmg_pct = (dmg_pct as i32
                + demonic_pct
                + fervor_dmg_pct
                + att_weaken_pct
                + sword_heart_pct
                + spirit_pct
                + target_yin_pct
                + intox_dmg_pct
                + title_dmg_pct
                + punish_pct
                + stance_dmg_pct
                + rev_burst_pct
                + if meridian_breaker_hit { 30 } else { 0 })
            .max(10) as i64;
            let base_scaled = if eff_dmg_pct == 100 { roll } else { (roll * eff_dmg_pct + 50) / 100 };
            let scaled = if crit { base_scaled * 150 / 100 } else { base_scaled };
            let amount = (scaled - armor as i64).clamp(0, i32::MAX as i64) as i32;
            let heavy = hit && (amount as i64) >= ((target_max_hp as i64) * 35 / 100).max(6) && rng.chance(25);
            (hit, crit, scaled.clamp(0, i32::MAX as i64) as i32, amount, heavy)
        };
        if hit && still_charges > 0
            && let Some(mut mc) = world.get_mut::<crate::martial_arts::MartialChoreography>(attacker)
        {
            mc.still_draw_charges = 0;
        }
        if hit && post_armor > 0 {
            crate::manuals::on_reversed_hit(world, attacker);
        }
        let amount = if hit && (post_armor > 0 || pre_armor > 0) {
            crate::weiya::resolve_combat_weiya(world, attacker, target, post_armor, pre_armor, pierce).0
        } else {
            post_armor
        };
        let amount = if hit && amount > 0 && def_stance == crate::martial_arts::MartialStance::Still {
            let reduced = ((amount as i64) * 82 / 100).max(1) as i32;
            if let Some(mut mc) = world.get_mut::<crate::martial_arts::MartialChoreography>(target) {
                mc.still_draw_charges = (mc.still_draw_charges + 1).min(3);
            } else {
                world.entity_mut(target).insert(crate::martial_arts::MartialChoreography {
                    stance: crate::martial_arts::MartialStance::Still,
                    still_draw_charges: 1,
                    ..Default::default()
                });
            }
            reduced
        } else {
            amount
        };
        let target_bell_turns = crate::ascension_paths::active_vajra_bell_turns(world, target);
        let amount = if hit && amount > 0 && target_bell_turns > 0 {
            let t_unbound = crate::ascension_paths::unbound_flesh_tier_of(world, target);
            let red = if t_unbound >= 1 { 50 + (t_unbound as i32 * 5).min(20) } else { 35 };
            ((amount as i64) * (100 - red as i64) / 100).max(1) as i32
        } else {
            amount
        };
        let target_braced = world.get::<TacticalState>(target).is_some_and(|t| t.braced_turns > 0);
        let guard_breaker = aim.is_some()
            || att_gear.armor_rend_pct > 0
            || pierce_lv > 0
            || heavy_lv >= 3
            || att_stance == crate::martial_arts::MartialStance::Fierce
            || crate::ascension_paths::unbound_flesh_tier_of(world, attacker) > 0;
        let mut braced_reflect: Option<i32> = None;
        let mut broke_brace = false;
        let amount = if hit && amount > 0 && target_braced {
            if guard_breaker {
                broke_brace = true;
                if let Some(mut ts) = world.get_mut::<TacticalState>(target) {
                    ts.braced_turns = 0;
                    if ts.intent == Some(EnemyIntentKind::Brace) {
                        ts.intent = None;
                    }
                }
                crate::surfaces::apply_stun(world, target, 1);
                if let Some(tp) = world.get::<GridPos>(target).copied() {
                    world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(tp, "GUARD BREAK!", "smash");
                    crate::martial_arts::emit_ink_slash_finisher(world, tp, "BREAK", 28);
                }
                push_log_seen(world, &[attacker, target], format!("{} shatters {}'s Iron Brace, leaving them stunned!", capitalize(&a_name), t_name));
                amount
            } else {
                let refl = ((pre_armor.max(amount) * 35) / 100).max(2);
                braced_reflect = Some(refl);
                if let Some(tp) = world.get::<GridPos>(target).copied() {
                    world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(tp, "BRACED!", "status");
                }
                (amount / 2).max(1)
            }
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
            if def_stance == crate::martial_arts::MartialStance::Yielding
                && attacker != target
                && world.resource_mut::<SimRng>().chance(30)
            {
                let riposte = (world.get::<Combat>(target).map_or(4, |c| (c.damage.min + c.damage.max) / 2)).max(3);
                world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: attacker, source: Some(target), amount: riposte });
                if let Some(ap) = world.get::<GridPos>(attacker).copied() {
                    world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(ap, "YIELDING RIPOSTE!", "callout");
                }
                push_log_seen(world, &[attacker, target], format!("{} turns the miss aside in a Yielding Riposte for {riposte} damage!", capitalize(&t_name)));
                crate::martial_arts::gain_weapon_intent(world, target, crate::martial_arts::WeaponIntentKind::Fist, 2, "turning aside a blow");
            }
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
            if let (Some(apos), Some(tpos)) = (world.get::<GridPos>(attacker).copied(), world.get::<GridPos>(target).copied()) {
                let actor_sid = world.get::<StableId>(attacker).map_or(0, |s| s.0);
                let mut q = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
                q.push_vfx(crate::scene_popups::VfxEvent::Lunge {
                    actor_sid, from_x: apos.x, from_y: apos.y, to_x: tpos.x, to_y: tpos.y, color_slot: if is_crit { 29 } else { 31 },
                });
                q.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                    cx: tpos.x, cy: tpos.y, cells: vec![(tpos.x, tpos.y)], motif: if is_crit { "sword_crescent" } else { "blood_slash" }.to_string(), color_slot: if is_crit { 29 } else { 26 }, shockwave: is_crit,
                });
                if is_crit {
                    q.push_vfx(crate::scene_popups::VfxEvent::CameraPulse { shake_px: 4, duration_ms: 140, flash_slot: 29 });
                    q.push_floating(tpos, "CRIT!", "crit");
                }
            }
            if let Some(tpos) = world.get::<GridPos>(target).copied() {
                let target_hp_now = world.get::<Health>(target).map_or(0, |h| h.current);
                if still_charges >= 3 {
                    world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(tpos, "ONE-STROKE DRAW!", "crit");
                    crate::martial_arts::emit_ink_slash_finisher(world, tpos, "SEVER", 29);
                } else if is_crit && amount >= target_hp_now {
                    crate::martial_arts::emit_ink_slash_finisher(world, tpos, "SEVER", 26);
                }
            }
            let intent_xp = if broke_brace { 5 } else if is_crit { 4 } else { 2 };
            crate::martial_arts::gain_weapon_intent(world, attacker, intent_kind, intent_xp, "sharpening martial intent in combat");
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
            if punish_pct > 0 && let Some(tp) = world.get::<GridPos>(target).copied() {
                world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(tp, "PUNISH!", "crit");
            }
            if meridian_breaker_hit {
                if let Some(mut vq) = world.get_mut::<Qi>(target) {
                    vq.current = vq.current.saturating_sub(3);
                }
                if let Some(tp) = world.get::<GridPos>(target).copied() {
                    world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(tp, "MERIDIAN BREAK!", "qi");
                }
            }
            if crate::cultivation::has_keystone(world, attacker, crate::cultivation::BuildKeystone::GuSwarmHost) {
                let gu_rank = world
                    .get_resource::<crate::natal_alchemy::NatalAlchemyState>()
                    .map_or(0, |na| na.gu_rank as i32);
                let venom = 4 + gu_rank * 2;
                world.resource_mut::<EventQueue>().push(SimEvent::Damage { target, source: Some(attacker), amount: venom });
                if let Some(tp) = world.get::<GridPos>(target).copied()
                    && world.resource::<crate::surfaces::SurfaceMap>().get(tp).is_some_and(|c| c.kind == crate::surfaces::SurfaceKind::PoisonMist)
                    && let Some(mut h) = world.get_mut::<Health>(attacker)
                {
                    h.current = (h.current + 2).min(h.max);
                }
            }
            if attacker != target
                && is_alive(world, target)
                && crate::cultivation::has_keystone(world, target, crate::cultivation::BuildKeystone::SwordIntentCounter)
                && world.resource_mut::<SimRng>().chance(35)
            {
                let riposte = (amount * 40 / 100).max(2);
                world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: attacker, source: Some(target), amount: riposte });
                if let Some(ap) = world.get::<GridPos>(attacker).copied() {
                    world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(ap, "SWORD RIPOSTE!", "callout");
                }
                push_log_seen(world, &[attacker, target], format!("{}'s Sword-Intent flashes back in a {riposte}-damage riposte!", capitalize(&t_name)));
            }
            if a_is_player && is_alive(world, target) {
                let now_t = world.resource::<GameTime>().ticks;
                let psid = world.get::<StableId>(attacker).copied();
                let tpos_opt = world.get::<GridPos>(target).copied();
                if let (Some(psid), Some(tpos)) = (psid, tpos_opt) {
                    let helper = world.iter_entities().find_map(|er| {
                        let c = er.get::<Companion>()?;
                        if c.leader != psid.0 || er.get::<Dead>().is_some() {
                            return None;
                        }
                        let gp = er.get::<GridPos>().copied()?;
                        if gp.chebyshev(tpos) > 1 {
                            return None;
                        }
                        let cd = er.get::<crate::companions::CompanionOrder>().map_or(0, |o| o.assist_cooldown_tick);
                        if now_t < cd {
                            return None;
                        }
                        let csid = er.get::<StableId>().copied()?;
                        let avg = er.get::<Combat>().map_or(6, |cb| ((cb.damage.min + cb.damage.max) / 2).max(4));
                        let cname = er.get::<DisplayName>().map_or_else(|| "Companion".to_string(), |d| d.0.clone());
                        Some((er.id(), csid, avg, cname))
                    });
                    if let Some((ce, csid, avg, cname)) = helper {
                        let bonded = world.resource::<crate::social::SocialGraph>().get(psid, csid).is_some_and(|r| {
                            r.bonds.contains(&crate::social::Bond::Spouse) || r.bonds.contains(&crate::social::Bond::SwornSibling)
                        });
                        if bonded || world.resource_mut::<SimRng>().chance(40) {
                            let bonus = (avg / 2).max(3);
                            world.resource_mut::<EventQueue>().push(SimEvent::Damage { target, source: Some(ce), amount: bonus });
                            if let Some(mut ord) = world.get_mut::<crate::companions::CompanionOrder>(ce) {
                                ord.assist_cooldown_tick = now_t + 50;
                            } else {
                                world.entity_mut(ce).insert(crate::companions::CompanionOrder { assist_cooldown_tick: now_t + 50, ..Default::default() });
                            }
                            world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(tpos, "BOND COMBO!", "callout");
                            push_log_seen(world, &[attacker, target], format!("{cname} follows up with a synchronized Bond Combo for +{bonus} damage!"));
                        }
                    }
                }
            }
            if att_stealth_bonus && let Some(tp) = world.get::<GridPos>(target).copied() {
                world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(tp, "AMBUSH!", "crit");
                push_log_seen(world, &[attacker, target], format!("{} strikes from cover for a devastating ambush (+45%)!", capitalize(&a_name)));
            }
            if flank_bonus && let Some(tp) = world.get::<GridPos>(target).copied() {
                world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(tp, "FLANK!", "pierce");
                push_log_seen(world, &[attacker, target], format!("{} catches {t_name} in a flanking pincer (+25%)!", capitalize(&a_name)));
            }
            if let Some(refl) = braced_reflect
                && is_alive(world, attacker)
            {
                world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: attacker, source: Some(target), amount: refl });
                push_log_seen(world, &[attacker, target], format!("{}'s Iron Brace rebounds {refl} damage back onto {attacker_text}!", capitalize(&t_name)));
            }
            if world.get::<TacticalState>(target).is_some_and(|t| t.quirk == Some(EliteQuirk::LightningRetaliating))
                && is_alive(world, attacker)
            {
                let shock = (amount / 4).max(3);
                world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: attacker, source: Some(target), amount: shock });
                if world.resource_mut::<SimRng>().chance(30) {
                    crate::surfaces::apply_stun(world, attacker, 1);
                }
                if let Some(ap) = world.get::<GridPos>(attacker).copied() {
                    world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(ap, "THUNDER COUNTER!", "qi");
                }
                push_log_seen(world, &[attacker, target], format!("{}'s Lightning-Retaliating ward shocks {attacker_text} for {shock} damage!", capitalize(&t_name)));
            }
            crate::gear::trigger_combat_gear_procs(world, attacker, target, amount, &att_gear, &def_gear);
            crate::species::apply_blade_inscription_procs(world, attacker, target, amount);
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
                let target_is_1x1 = world
                    .get::<MultiTileFootprint>(target)
                    .is_none_or(|f| f.width == 1 && f.height == 1);
                let do_kb = ((amount as i64) >= ((target_max_hp as i64) * 45 / 100).max(10) && body_strike >= 2)
                    || (heavy_lv >= 1 && world.resource_mut::<SimRng>().chance(heavy_lv as u32 * 4))
                    || (att_unbound >= 1 && world.resource_mut::<SimRng>().chance(50))
                    || (att_stance == crate::martial_arts::MartialStance::Fierce && target_is_1x1);
                if do_kb {
                    knockback_entity(world, attacker, target, amount + body_strike + heavy_lv as i32, att_stance == crate::martial_arts::MartialStance::Fierce);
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

/// Push `target` 1 tile away from `attacker`, smashing through destructible interior walls or doors,
/// splashing/sweeping across water/rapids, and igniting flammable bamboo or alcohol spills.
pub fn knockback_entity(world: &mut World, attacker: Entity, target: Entity, force: i32, forced_slam: bool) {
    if !is_alive(world, target) {
        return;
    }
    let (Some(apos), Some(tpos)) = (world.get::<GridPos>(attacker).copied(), world.get::<GridPos>(target).copied()) else {
        return;
    };
    let Some(dir) = Direction::toward(apos, tpos) else { return };
    let dest = tpos.step(dir);
    let occupied_e: Option<Entity> = {
        let mut q = world.query_filtered::<(Entity, &GridPos), (With<BlocksMovement>, Without<Dead>)>();
        q.iter(world).find(|(e, p)| *e != target && **p == dest).map(|(e, _)| e)
    };
    let (w, h, tile) = {
        let map = world.resource::<TileMap>();
        if !map.in_bounds(dest) {
            return;
        }
        (map.width(), map.height(), map.get(dest))
    };
    let (t_name, _) = label(world, target);

    // 1. Smash through interactive dungeon set-pieces or closed doors.
    if let Some(oe) = occupied_e
        && world.get::<PlacedFurniture>(oe).is_some_and(|pf| crate::tactical_realms::is_dungeon_setpiece_def(&pf.def_id))
    {
        let _ = crate::tactical_realms::trigger_dungeon_setpiece(world, attacker, oe, None);
        let slam_wall_ks = crate::cultivation::has_keystone(world, attacker, crate::cultivation::BuildKeystone::RootlessWallSlam);
        let earth_res = matches!(crate::dongfu::dongfu_elemental_resonance(world, attacker), Some((crate::content::Element::Earth, _)));
        let mut wall_dmg = 4;
        if earth_res {
            wall_dmg = (wall_dmg * 120 + 50) / 100;
        }
        if slam_wall_ks {
            wall_dmg = (wall_dmg * 150 + 50) / 100;
            crate::surfaces::apply_stun(world, target, 1);
        }
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target, source: Some(attacker), amount: wall_dmg });
        push_log_seen(world, &[attacker, target], format!("{} is hurled straight into the dungeon fixture (+4 impact damage)!", capitalize(&t_name)));
        return;
    }
    if let Some(oe) = occupied_e
        && world.get::<PlacedFurniture>(oe).is_some_and(|pf| {
            pf.closed
                && world
                    .resource::<ContentRegistry>()
                    .furniture
                    .get(&pf.def_id)
                    .is_some_and(|d| d.category == crate::content::FurnitureCategory::Door)
        })
    {
        if let Some(mut pf) = world.get_mut::<PlacedFurniture>(oe) {
            pf.closed = false;
            pf.hp = (pf.hp - 15).max(0);
        }
        if let Some(mut app) = world.get_mut::<Appearance>(oe) {
            app.sprite = Some("furn_door_open".to_string());
        }
        world.entity_mut(oe).remove::<BlocksMovement>();
        if let Some(mut p) = world.get_mut::<GridPos>(target) {
            *p = dest;
        }
        let slam_wall_ks = crate::cultivation::has_keystone(world, attacker, crate::cultivation::BuildKeystone::RootlessWallSlam);
        let earth_res = matches!(crate::dongfu::dongfu_elemental_resonance(world, attacker), Some((crate::content::Element::Earth, _)));
        let mut door_dmg = 3;
        if earth_res {
            door_dmg = (door_dmg * 120 + 50) / 100;
        }
        if slam_wall_ks {
            door_dmg = (door_dmg * 150 + 50) / 100;
        }
        let door_stun = if slam_wall_ks { 2 } else { 1 };
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target, source: Some(attacker), amount: door_dmg });
        match world.get_mut::<CombatStatus>(target) {
            Some(mut cs) => cs.stunned_turns = cs.stunned_turns.max(door_stun),
            None => {
                world.entity_mut(target).insert(CombatStatus { stunned_turns: door_stun, rooted_turns: 0 });
            }
        }
        invalidate_all_viewsheds(world);
        let target_sid = world.get::<StableId>(target).map_or(0, |s| s.0);
        {
            let mut q = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
            q.push_vfx(crate::scene_popups::VfxEvent::Slide {
                entity_sid: target_sid, from_x: tpos.x, from_y: tpos.y, to_x: dest.x, to_y: dest.y, impact: "door".to_string(),
            });
            q.push_vfx(crate::scene_popups::VfxEvent::CameraPulse { shake_px: 4, duration_ms: 140, flash_slot: 28 });
            q.push_floating(dest, "DOOR SMASH!", "smash");
        }
        crate::skills::practice(world, attacker, crate::skills::SkillId::HeavyImpact, 2);
        push_log_seen(world, &[attacker, target], format!("{} slams straight through a closed door in a burst of splinters!", capitalize(&t_name)));
        return;
    }

    let occupied = occupied_e.is_some();
    if tile.is_walkable() && !occupied {
        if let Some(mut p) = world.get_mut::<GridPos>(target) {
            *p = dest;
        }
        crate::skills::practice(world, attacker, crate::skills::SkillId::HeavyImpact, 1);

        // 2. Water / SwiftRiver splash, bridge plunge hazards, and downstream sweep.
        let src_tile = world.resource::<TileMap>().get(tpos);
        let dest_surf = world.get_resource::<crate::surfaces::SurfaceMap>().and_then(|sm| sm.0.get(&dest).map(|c| c.kind));
        if src_tile == Tile::Bridge
            && (matches!(tile, Tile::SwiftRiver | Tile::CanalWater)
                || matches!(dest_surf, Some(crate::surfaces::SurfaceKind::MagmaPool | crate::surfaces::SurfaceKind::FrostVent)))
        {
            let plunge_dmg = if dest_surf == Some(crate::surfaces::SurfaceKind::MagmaPool) { 16 } else { 12 };
            world.resource_mut::<EventQueue>().push(SimEvent::Damage { target, source: Some(attacker), amount: plunge_dmg });
            crate::surfaces::apply_stun(world, target, 2);
            world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(dest, "PLUNGED!", "smash");
            push_log_seen(world, &[attacker, target], format!("{} is knocked off the narrow bridge into perilous depths (-{plunge_dmg} HP, stunned 2t)!", capitalize(&t_name)));
            return;
        }
        if matches!(tile, Tile::CanalWater | Tile::SwiftRiver | Tile::LotusPond) {
            crate::surfaces::place_surface(world, dest, crate::surfaces::SurfaceKind::Water, Some(6));
            let target_sid = world.get::<StableId>(target).map_or(0, |s| s.0);
            let mut end_pos = dest;
            if tile == Tile::SwiftRiver {
                let sweep = dest.step(Direction::E);
                if world.resource::<TileMap>().in_bounds(sweep) && world.resource::<TileMap>().get(sweep).is_walkable() {
                    if let Some(mut p) = world.get_mut::<GridPos>(target) {
                        *p = sweep;
                        end_pos = sweep;
                    }
                    let mut q = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
                    q.push_vfx(crate::scene_popups::VfxEvent::Slide {
                        entity_sid: target_sid, from_x: tpos.x, from_y: tpos.y, to_x: end_pos.x, to_y: end_pos.y, impact: "water".to_string(),
                    });
                    q.push_floating(end_pos, "SWEPT!", "status");
                    push_log_seen(world, &[attacker, target], format!("{} splashes into the rapids and is swept downstream!", capitalize(&t_name)));
                    return;
                }
            }
            let mut q = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
            q.push_vfx(crate::scene_popups::VfxEvent::Slide {
                entity_sid: target_sid, from_x: tpos.x, from_y: tpos.y, to_x: end_pos.x, to_y: end_pos.y, impact: "water".to_string(),
            });
            q.push_floating(end_pos, "SPLASH!", "status");
            push_log_seen(world, &[attacker, target], format!("{} splashes heavily into the water!", capitalize(&t_name)));
            return;
        }

        // 3. Fire / AlcoholSpill / MagmaPool ignition combo.
        let surface_kind = world.get_resource::<crate::surfaces::SurfaceMap>().and_then(|sm| sm.0.get(&dest).map(|c| c.kind));
        if matches!(
            surface_kind,
            Some(crate::surfaces::SurfaceKind::Fire | crate::surfaces::SurfaceKind::AlcoholSpill | crate::surfaces::SurfaceKind::MagmaPool)
        ) {
            crate::surfaces::place_surface(world, dest, crate::surfaces::SurfaceKind::Fire, Some(6));
            let target_sid = world.get::<StableId>(target).map_or(0, |s| s.0);
            let mut q = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
            q.push_vfx(crate::scene_popups::VfxEvent::Slide {
                entity_sid: target_sid, from_x: tpos.x, from_y: tpos.y, to_x: dest.x, to_y: dest.y, impact: "fire".to_string(),
            });
            q.push_floating(dest, "IGNITED!", "smash");
            world.resource_mut::<EventQueue>().push(SimEvent::Damage { target, source: Some(attacker), amount: 3 });
            push_log_seen(world, &[attacker, target], format!("{} skids into blazing flames (+3 fire damage)!", capitalize(&t_name)));
            return;
        }

        push_log_seen(world, &[attacker, target], format!("The force knocks {} backward!", t_name));
    } else if world.resource::<TileMap>().get(tpos) == Tile::Bridge && matches!(tile, Tile::CliffEdge | Tile::LotusPond) {
        let plunge_dmg = if tile == Tile::CliffEdge { 16 } else { 12 };
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target, source: Some(attacker), amount: plunge_dmg });
        crate::surfaces::apply_stun(world, target, 2);
        world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(dest, "PLUNGED!", "smash");
        push_log_seen(world, &[attacker, target], format!("{} is hurled against the bridge rail above perilous depths (-{plunge_dmg} HP, stunned 2t)!", capitalize(&t_name)));
    } else if tile == Tile::BambooGrove && (forced_slam || force >= 8) {
        // Knocking someone into a bamboo grove ignites the dry stalks in a brushfire burst.
        crate::surfaces::place_surface(world, tpos, crate::surfaces::SurfaceKind::Fire, Some(5));
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target, source: Some(attacker), amount: 3 });
        push_log_seen(world, &[attacker, target], format!("{} crashes into the dry bamboo grove, sparking a sudden blaze (+3 fire damage)!", capitalize(&t_name)));
    } else if tile == Tile::Wall && dest.x > 0 && dest.y > 0 && dest.x + 1 < w && dest.y + 1 < h && (forced_slam || force >= 10) {
        world.resource_mut::<TileMap>().set(dest, Tile::Floor);
        if let Some(mut p) = world.get_mut::<GridPos>(target) {
            *p = dest;
        }
        let slam_wall_ks = crate::cultivation::has_keystone(world, attacker, crate::cultivation::BuildKeystone::RootlessWallSlam);
        let earth_res = matches!(crate::dongfu::dongfu_elemental_resonance(world, attacker), Some((crate::content::Element::Earth, _)));
        let mut wall_dmg = 4;
        if earth_res {
            wall_dmg = (wall_dmg * 120 + 50) / 100;
        }
        if slam_wall_ks {
            wall_dmg = (wall_dmg * 150 + 50) / 100;
            crate::surfaces::apply_stun(world, target, 1);
        }
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target, source: Some(attacker), amount: wall_dmg });
        let target_sid = world.get::<StableId>(target).map_or(0, |s| s.0);
        {
            let mut q = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
            q.push_vfx(crate::scene_popups::VfxEvent::Slide {
                entity_sid: target_sid, from_x: tpos.x, from_y: tpos.y, to_x: dest.x, to_y: dest.y, impact: "wall".to_string(),
            });
            q.push_vfx(crate::scene_popups::VfxEvent::CameraPulse { shake_px: 5, duration_ms: 160, flash_slot: 14 });
            q.push_floating(dest, "WALL SMASH!", "smash");
        }
        crate::skills::practice(world, attacker, crate::skills::SkillId::HeavyImpact, 2);
        push_log_seen(
            world,
            &[attacker, target],
            format!("{} crashes straight through the wall in a shower of splinters and dust!", capitalize(&t_name)),
        );
    }
}

/// Push lethal-capable damage through the canonical `SimEvent::Damage` bus so Faith Shield,
/// honor-duel yields, revives, Nemesis tracking, and death/loot always fire (zero 0-HP zombies).
pub fn deal_systemic_damage(world: &mut World, target: Entity, source: Option<Entity>, amount: i32) {
    let dmg = amount.max(1);
    world.resource_mut::<EventQueue>().push(SimEvent::Damage {
        target,
        source,
        amount: dmg,
    });
    process_events(world);
}

pub(crate) fn handle_damage(world: &mut World, target: Entity, source: Option<Entity>, amount: i32) {
    if !is_alive(world, target) || crate::nemesis::player_is_captive(world, target) {
        return;
    }
    let mut amount = crate::heaven_court_depth::absorb_faith_shield(world, target, amount);
    if amount > 0 && world.get::<DirectPlayerControl>(target).is_some() {
        let p_max = world.get::<Health>(target).map_or(20, |h| h.max.max(1));
        if amount >= (p_max * 20 / 100).max(5)
            && let (Some(psid), Some(ppos)) = (world.get::<StableId>(target).copied(), world.get::<GridPos>(target).copied())
        {
            let now_t = world.resource::<GameTime>().ticks;
            let guard_opt = world.iter_entities().find_map(|er| {
                let c = er.get::<Companion>()?;
                if c.leader != psid.0 || er.get::<Dead>().is_some() {
                    return None;
                }
                let gp = er.get::<GridPos>().copied()?;
                if gp.chebyshev(ppos) > 2 {
                    return None;
                }
                let chp = er.get::<Health>()?;
                if chp.current * 100 < chp.max.max(1) * 40 {
                    return None;
                }
                let cd = er.get::<crate::companions::CompanionOrder>().map_or(0, |o| o.assist_cooldown_tick);
                if now_t < cd {
                    return None;
                }
                let cname = er.get::<DisplayName>().map_or_else(|| "Companion".to_string(), |d| d.0.clone());
                Some((er.id(), gp, cname))
            });
            if let Some((ge, gpos, gname)) = guard_opt {
                let intercepted = (amount * 35 / 100).max(1);
                amount -= intercepted;
                let guard_taken = (intercepted / 2).max(1);
                if let Some(mut gh) = world.get_mut::<Health>(ge) {
                    gh.current = (gh.current - guard_taken).max(1);
                }
                if let Some(mut ord) = world.get_mut::<crate::companions::CompanionOrder>(ge) {
                    ord.assist_cooldown_tick = now_t + 60;
                } else {
                    world.entity_mut(ge).insert(crate::companions::CompanionOrder { assist_cooldown_tick: now_t + 60, ..Default::default() });
                }
                world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(gpos, "GUARD INTERCEPT!", "status");
                push_log_seen(world, &[target], format!("{gname} steps in to intercept {intercepted} damage for you (-{guard_taken} HP)!"));
            }
        }
    }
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
        if world.get::<DisguisedOldMonster>(target).is_some_and(|dm| !dm.unveiled) {
            let _ = crate::chaos::unveil_old_monster(world, src, target, false);
        }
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
            && !crate::species::try_seed_clone_death_revive(world, target)
            && !crate::possession::try_ring_bailout(world, target)
        {
            world.resource_mut::<EventQueue>().push(SimEvent::Died { entity: target, killer: source });
        }
    } else if amount > 0 {
        // Interrupt Self-Preserver healing windup on hit.
        if world.get::<TacticalState>(target).is_some_and(|t| t.intent == Some(EnemyIntentKind::Heal))
            && let Some(mut ts) = world.get_mut::<TacticalState>(target)
        {
            ts.intent = None;
            ts.cooldown = ts.cooldown.max(2);
            let tpos_opt = world.get::<GridPos>(target).copied();
            if let Some(tp) = tpos_opt {
                world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(tp, "INTERRUPTED!", "callout");
            }
            let tname = label(world, target).0;
            push_log_seen(world, &[target], format!("{}'s healing elixir is knocked loose and interrupted!", capitalize(&tname)));
        }
        // Elite Quirk: Mirror-Splitting spawns one fragile mirror clone at <= 50% HP.
        if hp_after * 2 <= hp_max
            && world.get::<TacticalState>(target).is_some_and(|t| t.quirk == Some(EliteQuirk::MirrorSplitting) && !t.quirk_triggered)
        {
            spawn_mirror_split_clone(world, target);
        }
        // Pillar 3: Boss Phase-2 transition at <= 50% HP for Realm Guardians, 2x2 bosses, or Core+ Nemeses.
        if hp_after * 2 <= hp_max && world.get::<TacticalState>(target).is_none_or(|t| !t.boss_phase2) {
            let is_guardian = world.get::<crate::dungeon::RealmGuardian>(target).is_some();
            let is_giant = world.get::<MultiTileFootprint>(target).is_some_and(|f| f.width >= 2 || f.height >= 2);
            let is_high_nemesis = world.get::<crate::nemesis::NemesisMark>(target).is_some()
                && world.get::<Cultivation>(target).is_some_and(|c| {
                    world.resource::<ContentRegistry>().realms.get(&c.realm).is_some_and(|r| r.order >= 4)
                });
            if is_guardian || is_giant || is_high_nemesis {
                crate::tactical_ai::trigger_boss_phase2(world, target);
            }
        }
        crate::crucible_soul_depth::on_yin_soul_anchor_or_decoy_hit(world, target, source, amount);
        crate::tianji_scrolls::on_wearer_heavy_hit(world, target, amount, hp_max);
        crate::nemesis::try_flee(world, target, source, hp_before, hp_after, hp_max);
    }
}

fn spawn_mirror_split_clone(world: &mut World, original: Entity) {
    if let Some(mut ts) = world.get_mut::<TacticalState>(original) {
        ts.quirk_triggered = true;
    }
    let Some(pos) = world.get::<GridPos>(original).copied() else { return };
    let orig_name = world.get::<DisplayName>(original).map_or_else(|| "Phantom".to_string(), |d| d.0.clone());
    let kind = world.get::<CreatureKind>(original).map(|k| k.0.clone()).unwrap_or_default();
    let app = world.get::<Appearance>(original).cloned();
    let fac = world.get::<Faction>(original).map(|f| f.0.clone()).unwrap_or_else(|| "monsters".to_string());
    let hp_max = world.get::<Health>(original).map_or(20, |h| (h.max * 30 / 100).max(8));
    let combat = world.get::<Combat>(original).copied().unwrap_or(Combat { damage: crate::content::IntRange { min: 2, max: 4 }, accuracy: 70, armor: 0 });
    let energy = world.get::<Energy>(original).copied().unwrap_or(Energy { current: 0, speed: 100 });
    let vision = world.get::<Vision>(original).copied().unwrap_or(Vision { radius: 6 });

    let spawn_spot = Direction::ALL
        .iter()
        .map(|d| pos.step(*d))
        .find(|p| {
            world.resource::<TileMap>().in_bounds(*p)
                && world.resource::<TileMap>().is_walkable(*p)
                && !world.iter_entities().any(|er| {
                    er.get::<Dead>().is_none()
                        && er.get::<BlocksMovement>().is_some()
                        && er.get::<GridPos>().copied() == Some(*p)
                })
        });
    let Some(spot) = spawn_spot else { return };
    let nid = {
        let mut n = world.resource_mut::<crate::sim::NextStableId>();
        n.0 += 1;
        StableId(n.0)
    };
    world.spawn((
        (
            nid,
            CreatureKind(kind),
            DisplayName(format!("Mirror Phantom ({orig_name})")),
            app.unwrap_or(Appearance { glyph: '?', palette_index: 30, sprite: None }),
            spot,
            Energy { current: 0, speed: energy.speed },
            Health { current: hp_max, max: hp_max },
            Combat { damage: combat.damage, accuracy: combat.accuracy, armor: combat.armor / 2 },
        ),
        (
            Faction(fac),
            vision,
            BlocksMovement,
            HostileAi,
            Intent::default(),
            AutoTravel::default(),
            Viewshed::default(),
            TacticalState { quirk: None, quirk_triggered: true, ..Default::default() },
        ),
    ));
    let mut q = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
    q.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
        cx: spot.x, cy: spot.y, cells: vec![(spot.x, spot.y)], motif: "void_shockwave".to_string(), color_slot: 30, shockwave: true,
    });
    q.push_floating(spot, "MIRROR SPLIT!", "status");
    push_log_seen(world, &[original], format!("{} splits into a shimmering Mirror Phantom at half health!", capitalize(&orig_name)));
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
    if crate::ascension_paths::try_xinmo_seed_escape_on_death(world, entity) {
        return;
    }
    if crate::possession::try_player_duoshe_on_death(world, entity) {
        return;
    }
    crate::nemesis::on_death(world, entity, killer);
    crate::main_saga::on_entity_death(world, entity);
    if let Some(vsid) = world.get::<StableId>(entity).map(|s| s.0)
        && let Some(mut pt) = world.get_resource_mut::<crate::tactical_realms::PendingTelegraphs>()
    {
        pt.entries.retain(|t| t.source_sid != vsid);
    }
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
        if crate::cultivation::has_keystone(world, killer, crate::cultivation::BuildKeystone::SoulSovereign) {
            if let Some(mut kq) = world.get_mut::<Qi>(killer) {
                kq.current = (kq.current + 2).min(kq.max);
            }
            if let Some(kp) = world.get::<GridPos>(killer).copied() {
                world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(kp, "SOUL HARVEST! +2 Qi", "qi");
            }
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
    crate::commerce::auction_hall::on_auction_guest_death(world, entity);
    crate::oaths::record_fallen_elder_ancestor(world, entity);
    crate::heaven_court_depth::on_heaven_court_entity_death(world, entity);
    crate::ecology_phenomena::on_ecology_entity_death(world, entity);
    if let Some(killer) = killer
        && is_alive(world, killer)
    {
        crate::mortal_empire::on_imperial_casualty(world, killer, entity);
    }
    crate::dungeon::on_creature_death(world, entity, killer);
    crate::jianghu_code::on_entity_death(world, entity, killer);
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
            crate::jianghu_code::add_public_renown(world, 5);
            let wsid = world.get::<StableId>(witness).map_or(0, |s| s.0);
            let (wn, _) = label(world, witness);
            crate::jianghu_code::record_life_debt(
                world,
                wsid,
                wn,
                fac.clone(),
                "rescued from mortal peril".to_string(),
            );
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
