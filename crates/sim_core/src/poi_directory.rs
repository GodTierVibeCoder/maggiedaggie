//! Fog-gated NPC & POI Directory (`Backspace` / `Find`), Town Gate Directory Signposts,
//! dynamic moving-NPC pursuit (`ActivePursuit`), and World Atlas waypoints.

use crate::ascension_paths::AscensionPathsState;
use crate::components::*;
use crate::content::{ContentRegistry, FurnitureCategory};
use crate::cultivation::hostile_in_view;
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::save::ReplayCommand;
use crate::scene_popups::ScenePopupQueue;
use crate::sim::Simulation;
use crate::surfaces::{SurfaceKind, SurfaceMap};
use crate::systems::{CurrentActor, PlayerVision, push_log};
use crate::world_sim::SiteKind;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// One-shot UI popup queued when a player arrives at a pursued target or reads a directory signpost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrivalUiTrigger {
    OpenDialogue(u64),
    OpenTrade(u64),
    OpenPoiFinder,
    OpenBulletinBoard(String),
    OpenVanityMirror,
    OpenAuction(u64),
}

/// Persistent per-floor discovery state for the Fog-Gated POI Directory & Atlas route pin.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PoiDirectoryState {
    /// True once the player has read the local `town_directory_signpost`. Reset on map transitions.
    pub current_floor_revealed: bool,
    /// StableIds of living NPCs spotted on the current map so moving villagers stay searchable.
    pub spotted_npc_sids: BTreeSet<u64>,
    /// Pinned Overworld coordinate chosen from World Atlas "Chart Route".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charted_atlas_route: Option<GridPos>,
    /// Transient one-shot UI trigger drained by the frontend.
    #[serde(skip)]
    pub pending_arrival_ui: Option<ArrivalUiTrigger>,
}

/// Action performed automatically when an `ActivePursuit` reaches its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PursuitArrivalAction {
    #[default]
    None,
    Talk,
    Trade,
    ReadSignpost,
    OpenBoard,
    OpenAuction,
}

/// Dynamic pursuit target supporting moving NPCs or static tiles/props.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TravelTarget {
    Tile {
        pos: GridPos,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        interact_prop_sid: Option<u64>,
        #[serde(default)]
        arrival: PursuitArrivalAction,
    },
    Entity {
        sid: u64,
        #[serde(default)]
        on_arrival: PursuitArrivalAction,
    },
}

/// Active multi-turn auto-walk component attached to the controlled actor.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivePursuit {
    pub target: TravelTarget,
    pub last_hp: i32,
}

/// Single searchable row in the local POI directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoiEntry {
    pub category: String,
    pub label: String,
    pub sublabel: String,
    pub role_tag: String,
    pub source_tag: String,
    pub sid: u64,
    pub pos: GridPos,
    pub distance: i32,
    pub is_entity: bool,
    pub is_signpost: bool,
    pub can_talk: bool,
    pub can_trade: bool,
}

/// Waypoint exposed to World Atlas "Chart Route".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtlasWaypoint {
    pub kind: String,
    pub label: String,
    pub sublabel: String,
    pub pos: GridPos,
    pub distance: i32,
}

/// Reset per-floor fog-gated discovery whenever the player changes floor, map, basement, or plane.
pub fn reset_floor_directory(world: &mut World) {
    if let Some(mut dir) = world.get_resource_mut::<PoiDirectoryState>() {
        dir.current_floor_revealed = false;
        dir.spotted_npc_sids.clear();
        dir.pending_arrival_ui = None;
    }
}

/// Record newly spotted living creatures into `PoiDirectoryState.spotted_npc_sids`.
pub fn record_spotted_npcs(world: &mut World) {
    let vision = world.resource::<PlayerVision>().visible.clone();
    let visible_npcs: Vec<u64> = world
        .iter_entities()
        .filter_map(|er| {
            if er.get::<CreatureKind>().is_some()
                && er.get::<Dead>().is_none()
                && er.get::<DirectPlayerControl>().is_none()
                && let (Some(sid), Some(p)) = (er.get::<StableId>(), er.get::<GridPos>())
                && vision.contains(*p)
            {
                return Some(sid.0);
            }
            None
        })
        .collect();
    if visible_npcs.is_empty() {
        return;
    }
    if let Some(mut dir) = world.get_resource_mut::<PoiDirectoryState>() {
        for sid in visible_npcs {
            dir.spotted_npc_sids.insert(sid);
        }
    }
}

/// Apply the town/sect directory signpost reveal effect and chart local province minor factions.
pub fn read_directory_signpost_effect(world: &mut World) -> String {
    let prov_charted = world.get_resource::<crate::world_sim::WorldState>().and_then(|ws| {
        if ws.grid.is_empty() {
            return None;
        }
        let (px, py) = ws.player_overworld_pos();
        let prov = ws.grid.province_at(px, py);
        Some((prov.id().to_string(), prov.name().to_string()))
    });
    let msg = if let Some((pid, pname)) = prov_charted {
        if let Some(mut intel) = world.get_resource_mut::<crate::atlas_intel::AtlasIntelState>() {
            intel.charted_provinces.insert(pid);
        }
        format!("Read Town Directory, local shops, people & {pname} regional factions charted on your Atlas!")
    } else {
        "Read Town Directory, local shops, people & stations revealed!".to_string()
    };
    {
        let mut dir = world.resource_mut::<PoiDirectoryState>();
        dir.current_floor_revealed = true;
        dir.pending_arrival_ui = Some(ArrivalUiTrigger::OpenPoiFinder);
    }
    if let Some(mut popups) = world.get_resource_mut::<ScenePopupQueue>() {
        popups.push_toast(msg.clone(), "gold");
    }
    msg
}

fn is_vendor_role(kind: &str, badge: Option<&str>) -> bool {
    matches!(badge, Some("merchant" | "herbalist" | "blacksmith" | "vendor"))
        || matches!(kind, "merchant" | "herbalist" | "blacksmith" | "innkeeper" | "tailor" | "armorer" | "apothecary" | "broker")
}

fn divine_sense_radius(world: &World) -> Option<i32> {
    let tier = world.get_resource::<AscensionPathsState>().map_or(0, |a| a.soul.soul_tier);
    (tier >= 2).then_some(10 + (tier as i32) * 5)
}

fn is_harmful_surface(surfaces: &SurfaceMap, pos: GridPos) -> bool {
    surfaces.0.get(&pos).is_some_and(|c| {
        matches!(c.kind, SurfaceKind::Fire | SurfaceKind::PoisonMist)
    })
}

fn find_npc_entity(world: &World, sid: u64) -> Option<(Entity, GridPos, String)> {
    world.iter_entities().find_map(|er| {
        if er.get::<StableId>().is_some_and(|s| s.0 == sid)
            && er.get::<Dead>().is_none()
            && let Some(p) = er.get::<GridPos>().copied()
        {
            let name = er.get::<DisplayName>().map_or_else(|| "person".to_string(), |d| d.0.clone());
            return Some((er.id(), p, name));
        }
        None
    })
}

fn find_adjacent_vendor_sid(world: &World, stall_pos: GridPos) -> Option<u64> {
    world.iter_entities().find_map(|er| {
        if er.get::<Dead>().is_none()
            && er.get::<HostileAi>().is_none()
            && er.get::<DirectPlayerControl>().is_none()
            && let (Some(sid), Some(pos), Some(ck)) = (er.get::<StableId>(), er.get::<GridPos>(), er.get::<CreatureKind>())
            && pos.chebyshev(stall_pos) <= 3
            && is_vendor_role(&ck.0, None)
        {
            return Some(sid.0);
        }
        None
    })
}

fn compute_pursuit_path(
    world: &World,
    actor: Entity,
    pos: GridPos,
    target: &TravelTarget,
) -> Option<Vec<GridPos>> {
    let map = world.resource::<TileMap>();
    let reg = world.resource::<ContentRegistry>();
    let mut occupied = BTreeSet::new();
    for er in world.iter_entities() {
        let e = er.id();
        if e == actor || er.get::<Dead>().is_some() || er.get::<BlocksMovement>().is_none() {
            continue;
        }
        if er.get::<PlacedFurniture>().is_some_and(|f| crate::furniture::is_unlocked_closed_door(reg, f)) {
            continue;
        }
        if let Some(p) = er.get::<GridPos>().copied() {
            occupied.insert(p);
        }
    }

    match target {
        TravelTarget::Entity { sid, .. } => {
            let (_te, tpos, _) = find_npc_entity(world, *sid)?;
            if pos.chebyshev(tpos) <= 1 {
                return Some(Vec::new());
            }
            let mut best: Option<Vec<GridPos>> = None;
            for dir in Direction::ALL {
                let adj = tpos.step(dir);
                if !map.is_walkable(adj) || occupied.contains(&adj) {
                    continue;
                }
                if let Some(path) = map.find_dry_preferred_path(pos, adj, |p| occupied.contains(&p)) {
                    let is_better = best.as_ref().is_none_or(|b| path.len() < b.len());
                    if is_better {
                        best = Some(path);
                    }
                }
            }
            best
        }
        TravelTarget::Tile { pos: goal, interact_prop_sid, .. } => {
            let need_adjacent = interact_prop_sid.is_some()
                || !map.is_walkable(*goal)
                || occupied.contains(goal);
            if need_adjacent {
                if pos.chebyshev(*goal) <= 1 {
                    return Some(Vec::new());
                }
                let mut best: Option<Vec<GridPos>> = None;
                for dir in Direction::ALL {
                    let adj = goal.step(dir);
                    if !map.is_walkable(adj) || occupied.contains(&adj) {
                        continue;
                    }
                    if let Some(path) = map.find_dry_preferred_path(pos, adj, |p| occupied.contains(&p)) {
                        let is_better = best.as_ref().is_none_or(|b| path.len() < b.len());
                        if is_better {
                            best = Some(path);
                        }
                    }
                }
                best
            } else {
                if pos == *goal {
                    return Some(Vec::new());
                }
                map.find_dry_preferred_path(pos, *goal, |p| occupied.contains(&p))
            }
        }
    }
}

fn finish_pursuit_arrival(world: &mut World, actor: Entity, target: &TravelTarget) {
    world.entity_mut(actor).remove::<ActivePursuit>();
    match target {
        TravelTarget::Entity { sid, on_arrival } => {
            let name = find_npc_entity(world, *sid)
                .map_or_else(|| "your destination".to_string(), |(_, _, n)| n);
            match on_arrival {
                PursuitArrivalAction::Talk => {
                    push_log(world, format!("You catch up to {name}."));
                    world.resource_mut::<PoiDirectoryState>().pending_arrival_ui = Some(ArrivalUiTrigger::OpenDialogue(*sid));
                }
                PursuitArrivalAction::Trade => {
                    push_log(world, format!("You approach {name}'s counter."));
                    world.resource_mut::<PoiDirectoryState>().pending_arrival_ui = Some(ArrivalUiTrigger::OpenTrade(*sid));
                }
                PursuitArrivalAction::ReadSignpost | PursuitArrivalAction::OpenBoard | PursuitArrivalAction::OpenAuction | PursuitArrivalAction::None => {
                    push_log(world, format!("Reached {name}."));
                }
            }
        }
        TravelTarget::Tile { pos, arrival, interact_prop_sid } => match arrival {
            PursuitArrivalAction::ReadSignpost => {
                let msg = read_directory_signpost_effect(world);
                push_log(world, msg);
            }
            PursuitArrivalAction::OpenBoard => {
                let board_kind = interact_prop_sid
                    .and_then(|psid| {
                        world.iter_entities().find_map(|er| {
                            if er.get::<StableId>().is_some_and(|s| s.0 == psid) {
                                er.get::<PlacedFurniture>().map(|pf| match pf.def_id.as_str() {
                                    "sect_task_stele" => "sect_stele",
                                    "teahouse_rumor_table" => "teahouse_rumor",
                                    "biaoju_escort_desk" => "biaoju_desk",
                                    _ => "town_board",
                                })
                            } else {
                                None
                            }
                        })
                    })
                    .unwrap_or("town_board");
                world.resource_mut::<PoiDirectoryState>().pending_arrival_ui =
                    Some(ArrivalUiTrigger::OpenBulletinBoard(board_kind.to_string()));
                push_log(world, format!("You step up to inspect the notice board [{},{}].", pos.x, pos.y));
            }
            PursuitArrivalAction::Trade => {
                if let Some(vsid) = find_adjacent_vendor_sid(world, *pos) {
                    push_log(world, "You step up to the market stall.");
                    world.resource_mut::<PoiDirectoryState>().pending_arrival_ui = Some(ArrivalUiTrigger::OpenTrade(vsid));
                } else {
                    push_log(world, format!("Reached [{},{}].", pos.x, pos.y));
                }
            }
            PursuitArrivalAction::OpenAuction => {
                let prop_def = interact_prop_sid.and_then(|psid| {
                    world.iter_entities().find_map(|er| {
                        if er.get::<StableId>().is_some_and(|s| s.0 == psid) {
                            er.get::<PlacedFurniture>().map(|pf| pf.def_id.clone())
                        } else {
                            None
                        }
                    })
                });
                if prop_def.as_deref() == Some("auction_velvet_curtain") {
                    let msg = "You stand before the Velvet Auction Hall Curtain. Interact to step inside the Grand Velvet Auction Hall.";
                    if let Some(mut popups) = world.get_resource_mut::<ScenePopupQueue>() {
                        popups.push_toast(msg.to_string(), "gold");
                    }
                    push_log(world, msg);
                } else {
                    let broker_sid = find_adjacent_vendor_sid(world, *pos).unwrap_or(0);
                    world.resource_mut::<PoiDirectoryState>().pending_arrival_ui =
                        Some(ArrivalUiTrigger::OpenAuction(broker_sid));
                    push_log(world, format!("You step up to the auction podium [{},{}].", pos.x, pos.y));
                }
            }
            PursuitArrivalAction::Talk | PursuitArrivalAction::None => {
                push_log(world, format!("Reached [{},{}].", pos.x, pos.y));
            }
        },
    }
}

/// Exclusive ECS system stepping `ActivePursuit` (runs right after `decide_auto_travel`).
pub fn decide_active_pursuit(world: &mut World) {
    let Some(actor) = world.resource::<CurrentActor>().0 else { return };
    if world.get::<Dead>(actor).is_some() {
        return;
    }
    if world.get::<Intent>(actor).is_some_and(|i| i.0.is_some()) {
        return;
    }
    let Some(mut pursuit) = world.get::<ActivePursuit>(actor).cloned() else { return };
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    let Some(pos) = world.get::<GridPos>(actor).copied() else {
        world.entity_mut(actor).remove::<ActivePursuit>();
        return;
    };

    // Abort on damage taken or low HP.
    let cur_hp = world.get::<Health>(actor).map_or(pursuit.last_hp, |h| h.current);
    let max_hp = world.get::<Health>(actor).map_or(100, |h| h.max.max(1));
    let low_pct = world.resource::<ContentRegistry>().rules.explore_low_hp_percent;
    if cur_hp < pursuit.last_hp {
        world.entity_mut(actor).remove::<ActivePursuit>();
        if is_player {
            push_log(world, "You stop: you took damage!");
        }
        return;
    }
    if cur_hp * 100 < max_hp * low_pct {
        world.entity_mut(actor).remove::<ActivePursuit>();
        if is_player {
            push_log(world, "You stop: you are too badly hurt to keep walking.");
        }
        return;
    }
    pursuit.last_hp = cur_hp;

    // Abort on spotted hostile in Viewshed.
    if let Some(enemy) = hostile_in_view(world, actor) {
        world.entity_mut(actor).remove::<ActivePursuit>();
        if is_player {
            push_log(world, format!("You stop: you spot the {enemy}."));
        }
        return;
    }

    // Verify dynamic entity target still exists.
    if let TravelTarget::Entity { sid, .. } = pursuit.target
        && find_npc_entity(world, sid).is_none()
    {
        world.entity_mut(actor).remove::<ActivePursuit>();
        if is_player {
            push_log(world, "Your target is no longer here.");
        }
        return;
    }

    // Compute fresh dry-preferred path (tracks moving NPCs and opens unlocked closed doors).
    let Some(path) = compute_pursuit_path(world, actor, pos, &pursuit.target) else {
        world.entity_mut(actor).remove::<ActivePursuit>();
        if is_player {
            push_log(world, "You can't find a way there.");
        }
        return;
    };

    if path.is_empty() {
        finish_pursuit_arrival(world, actor, &pursuit.target);
        return;
    }

    let next_step = path[0];

    // Abort before stepping onto a harmful surface hazard or revealed armed trapped chest.
    let surface_danger = world
        .get_resource::<SurfaceMap>()
        .is_some_and(|sm| is_harmful_surface(sm, next_step));
    let trap_danger = {
        let mut q = world.query::<(&GridPos, &PlacedFurniture)>();
        q.iter(world).any(|(p, pf)| *p == next_step && !pf.concealed && pf.trap.is_some())
    };
    if surface_danger || trap_danger {
        world.entity_mut(actor).remove::<ActivePursuit>();
        if is_player {
            push_log(world, "You stop before a hazard!");
        }
        return;
    }

    world.entity_mut(actor).insert(pursuit);
    if let Some(dir) = Direction::toward(pos, next_step)
        && let Some(mut intent) = world.get_mut::<Intent>(actor)
    {
        intent.0 = Some(Action::Move(dir));
    }
}

impl Simulation {
    /// Start pursuing a local POI tile or moving NPC deterministically.
    pub fn start_poi_pursuit(&mut self, target: TravelTarget) -> Result<String, String> {
        self.start_poi_pursuit_inner(target, true)
    }

    pub(crate) fn start_poi_pursuit_inner(&mut self, target: TravelTarget, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        if let Some(enemy) = hostile_in_view(self.world_mut(), player) {
            return Err(format!("Cannot auto-walk with {enemy} in sight."));
        }
        if let TravelTarget::Entity { sid, .. } = target
            && find_npc_entity(self.world(), sid).is_none()
        {
            return Err("Target is no longer on this map.".to_string());
        }
        let path = compute_pursuit_path(self.world(), player, ppos, &target)
            .ok_or("You can't find a safe route there.")?;
        if record {
            self.push_replay(ReplayCommand::StartPursuit(target.clone()));
        }
        if path.is_empty() {
            finish_pursuit_arrival(self.world_mut(), player, &target);
            return Ok("Arrived.".to_string());
        }
        let cur_hp = self.world().get::<Health>(player).map_or(1, |h| h.current);
        if let Some(mut travel) = self.world_mut().get_mut::<AutoTravel>(player) {
            travel.0 = None;
        }
        self.world_mut().entity_mut(player).remove::<crate::explore::AutoExplore>();
        self.world_mut().entity_mut(player).remove::<Meditating>();
        self.world_mut().entity_mut(player).insert(ActivePursuit { target, last_hp: cur_hp });
        Ok(format!("Auto-walking ({} step(s))...", path.len()))
    }

    /// Return the live dotted pursuit path from the player to their current target.
    pub fn active_pursuit_path(&self) -> Vec<GridPos> {
        let Some((player, pos)) = self.world().iter_entities().find_map(|er| {
            if er.get::<DirectPlayerControl>().is_some()
                && er.get::<Dead>().is_none()
                && let Some(p) = er.get::<GridPos>().copied()
            {
                return Some((er.id(), p));
            }
            None
        }) else {
            return Vec::new();
        };
        let Some(pursuit) = self.world().get::<ActivePursuit>(player) else { return Vec::new() };
        compute_pursuit_path(self.world(), player, pos, &pursuit.target).unwrap_or_default()
    }

    /// Current fog-gated discovery state of the POI directory.
    pub fn poi_directory_state(&self) -> &PoiDirectoryState {
        self.world().resource::<PoiDirectoryState>()
    }

    /// Drain one-shot arrival UI triggers (Dialogue, Trade, or POI Finder after reading a signpost).
    pub fn drain_arrival_ui_trigger(&mut self) -> Option<ArrivalUiTrigger> {
        self.world_mut().resource_mut::<PoiDirectoryState>().pending_arrival_ui.take()
    }

    /// Pure Soul tier >= 2 passive wall-sweep radius, if active.
    pub fn active_divine_sense_radius(&self) -> Option<i32> {
        divine_sense_radius(self.world())
    }

    /// List all locally discoverable POIs respecting fog-of-war, Town Directory signpost unlock,
    /// spotted-NPC persistence, and Pure Soul Divine Sense wall-sweeps.
    pub fn list_known_pois(&mut self) -> Vec<PoiEntry> {
        let Some(player) = self.player() else { return Vec::new() };
        let Some(ppos) = self.player_pos() else { return Vec::new() };
        let dir = self.world().resource::<PoiDirectoryState>().clone();
        let vision = self.world().resource::<PlayerVision>().clone();
        let ds_radius = divine_sense_radius(self.world());
        let views = self.entity_views();
        let reg = self.content();
        let mut entries: Vec<PoiEntry> = Vec::new();
        let mut seen_tiles: BTreeSet<(String, i32, i32)> = BTreeSet::new();

        // 1. Living non-player creatures (NPCs & sensed dungeon foes).
        for v in &views {
            if !v.is_creature || v.dead || v.is_player || v.entity == player {
                continue;
            }
            let dist = ppos.chebyshev(v.pos);
            let is_vis = vision.visible.contains(v.pos);
            let is_spotted = dir.spotted_npc_sids.contains(&v.id.0);
            let is_ds = ds_radius.is_some_and(|r| dist <= r);
            let is_dir = dir.current_floor_revealed && !v.hostile;
            if !(is_vis || is_spotted || is_dir || is_ds) {
                continue;
            }
            let source_tag = if is_vis {
                "Spotted"
            } else if is_spotted {
                "Seen"
            } else if is_dir {
                "Town Directory"
            } else {
                "Divine Sense"
            };
            let ck = self.world().get::<CreatureKind>(v.entity).map_or("", |k| k.0.as_str());
            let badge = v.role_badge.as_deref();
            let is_quest_npc = matches!(badge, Some("examiner" | "recruiter" | "sect_elder" | "quest"));
            let can_trade = !v.hostile && is_vendor_role(ck, badge);
            let category = if is_quest_npc { "quests" } else { "people" };
            let base_sublabel = if let Some(b) = badge {
                if !b.is_empty() {
                    b.replace('_', " ")
                } else if v.hostile {
                    "Hostile aura".to_string()
                } else {
                    "Villager / Cultivator".to_string()
                }
            } else if v.hostile {
                "Hostile aura".to_string()
            } else if can_trade {
                "Merchant / Artisan".to_string()
            } else {
                "NPC".to_string()
            };
            let title_tag = crate::titles_epithets::format_title_epithet_badge(self.world(), v.entity);
            let sublabel = if title_tag.is_empty() {
                base_sublabel
            } else {
                format!("{base_sublabel} · {title_tag}")
            };
            entries.push(PoiEntry {
                category: category.to_string(),
                label: v.name.clone(),
                sublabel,
                role_tag: badge.unwrap_or(if v.hostile { "hostile" } else { "npc" }).to_string(),
                source_tag: source_tag.to_string(),
                sid: v.id.0,
                pos: v.pos,
                distance: dist,
                is_entity: true,
                is_signpost: false,
                can_talk: !v.hostile,
                can_trade,
            });
        }

        // 2. Furniture, Signposts, Workstations, Market Stalls, Chests, Altars, Beds & Baths.
        for er in self.world().iter_entities() {
            let (Some(pf), Some(pos), Some(sid)) = (
                er.get::<PlacedFurniture>(),
                er.get::<GridPos>().copied(),
                er.get::<StableId>(),
            ) else {
                continue;
            };
            if pf.concealed {
                continue;
            }
            let Some(fdef) = reg.furniture.get(&pf.def_id) else { continue };
            if fdef.category == FurnitureCategory::Door {
                continue;
            }
            let dist = ppos.chebyshev(pos);
            let is_exp = vision.explored.contains(pos);
            let is_signpost = pf.def_id == "town_directory_signpost";
            let is_board = matches!(
                pf.def_id.as_str(),
                "town_bulletin_board" | "sect_task_stele" | "teahouse_rumor_table" | "biaoju_escort_desk"
            );
            let is_trial_prop = matches!(
                pf.def_id.as_str(),
                "jasper_heart_mirror" | "elemental_spirit_pillar" | "lotus_ablution_basin" | "ordination_incense_brazier" | "courtyard_step_debris"
            );
            let is_stall_or_sign = matches!(pf.def_id.as_str(), "market_stall_counter" | "shop_signboard");
            let is_auction_prop = matches!(
                pf.def_id.as_str(),
                "auction_velvet_curtain" | "auction_gavel_podium" | "auction_lot_pedestal" | "auction_exit_curtain"
            );
            let is_station_or_shrine = matches!(fdef.category, FurnitureCategory::Workstation | FurnitureCategory::Bed | FurnitureCategory::Bath)
                || matches!(pf.def_id.as_str(), "ancestral_altar" | "stone_training_lock" | "dao_bookshelf" | "town_alarm_gong" | "sect_bell_tower" | "bronze_vanity_mirror");
            let is_chest = fdef.category == FurnitureCategory::Storage;

            let is_dir = dir.current_floor_revealed && (is_signpost || is_board || is_trial_prop || is_stall_or_sign || is_auction_prop || is_station_or_shrine);
            let is_ds = ds_radius.is_some_and(|r| dist <= r) && (is_chest || is_station_or_shrine || is_trial_prop || is_auction_prop);
            if !(is_exp || is_dir || is_ds) {
                continue;
            }
            let source_tag = if is_exp {
                "Explored"
            } else if is_dir {
                "Town Directory"
            } else {
                "Divine Sense"
            };
            let name = er.get::<DisplayName>().map_or_else(|| fdef.name.clone(), |d| d.0.clone());
            let (category, sublabel, role_tag, can_trade) = if is_signpost {
                ("quests", "Reveals all town shops, people & stations", "signpost", false)
            } else if pf.def_id == "auction_velvet_curtain" {
                ("quests", "Step inside the Grand Velvet Auction Hall", "auction", false)
            } else if matches!(pf.def_id.as_str(), "auction_gavel_podium" | "auction_lot_pedestal") {
                ("quests", "Open live 3-round auction bidding", "auction", false)
            } else if pf.def_id == "auction_exit_curtain" {
                ("stairs", "Return outside to the settlement street", "stairs", false)
            } else if is_board {
                ("quests", "Posted contracts & Biaoju commissions", "board", false)
            } else if is_trial_prop {
                ("quests", "Sect entrance trial fixture", "trial", false)
            } else if pf.def_id == "market_stall_counter" {
                ("people", "Bazaar market counter", "stall", find_adjacent_vendor_sid(self.world(), pos).is_some())
            } else if pf.def_id == "shop_signboard" {
                ("people", "Guild shop signboard", "sign", false)
            } else if is_chest {
                ("stairs", "Storage / treasure chest", "chest", false)
            } else if fdef.category == FurnitureCategory::Trapdoor {
                ("stairs", "Concealed cellar trapdoor", "stairs", false)
            } else {
                ("stations", fdef.name.as_str(), "station", false)
            };
            entries.push(PoiEntry {
                category: category.to_string(),
                label: name,
                sublabel: sublabel.to_string(),
                role_tag: role_tag.to_string(),
                source_tag: source_tag.to_string(),
                sid: sid.0,
                pos,
                distance: dist,
                is_entity: false,
                is_signpost,
                can_talk: false,
                can_trade,
            });
        }

        // 3. Stairs & notable ground items / harvest nodes.
        let map = self.tile_map();
        for (pos, tile) in map.iter() {
            if !matches!(tile, Tile::StairsDown | Tile::StairsUp) {
                continue;
            }
            let dist = ppos.chebyshev(pos);
            let is_exp = vision.explored.contains(pos);
            let is_ds = ds_radius.is_some_and(|r| dist <= r);
            if !(is_exp || dir.current_floor_revealed || is_ds) {
                continue;
            }
            let source_tag = if is_exp {
                "Explored"
            } else if dir.current_floor_revealed {
                "Town Directory"
            } else {
                "Divine Sense"
            };
            let is_down = tile == Tile::StairsDown;
            let key = (if is_down { "stairs_down" } else { "stairs_up" }.to_string(), pos.x, pos.y);
            if seen_tiles.insert(key) {
                entries.push(PoiEntry {
                    category: "stairs".to_string(),
                    label: if is_down { "Stairs Down (>)" } else { "Stairs Up (<)" }.to_string(),
                    sublabel: if is_down { "Descend to next floor / realm" } else { "Ascend to upper floor" }.to_string(),
                    role_tag: "stairs".to_string(),
                    source_tag: source_tag.to_string(),
                    sid: 0,
                    pos,
                    distance: dist,
                    is_entity: false,
                    is_signpost: false,
                    can_talk: false,
                    can_trade: false,
                });
            }
        }

        for er in self.world().iter_entities() {
            if let (Some(hn), Some(pos), Some(sid)) = (
                er.get::<HarvestableNode>(),
                er.get::<GridPos>().copied(),
                er.get::<StableId>(),
            ) && hn.remaining > 0
                && vision.explored.contains(pos)
            {
                let name = er.get::<DisplayName>().map_or_else(|| hn.node_kind.clone(), |d| d.0.clone());
                entries.push(PoiEntry {
                    category: "stairs".to_string(),
                    label: name,
                    sublabel: format!("Harvestable ({} left)", hn.remaining),
                    role_tag: "harvest".to_string(),
                    source_tag: "Explored".to_string(),
                    sid: sid.0,
                    pos,
                    distance: ppos.chebyshev(pos),
                    is_entity: false,
                    is_signpost: false,
                    can_talk: false,
                    can_trade: false,
                });
            }
        }

        let priority = |e: &PoiEntry| -> u8 {
            if e.is_signpost && !dir.current_floor_revealed {
                0
            } else if e.role_tag == "examiner" || e.role_tag == "recruiter" || e.role_tag == "trial" || e.role_tag == "auction" {
                1
            } else if e.can_trade {
                2
            } else if e.category == "people" {
                3
            } else if e.category == "stations" {
                4
            } else {
                5
            }
        };
        entries.sort_by(|a, b| {
            priority(a)
                .cmp(&priority(b))
                .then_with(|| a.distance.cmp(&b.distance))
                .then_with(|| a.label.cmp(&b.label))
        });
        entries
    }

    /// Pin an Overworld destination on the World Atlas.
    pub fn set_charted_atlas_route(&mut self, pos: Option<GridPos>) {
        self.world_mut().resource_mut::<PoiDirectoryState>().charted_atlas_route = pos;
    }

    /// Known Overworld waypoints for the World Atlas "Chart Route" sidebar.
    pub fn known_atlas_waypoints(&self) -> Vec<AtlasWaypoint> {
        let ws = self.world_state();
        let (px, py) = ws.player_overworld_pos();
        let dist_of = |x: i32, y: i32| (px - x).abs().max((py - y).abs());
        let mut out: Vec<AtlasWaypoint> = Vec::new();
        let mut seen: BTreeSet<(i32, i32, String)> = BTreeSet::new();

        // 1. Active Quest target coordinates (or issuer faction HQ fallback).
        for q in &self.quest_log().quests {
            if matches!(q.status, crate::quests::QuestStatus::Claimed) {
                continue;
            }
            if let Some((qx, qy)) = q.target_coords {
                let sname = q.target_site_name.as_deref().unwrap_or("Pinned Target");
                let key = (qx, qy, q.title.clone());
                if seen.insert(key) {
                    out.push(AtlasWaypoint {
                        kind: "quest".to_string(),
                        label: q.title.clone(),
                        sublabel: format!("{sname} [{}★] · {}", q.star_rating, q.stream.label()),
                        pos: GridPos::new(qx, qy),
                        distance: dist_of(qx, qy),
                    });
                }
            } else if let Some(site) = ws.sites.iter().find(|s| s.faction == q.issuer_faction) {
                let key = (site.x, site.y, q.title.clone());
                if seen.insert(key) {
                    out.push(AtlasWaypoint {
                        kind: "quest".to_string(),
                        label: q.title.clone(),
                        sublabel: format!("{} · {}", site.name, q.stream.label()),
                        pos: GridPos::new(site.x, site.y),
                        distance: dist_of(site.x, site.y),
                    });
                }
            }
        }

        // 2. Clan kin & Nemesis stronghold leads (known faction sites).
        let nemesis_factions: BTreeSet<String> = self
            .world()
            .get_resource::<crate::nemesis::NemesisBoard>()
            .map(|b| {
                b.records
                    .iter()
                    .filter(|r| matches!(r.status, crate::nemesis::NemesisStatus::Active))
                    .map(|r| r.faction.clone())
                    .collect()
            })
            .unwrap_or_default();

        for s in &ws.sites {
            if nemesis_factions.contains(&s.faction) {
                let key = (s.x, s.y, format!("rival:{}", s.name));
                if seen.insert(key) {
                    out.push(AtlasWaypoint {
                        kind: "rival".to_string(),
                        label: format!("Rival Stronghold: {}", s.name),
                        sublabel: format!("{} territory", s.faction),
                        pos: GridPos::new(s.x, s.y),
                        distance: dist_of(s.x, s.y),
                    });
                }
            }
        }

        // 3. Discovered towns, capitals & sect gates.
        for s in &ws.sites {
            if !s.discovered {
                continue;
            }
            if !matches!(
                s.kind,
                SiteKind::Village | SiteKind::MarketTown | SiteKind::ImperialCapital | SiteKind::Sect | SiteKind::BanditFortress
            ) {
                continue;
            }
            let key = (s.x, s.y, s.name.clone());
            if seen.insert(key) {
                out.push(AtlasWaypoint {
                    kind: "site".to_string(),
                    label: s.name.clone(),
                    sublabel: s.kind.label().to_string(),
                    pos: GridPos::new(s.x, s.y),
                    distance: dist_of(s.x, s.y),
                });
            }
        }

        out.sort_by(|a, b| {
            let ord = |k: &str| match k {
                "quest" => 0,
                "rival" => 1,
                _ => 2,
            };
            ord(&a.kind)
                .cmp(&ord(&b.kind))
                .then_with(|| a.distance.cmp(&b.distance))
                .then_with(|| a.label.cmp(&b.label))
        });
        out.truncate(24);
        out
    }
}
