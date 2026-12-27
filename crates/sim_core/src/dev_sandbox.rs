//! Phase 1C (`v0.5.20`): Lightweight Dev & Playtest Sandbox helper (`F12` / Settings button).
//! Zero runtime cost when unused; allows 1-click setup of breakthroughs, Rootless/Dantian states,
//! bazaar stalls, workstations, loot stacks, and dungeon refreshes while playtesting.

use crate::components::*;
use crate::dungeon::{Dungeon, rows_to_tileset, tileset_rows};
use crate::fov::TileSet;
use crate::grid::{GridPos, Tile, TileMap};
use crate::sim::{ActiveBiome, Simulation, ZoneName};
use crate::surfaces::SurfaceMap;
use crate::systems::{PlayerVision, push_log};
use crate::world_sim::{SiteSnapshot, WorldState};
use bevy_ecs::prelude::*;
use std::collections::BTreeSet;

/// Transient runtime return snapshot while playtesting inside the separate `56×38`
/// Dev Playtest Proving Grounds map (intentionally NOT serialized into `SaveGame`).
#[derive(Resource, Default, Debug, Clone)]
pub struct DevArenaReturnState {
    pub in_dev_arena: bool,
    pub saved_local: Option<(SiteSnapshot, GridPos)>,
    pub was_in_overworld: bool,
    pub saved_overworld_pos: Option<(i32, i32)>,
}

fn collect_travellers_and_despawn_rest(world: &mut World, player: Entity, save_non_travellers: bool) -> (Vec<Entity>, Vec<crate::save::EntitySave>) {
    let leader_id = world.get::<StableId>(player).map(|id| id.0);
    let companions: Vec<Entity> = world
        .query_filtered::<(Entity, &Companion), Without<Dead>>()
        .iter(world)
        .filter(|(_, c)| Some(c.leader) == leader_id)
        .map(|(e, _)| e)
        .collect();

    let mut travellers = BTreeSet::from([player]);
    for &c in &companions {
        travellers.insert(c);
    }
    let party: Vec<Entity> = travellers.iter().copied().collect();
    for member in party {
        if let Some(inv) = world.get::<Inventory>(member) {
            travellers.extend(inv.items.iter().copied());
        }
        if let Some(body) = world.get::<Body>(member) {
            travellers.extend(body.equipped());
        }
    }

    let mut staying: Vec<(u64, Entity)> = world
        .query::<(Entity, &StableId)>()
        .iter(world)
        .filter(|(e, _)| !travellers.contains(e) && world.get::<OverworldRovingRef>(*e).is_none())
        .map(|(e, id)| (id.0, e))
        .collect();
    staying.sort();

    let saved = if save_non_travellers {
        staying
            .iter()
            .map(|(id, e)| crate::save::save_entity(world, *id, *e))
            .collect()
    } else {
        Vec::new()
    };

    // Despawn both non-traveller entities with StableId and any stray roving refs.
    let extra_refs: Vec<Entity> = world
        .query_filtered::<Entity, With<OverworldRovingRef>>()
        .iter(world)
        .collect();
    for (_, e) in staying {
        world.despawn(e);
    }
    for e in extra_refs {
        if !travellers.contains(&e) {
            world.despawn(e);
        }
    }
    (companions, saved)
}

fn free_arena_adj(map: &TileMap, center: GridPos, taken: &[GridPos]) -> GridPos {
    for r in 1i32..=3 {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                let p = GridPos::new(center.x + dx, center.y + dy);
                if map.is_walkable(p) && !map.get(p).is_water() && !taken.contains(&p) {
                    return p;
                }
            }
        }
    }
    center
}

fn build_dev_arena_map() -> TileMap {
    let w = 56i32;
    let h = 38i32;
    let mut rows = vec![".".repeat(w as usize); h as usize];
    rows[0] = "#".repeat(w as usize);
    rows[(h - 1) as usize] = "#".repeat(w as usize);
    for row in rows.iter_mut().skip(1).take((h - 2) as usize) {
        let mut chars: Vec<char> = row.chars().collect();
        chars[0] = '#';
        chars[(w - 1) as usize] = '#';
        *row = chars.into_iter().collect();
    }
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut map = TileMap::from_ascii(&refs);

    // Central Courtyard (x=20..=36, y=13..=25) paved road.
    for y in 13..=25 {
        for x in 20..=36 {
            map.set(GridPos::new(x, y), Tile::PavedRoad);
        }
    }

    // West Wing (x=2..=18, y=8..=30): Canal stream along x=18 with dry bridge at [18,19].
    for y in 8..=30 {
        map.set(GridPos::new(18, y), if y == 19 { Tile::Bridge } else { Tile::CanalWater });
    }
    // Two walled indoor shop rooms: North shop (3..=15, 10..=17) & South shop (3..=15, 21..=28).
    for (y0, y1, door_y) in [(10i32, 17i32, 14i32), (21i32, 28i32, 24i32)] {
        for x in 3..=15 {
            map.set(GridPos::new(x, y0), Tile::Wall);
            map.set(GridPos::new(x, y1), Tile::Wall);
        }
        for y in y0..=y1 {
            map.set(GridPos::new(3, y), Tile::Wall);
            map.set(GridPos::new(15, y), Tile::Wall);
        }
        for y in (y0 + 1)..y1 {
            for x in 4..15 {
                map.set(GridPos::new(x, y), Tile::WoodFloor);
            }
        }
        // Walkable Floor beneath door prop!
        map.set(GridPos::new(15, door_y), Tile::Floor);
    }

    // North Wing (x=18..=38, y=2..=12): 4-Ethos Sect Trials Courtyard walled along y=12.
    for x in 18..=38 {
        map.set(GridPos::new(x, 12), Tile::Wall);
    }
    for y in 2..=12 {
        map.set(GridPos::new(18, y), Tile::Wall);
        map.set(GridPos::new(38, y), Tile::Wall);
    }
    for y in 3..=11 {
        for x in 19..=37 {
            map.set(GridPos::new(x, y), Tile::JadeFloor);
        }
    }
    map.set(GridPos::new(28, 12), Tile::Floor);

    // East Wing (x=38..=53, y=8..=30): Crafting, Feng Shui & Harvest Pavilion walled along x=38.
    for y in 8..=30 {
        map.set(GridPos::new(38, y), Tile::Wall);
    }
    for x in 38..=53 {
        map.set(GridPos::new(x, 8), Tile::Wall);
        map.set(GridPos::new(x, 30), Tile::Wall);
    }
    for y in 9..=29 {
        for x in 39..=52 {
            map.set(GridPos::new(x, y), Tile::WoodFloor);
        }
    }
    map.set(GridPos::new(38, 19), Tile::Floor);
    // Hot Spring pool inside East Pavilion.
    for dy in 0..=1 {
        for dx in 0..=2 {
            map.set(GridPos::new(49 + dx, 25 + dy), Tile::HotSpring);
        }
    }

    // South Wing (x=20..=36, y=26..=35): Walled Combat & Range Sparring Paddock.
    for x in 20..=36 {
        map.set(GridPos::new(x, 26), Tile::Wall);
    }
    for y in 26..=35 {
        map.set(GridPos::new(20, y), Tile::Wall);
        map.set(GridPos::new(36, y), Tile::Wall);
    }
    map.set(GridPos::new(28, 26), Tile::Floor);
    // Slight decorative floor corridor connecting south edge of canal bridge.
    for x in 16..=17 {
        map.set(GridPos::new(x, 19), Tile::PavedRoad);
    }

    map
}

fn reveal_central_courtyard_only(world: &mut World, map: &TileMap) {
    let mut explored = TileSet::for_map(map);
    for y in 12..=26 {
        for x in 19..=37 {
            let p = GridPos::new(x, y);
            if map.in_bounds(p) {
                explored.insert(p);
            }
        }
    }
    world.resource_mut::<PlayerVision>().explored = explored;
}

fn free_nearby_tiles(sim: &Simulation, center: GridPos, count: usize) -> Vec<GridPos> {
    let mut out = Vec::new();
    let map = sim.tile_map();
    for rad in 1i32..=5 {
        for dy in -rad..=rad {
            for dx in -rad..=rad {
                if dx.abs().max(dy.abs()) != rad {
                    continue;
                }
                let p = GridPos::new(center.x + dx, center.y + dy);
                if !map.in_bounds(p) || !map.is_walkable(p) {
                    continue;
                }
                let occupied = sim.world().iter_entities().any(|e| {
                    e.get::<GridPos>() == Some(&p)
                        && (e.contains::<BlocksMovement>()
                            || e.contains::<PlacedFurniture>()
                            || (e.contains::<CreatureKind>() && e.get::<Dead>().is_none()))
                });
                if !occupied {
                    out.push(p);
                    if out.len() >= count {
                        return out;
                    }
                }
            }
        }
    }
    out
}

impl Simulation {
    /// True while playtesting inside the isolated `56×38` Dev Playtest Proving Grounds map.
    pub fn in_dev_arena(&self) -> bool {
        self.world()
            .get_resource::<DevArenaReturnState>()
            .is_some_and(|s| s.in_dev_arena)
    }

    /// Execute a named Dev / Playtest Sandbox command. Returns a concise user-facing result string.
    pub fn dev_sandbox_action(&mut self, cmd: &str, arg: &str) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let msg = match cmd {
            "fill_bottleneck" => {
                let reg = self.content().clone();
                let need = {
                    let cult = self.world().get::<Cultivation>(player).ok_or("No cultivation component.")?;
                    reg.realms.get(&cult.realm).map_or(80, |r| r.progress_per_stage.max(1))
                };
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = q.max;
                }
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    if let Some(r) = reg.realms.get(&cult.realm) {
                        cult.stage = r.stages.len().saturating_sub(1) as u8;
                    }
                    cult.progress = need;
                }
                "[DEV] Filled Qi & stage progress to Breakthrough bottleneck.".to_string()
            }
            "force_breakthrough" => {
                let reg = self.content().clone();
                let (old_realm, next_id, next_name) = {
                    let cult = self.world().get::<Cultivation>(player).ok_or("No cultivation component.")?;
                    let cur_ord = reg.realms.get(&cult.realm).map_or(0, |r| r.order);
                    let mut all: Vec<_> = reg.realms.values().collect();
                    all.sort_by_key(|r| r.order);
                    let next = all
                        .into_iter()
                        .find(|r| r.order > cur_ord)
                        .ok_or("Already at the highest realm!")?;
                    (cult.realm.clone(), next.id.clone(), next.name.clone())
                };
                let old_hp = self.world().get::<Health>(player).map_or(24, |h| h.max);
                let old_qi = self.world().get::<Qi>(player).map_or(10, |q| q.max);
                let old_atk = self.world().get::<Combat>(player).map_or(0, |c| c.damage.max);
                let old_arm = crate::items::total_armor(self.world(), player);
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.realm = next_id;
                    cult.stage = 0;
                    cult.progress = 0;
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                let new_hp = self.world().get::<Health>(player).map_or(old_hp, |h| h.max);
                let new_qi = self.world().get::<Qi>(player).map_or(old_qi, |q| q.max);
                let new_atk = self.world().get::<Combat>(player).map_or(old_atk, |c| c.damage.max);
                let new_arm = crate::items::total_armor(self.world(), player);
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = h.max;
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = q.max;
                }
                self.world_mut()
                    .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                    .push_scene(crate::scene_popups::ScenePopupData {
                        kind: "breakthrough".to_string(),
                        icon: "qi".to_string(),
                        title: format!("Breakthrough: {next_name}"),
                        subtitle: format!("Ascended from {old_realm}"),
                        flavor: "Heaven and earth roar as your shackles burst apart into crystalline light.".to_string(),
                        lines: vec![
                            format!("Max HP: {old_hp} -> {new_hp} (+{})", new_hp - old_hp),
                            format!("Max Qi: {old_qi} -> {new_qi} (+{})", new_qi - old_qi),
                            format!("Attack Power: {old_atk} -> {new_atk} (+{})", new_atk - old_atk),
                            format!("Defense / Armor: {old_arm} -> {new_arm} (+{})", new_arm - old_arm),
                        ],
                        badges: vec!["DEV Sandbox".to_string(), next_name.clone()],
                    });
                format!("[DEV] Advanced realm directly to {next_name}!")
            }
            "demo_ceremony" => {
                let kind = if matches!(arg, "qi" | "body" | "soul" | "sect") {
                    arg
                } else {
                    "qi"
                };
                let (title, sub, flavor, lines, badges) = match kind {
                    "body" => (
                        "Body Forged: 1. Sinew & Skin",
                        "Ti Xiu Tier 1 · Marrow-Fire Survived",
                        "Bone snaps and reforms with thunderous crackle as molten vitality scours away mortal weakness.",
                        vec![
                            "Max HP: 24 -> 40 (+16)".to_string(),
                            "Melee Power: 2 -> 5 (+3)".to_string(),
                            "Defense / Armor: 0 -> 2 (+2)".to_string(),
                            "Marrow-Fire Trial: -9 HP survived".to_string(),
                        ],
                        vec!["Ti Xiu".to_string(), "Body Tier 1".to_string()],
                    ),
                    "soul" => (
                        "Pure Soul Sovereign Tier 1/6",
                        "Divine Sense Ascends",
                        "Your sea of consciousness stills like mirror-jade, expanding outward past flesh and stone.",
                        vec![
                            "Soul-Force: 30 -> 48 (+18)".to_string(),
                            "Orbiting Blades: 1 -> 2 Spirit-Blades".to_string(),
                            "Divine Sense: Tier 1/6".to_string(),
                            "Sanity Stabilized: 71 -> 82 (+11)".to_string(),
                        ],
                        vec!["Pure Soul".to_string(), "Tier 1/6".to_string()],
                    ),
                    "sect" => (
                        "Inducted into Azure Cloud Sect",
                        "Outer Disciple · Sword Peak",
                        "Incense curls beneath the mountain gate bell as your name is brushed into the outer ledger.",
                        vec![
                            "Endured 3 fierce exchanges against the gate proctor (-6 HP, 1 day passed)".to_string(),
                            "Assigned Peak: Sword Peak (sword focus)".to_string(),
                            "Rule I: Obey Law-Enforcement Hall summons and uphold peak standing.".to_string(),
                            "Rule II: Earn Merit through trials, commissions, and Scripture Pavilion study.".to_string(),
                            "Granted: padded robe, blank dao-scripture jade slip".to_string(),
                        ],
                        vec!["Outer Disciple".to_string(), "Sword Peak".to_string()],
                    ),
                    _ => (
                        "Breakthrough: Body Tempering",
                        "Heaven & Earth Qi Resonate",
                        "Old bottlenecks shatter like winter ice as spiritual qi pours through every opened meridian.",
                        vec![
                            "Max HP: 24 -> 32 (+8)".to_string(),
                            "Max Qi: 10 -> 25 (+15)".to_string(),
                            "Attack Power: 2 -> 4 (+2)".to_string(),
                            "Lifespan Ceiling: ~100 years".to_string(),
                        ],
                        vec!["Qi Path".to_string(), "Body Tempering".to_string()],
                    ),
                };
                self.world_mut()
                    .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                    .push_scene(crate::scene_popups::ScenePopupData {
                        kind: if kind == "sect" { "sect_induction" } else { "breakthrough" }.to_string(),
                        icon: kind.to_string(),
                        title: title.to_string(),
                        subtitle: sub.to_string(),
                        flavor: flavor.to_string(),
                        lines,
                        badges,
                    });
                format!("[DEV] Triggered Split-Seal ceremony popup ({kind}).")
            }
            "set_rootless_peak" => {
                if let Some(mut sr) = self.world_mut().get_mut::<SpiritRoot>(player) {
                    sr.0 = "no_root".to_string();
                } else {
                    self.world_mut().entity_mut(player).insert(SpiritRoot("no_root".to_string()));
                }
                if let Some(mut grafts) = self.world_mut().get_mut::<GraftedOrgans>(player) {
                    grafts.chimera_root = None;
                }
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.realm = "body_tempering".to_string();
                    cult.stage = 8;
                    cult.progress = 36;
                }
                {
                    let mut ap = self
                        .world_mut()
                        .resource_mut::<crate::ascension_paths::AscensionPathsState>();
                    ap.tixiu.realm = crate::ascension_paths::BodyTemperingRealm::ShatterVoidBodyGod;
                    ap.tixiu.max_blood_vitality = ap.tixiu.max_blood_vitality.max(260);
                    ap.tixiu.blood_vitality = ap.tixiu.max_blood_vitality;
                    ap.tixiu.crucible_progress = ap.tixiu.crucible_progress.max(
                        crate::ascension_paths::unbound_required_crucible(ap.tixiu.unbound_flesh_tier).max(7_500),
                    );
                }
                for _ in 0..3 {
                    if self.content().items.contains_key("beast_core")
                        && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), "beast_core")
                        && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        inv.items.push(ie);
                    }
                }
                if self.world().get::<Techniques>(player).is_none() {
                    self.world_mut().entity_mut(player).insert(Techniques(Vec::new()));
                }
                if let Some(mut tech) = self.world_mut().get_mut::<Techniques>(player) {
                    for art in crate::ascension_paths::ZERO_QI_MARTIAL_ARTS {
                        let s = art.to_string();
                        if !tech.0.contains(&s) && tech.0.len() < 8 {
                            tech.0.push(s);
                        }
                    }
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = h.max;
                }
                "[DEV] Set Pure Rootless + Shatter-Void Body God (9th) + 6 Zero-Qi Martial Arts + 3 Beast Cores & 7,500 Crucible!".to_string()
            }
            "force_unbound_breakthrough" => {
                if let Some(mut sr) = self.world_mut().get_mut::<SpiritRoot>(player) {
                    sr.0 = "no_root".to_string();
                } else {
                    self.world_mut().entity_mut(player).insert(SpiritRoot("no_root".to_string()));
                }
                if let Some(mut grafts) = self.world_mut().get_mut::<GraftedOrgans>(player) {
                    grafts.chimera_root = None;
                }
                let need = {
                    let mut ap = self.world_mut().resource_mut::<crate::ascension_paths::AscensionPathsState>();
                    ap.tixiu.realm = crate::ascension_paths::BodyTemperingRealm::ShatterVoidBodyGod;
                    let rq = crate::ascension_paths::unbound_required_crucible(ap.tixiu.unbound_flesh_tier);
                    if rq > 0 {
                        ap.tixiu.crucible_progress = ap.tixiu.crucible_progress.max(rq);
                    }
                    rq
                };
                if need == 0 {
                    return Err("Already at Eternal World-Breaker Titan (Unbound Flesh IV)!".to_string());
                }
                if self.content().items.contains_key("beast_core")
                    && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), "beast_core")
                    && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                {
                    inv.items.push(ie);
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = h.max;
                }
                let out = self.ascension_path_action_inner(
                    crate::ascension_paths::AscensionPathAction::ShatterRootlessCeiling,
                    false,
                )?;
                format!("[DEV] {out}")
            }
            "grant_dantian_routes" => {
                if let Some(mut body) = self.world_mut().get_mut::<Body>(player) {
                    for part in &mut body.parts {
                        if part.id.contains("dantian") || part.name.to_lowercase().contains("dantian") {
                            part.condition = PartCondition::Severed;
                        }
                    }
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = 0;
                }
                {
                    let mut pol = self.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>();
                    if pol.enrolled_faction.is_none() {
                        pol.enrolled_faction = Some("azure_cloud_sect".to_string());
                        pol.enrolled_name = "Azure Cloud Sect".to_string();
                    }
                    pol.merit = pol.merit.max(100);
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.saturating_add(200);
                }
                for pid in ["nine_turn_nirvana_pill", "crimson_dantian_usurper_pill", "harvested_golden_core"] {
                    if self.content().items.contains_key(pid)
                        && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), pid)
                        && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        inv.items.push(ie);
                    }
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                "[DEV] Shattered Lower Dantian & granted Ti Xiu Pivot + all 3 Rebuild Routes (100 Merit + 200c + Nirvana Elixir + Usurper Pill + Plundered Core)!".to_string()
            }
            "shatter_dantian" => {
                if let Some(mut body) = self.world_mut().get_mut::<Body>(player) {
                    for part in &mut body.parts {
                        if part.id.contains("dantian") || part.name.to_lowercase().contains("dantian") {
                            part.condition = PartCondition::Severed;
                        }
                    }
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = 0;
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                "[DEV] Shattered Lower Dantian (Qi drained to 0).".to_string()
            }
            "heal_dantian" => {
                if let Some(mut body) = self.world_mut().get_mut::<Body>(player) {
                    for part in &mut body.parts {
                        if part.id.contains("dantian") || part.name.to_lowercase().contains("dantian") || part.kind == "meridian" {
                            part.condition = PartCondition::Healthy;
                        }
                    }
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = q.max;
                }
                "[DEV] Restored Lower Dantian and all 14 meridians to 100% Open!".to_string()
            }
            "spawn_workstations" => {
                let stations = [
                    "smithing_anvil",
                    "carpentry_bench",
                    "smelting_furnace",
                    "spirit_loom",
                    "alchemy_tripod",
                    "cooking_hearth",
                    "inscription_desk",
                ];
                let spots = free_nearby_tiles(self, ppos, stations.len());
                let mut placed = 0usize;
                for (st_id, pos) in stations.iter().zip(spots) {
                    if crate::furniture::spawn_furniture(self.world_mut(), st_id, None, pos, None, false, None).is_some() {
                        placed += 1;
                    }
                }
                let mats = ["timber_plank", "cut_stone_block", "metal_ingot", "spirit_iron_ore", "raw_spirit_silk", "lingzhi", "blood_ginseng"];
                let mut granted = 0usize;
                for mid in mats {
                    if self.content().items.contains_key(mid) {
                        for _ in 0..10 {
                            if let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), mid)
                                && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                            {
                                inv.items.push(ie);
                                granted += 1;
                            }
                        }
                    }
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.low_stones += 15;
                }
                format!("[DEV] Placed {placed}/7 workstations nearby, granted {granted} crafting mats & +15 Spirit Stones.")
            }
            "spawn_bazaar" => {
                let spots = free_nearby_tiles(self, ppos, 6);
                let mut placed = 0usize;
                if let Some(&sp) = spots.first()
                    && crate::furniture::spawn_furniture(self.world_mut(), "market_stall_counter", Some("ironwood"), sp, None, false, None).is_some()
                {
                    placed += 1;
                }
                let npcs = ["merchant", "herbalist", "blacksmith", "shadow_broker", "sect_elder"];
                let mut spawned = 0usize;
                for (nid, &pos) in npcs.iter().zip(spots.iter().skip(1)) {
                    if self.content().creatures.contains_key(*nid) && self.spawn_creature(nid, pos, false).is_ok() {
                        spawned += 1;
                    }
                }
                crate::commerce::restock_settlement_merchants(self.world_mut());
                format!("[DEV] Spawned {placed} Bazaar Stall + {spawned} specialist NPCs nearby (restocked!).")
            }
            "spawn_loot_ring" => {
                let drops = [
                    "cosmos_storage_ring",
                    "herb_satchel",
                    "jade_pill_gourd",
                    "minor_healing_pill",
                    "minor_healing_pill",
                    "qi_gathering_pill",
                    "qi_gathering_pill",
                    "spirit_iron_ore",
                    "spirit_iron_ore",
                    "spirit_carp",
                ];
                let mut dropped = 0usize;
                for id in drops {
                    if self.content().items.contains_key(id) && self.spawn_item(id, ppos).is_ok() {
                        dropped += 1;
                    }
                }
                format!("[DEV] Dropped {dropped} items & Storage Rings onto your tile!")
            }
            "boost_persona_heal" => {
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = h.max;
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = q.max;
                }
                if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                    ps.beauty = (ps.beauty + 12).clamp(-100, 100);
                    ps.presence = (ps.presence + 12).min(100);
                    ps.wit = (ps.wit + 12).min(100);
                    ps.constitution = (ps.constitution + 12).min(100);
                    ps.willpower = (ps.willpower + 10).min(100);
                    ps.fortune = (ps.fortune + 10).min(100);
                    ps.sanity = 100;
                    ps.hygiene = 100;
                }
                crate::persona_stats::grow_persona_stat(
                    self.world_mut(),
                    player,
                    crate::persona_stats::PersonaAttr::Fortune,
                    2,
                    "sandbox blessing",
                );
                crate::persona_stats::grow_persona_stat(
                    self.world_mut(),
                    player,
                    crate::persona_stats::PersonaAttr::Willpower,
                    2,
                    "sandbox tempering",
                );
                crate::cultivation::recompute_stats(self.world_mut(), player);
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.receive_copper_value(500);
                }
                "[DEV] Full HP/Qi/Sanity/Hygiene, Persona boosted (+floating popups!) & +500c!".to_string()
            }
            "spawn_weiya_test" => {
                let spots = free_nearby_tiles(self, ppos, 1);
                if let Some(&spot) = spots.first()
                    && let Ok(foe) = self.spawn_creature("sect_elder", spot, false)
                {
                    if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(foe) {
                        c.realm = "nascent_soul".to_string();
                        c.stage = 0;
                    }
                    self.world_mut()
                        .entity_mut(foe)
                        .remove::<NeutralAi>()
                        .insert((HostileAi, AuraStance::Unleashed));
                    crate::skills::sync_npc_skills_to_realm(self.world_mut(), foe);
                    crate::cultivation::recompute_stats(self.world_mut(), foe);
                }
                let trumps = [
                    "god_slaying_array_plate",
                    "lifespan_blood_curse_talisman",
                    "heavenfall_star_iron",
                ];
                let mut given = 0usize;
                for id in trumps {
                    if self.content().items.contains_key(id)
                        && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), id)
                        && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        inv.items.push(ie);
                        given += 1;
                    }
                }
                if self.content().items.contains_key("rusted_jian")
                    && let Some(sw) = crate::items::spawn_standard_item(self.world_mut(), "rusted_jian")
                {
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(sw) {
                        inst.grade = "immortal".to_string();
                    }
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(sw);
                        given += 1;
                    }
                }
                "[DEV] Spawned Unleashed Nascent Soul Elder + granted all 4 Weiya-piercing Trump Cards!".to_string()
                    + &format!(" ({given} items)")
            }
            "demo_skills_100" => {
                if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                    ps.wit = 95;
                }
                let spots = free_nearby_tiles(self, ppos, 2);
                if let Some(&sp) = spots.first() {
                    let _ = crate::furniture::spawn_furniture(self.world_mut(), "stone_training_lock", None, sp, None, false, None);
                }
                if let Some(&sp) = spots.get(1) {
                    let _ = crate::furniture::spawn_furniture(self.world_mut(), "ancestral_altar", None, sp, None, false, None);
                }
                if self.content().items.contains_key("jade_guqin_zither")
                    && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), "jade_guqin_zither")
                    && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                {
                    inv.items.push(ie);
                }
                crate::skills::activate_tea_incense_buff(self.world_mut(), player, 120);
                crate::skills::grant_inspiration(self.world_mut(), player, 2500);
                if let Some(mut ls) = self.world_mut().get_mut::<crate::skills::LearnedSkills>(player) {
                    for (sk, lv) in [
                        (crate::skills::SkillId::Weightlifting, 100u16),
                        (crate::skills::SkillId::ShrineFaith, 75),
                        (crate::skills::SkillId::DreamCultivation, 60),
                        (crate::skills::SkillId::GuqinMusic, 50),
                        (crate::skills::SkillId::Pickpocketing, 35),
                        (crate::skills::SkillId::Farming, 25),
                    ] {
                        ls.core.insert(sk, crate::skills::SkillProgress { level: lv, xp: 0, hinted: true });
                    }
                    ls.saint_milestones.insert(crate::skills::SkillId::Weightlifting);
                }
                let pct = crate::skills::skill_xp_multiplier_pct(self.world(), player, crate::skills::SkillId::Weightlifting);
                self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(
                    ppos,
                    "[Saint: Stone-Lock Weightlifting]".to_string(),
                    "persona",
                );
                format!("[DEV] Set 6 Life Skills (Lv.25..100 Dao Saint!), Guqin + Stone Lock + Altar, 2500 Inspiration & {pct}% XP Rate!")
            }
            "spawn_sect_trials" => {
                {
                    let mut pol = self.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>();
                    pol.enrolled_faction = None;
                    pol.enrolled_name = "Unaligned".to_string();
                    pol.expelled_from.clear();
                }
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.karma = -30;
                    c.heart_demon = c.heart_demon.max(50);
                }
                crate::weiya::set_aura_stance(self.world_mut(), player, AuraStance::Concealed);
                self.world_mut().resource_mut::<crate::tianji_scrolls::TianjiState>().mask_active = true;
                if let Some(mut ls) = self.world_mut().get_mut::<crate::skills::LearnedSkills>(player) {
                    ls.core.insert(crate::skills::SkillId::HeartCalm, crate::skills::SkillProgress { level: 8, xp: 0, hinted: true });
                    ls.core.insert(crate::skills::SkillId::BreathStealth, crate::skills::SkillProgress { level: 8, xp: 0, hinted: true });
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.receive_copper_value(100);
                }
                let spots = free_nearby_tiles(self, ppos, 4);
                let mut spawned = 0usize;
                for ((nid, fac), &pos) in [
                    ("sect_elder", "azure_cloud_sect"),
                    ("bandit_chief", "black_wind_bandits"),
                    ("monastic_abbot", "golden_bell_monastery"),
                    ("vagrant_beggar_elder", "beggars_sect"),
                ]
                .iter()
                .zip(spots.iter())
                {
                    if self.content().creatures.contains_key(*nid)
                        && let Ok(ent) = self.spawn_creature(nid, pos, false)
                    {
                        self.world_mut()
                            .entity_mut(ent)
                            .remove::<HostileAi>()
                            .insert((NeutralAi, Faction((*fac).to_string())));
                        spawned += 1;
                    }
                }
                format!("[DEV] Spawned {spawned}/4 Sect Recruiters (Azure, Black Wind, Golden Bell, Gaibang) + Concealed Aura/Mask (Karma -30)!")
            }
            "generate_mythic_atlas" => {
                let reg = self.content().clone();
                let seed = self.seed();
                let (mut grid, mut sites) = crate::worldgen::generate_world_map_sized(
                    seed,
                    "Carp Hollow",
                    crate::world_sim::SiteKind::Village,
                    "willow_ford",
                    "river_village",
                    Some("weeping_jade_caverns".to_string()),
                    &reg,
                    crate::worldgen::ContinentSize::Mythic,
                );
                for s in &mut sites {
                    s.discovered = true;
                }
                let mut facs = self.world().resource::<WorldState>().factions.clone();
                if let Some(az) = facs.get_mut("azure_cloud_sect") {
                    az.power = az.power.max(175);
                }
                if let Some(gb) = facs.get_mut("golden_bell_monastery") {
                    gb.power = gb.power.max(145);
                }
                crate::worldgen::refresh_site_footprints(&mut grid, &mut sites, Some(&facs), crate::worldgen::ContinentSize::Mythic, Some(&reg));
                let exp = grid.initial_explored(&sites);
                let mut cap_span = 1usize;
                let mut max_star = 1u8;
                for s in &sites {
                    if s.kind == crate::world_sim::SiteKind::ImperialCapital {
                        cap_span = s.tile_span();
                    }
                    max_star = max_star.max(s.danger);
                }
                let site_cnt = sites.len();
                let mut ws = self.world_mut().resource_mut::<WorldState>();
                ws.grid = grid;
                ws.sites = sites;
                ws.factions = facs;
                ws.overworld_explored = exp;
                format!("[DEV] Forged Mythic 420x260 Continent ({site_cnt} sites, {cap_span}-tile Capital, up to {max_star}★ Forbidden Grounds)! Open Shift+M Atlas.")
            }
            "warp_capital_overworld" => {
                if self.world_state().grid.width() < 400 {
                    let _ = self.dev_sandbox_action("generate_mythic_atlas", "");
                }
                let (cx, cy, cap_name) = {
                    let ws = self.world_state();
                    let cap = ws
                        .sites
                        .iter()
                        .find(|s| s.kind == crate::world_sim::SiteKind::ImperialCapital)
                        .ok_or("No Imperial Capital found on Overworld.")?;
                    (cap.x, cap.y, cap.name.clone())
                };
                if !self.in_overworld_map() {
                    let _ = self.enter_overworld_with_step(0, 0, false);
                }
                let (ow_w, ow_h) = self.world_state().ow_dims();
                let (tx, ty) = if arg == "border" {
                    (106.clamp(1, ow_w - 2), 98.clamp(1, ow_h - 2))
                } else {
                    (cx.clamp(1, ow_w - 2), (cy + 2).clamp(1, ow_h - 2))
                };
                {
                    let mut ws = self.world_mut().resource_mut::<WorldState>();
                    ws.overworld_pos = Some((tx, ty));
                    ws.in_overworld_map = true;
                }
                if let Some(player) = self.player()
                    && let Some(mut gp) = self.world_mut().get_mut::<GridPos>(player)
                {
                    *gp = GridPos::new(tx, ty);
                }
                self.refresh_vision();
                // Reveal the target compound or multi-province biome border immediately.
                let map_clone = self.tile_map().clone();
                let mut vis = self.world_mut().resource_mut::<crate::systems::PlayerVision>();
                if arg == "border" {
                    for dy in -10..=10 {
                        for dx in -15..=15 {
                            let p = GridPos::new(tx + dx, ty + dy);
                            if map_clone.in_bounds(p) {
                                vis.explored.insert(p);
                                vis.visible.insert(p);
                            }
                        }
                    }
                } else {
                    for dy in -5..=5 {
                        for dx in -5..=6 {
                            let p = GridPos::new(cx + dx, cy + dy);
                            if map_clone.in_bounds(p) {
                                vis.explored.insert(p);
                                vis.visible.insert(p);
                            }
                        }
                    }
                }
                format!("[DEV] Warped beside 3×3 {cap_name} at [{tx},{ty}] on the 420×260 Overworld (step north to South Gate & press > to enter!).")
            }
            "warp_capital_interior" => {
                self.world_mut().resource_mut::<crate::mortal_empire::MortalEmpireState>().city_gate_cleared = true;
                let cap_id = self
                    .world_state()
                    .sites
                    .iter()
                    .find(|s| s.kind == crate::world_sim::SiteKind::ImperialCapital)
                    .map(|s| s.id)
                    .ok_or("No Imperial Capital found on Overworld.")?;
                let res = self.travel_to_site(cap_id)?;
                format!("[DEV] {res}")
            }
            "warp_capital_gate" => {
                {
                    let mut emp = self.world_mut().resource_mut::<crate::mortal_empire::MortalEmpireState>();
                    emp.city_gate_cleared = false;
                    emp.palace_gate_cleared = false;
                }
                if let Some(p) = self.player()
                    && let Some(mut w) = self.world_mut().get_mut::<Wallet>(p)
                {
                    w.copper = w.copper.max(25);
                }
                let cap_id = self
                    .world_state()
                    .sites
                    .iter()
                    .find(|s| s.kind == crate::world_sim::SiteKind::ImperialCapital)
                    .map(|s| s.id)
                    .ok_or("No Imperial Capital found on Overworld.")?;
                if let Some(s) = self.world_mut().resource_mut::<WorldState>().sites.get_mut(cap_id as usize) {
                    s.snapshot = None;
                }
                let _ = self.travel_to_site(cap_id)?;
                "[DEV] Arrived outside the locked South Vermilion Gate of Jade Imperial Capital (+25c), right-click Warden/Gate for Toll or Reputation dialogue!".to_string()
            }
            "warp_grand_sect" => {
                if self.world_state().grid.width() < 400 {
                    let _ = self.dev_sandbox_action("generate_mythic_atlas", "");
                }
                let sect_id = {
                    let reg = self.content().clone();
                    let mut ws = self.world_mut().resource_mut::<WorldState>();
                    if let Some(az) = ws.factions.get_mut("azure_cloud_sect") {
                        az.power = az.power.max(180);
                    }
                    let mut grid = ws.grid.clone();
                    let mut sites = ws.sites.clone();
                    let facs = ws.factions.clone();
                    crate::worldgen::refresh_site_footprints(&mut grid, &mut sites, Some(&facs), crate::worldgen::ContinentSize::Mythic, Some(&reg));
                    ws.grid = grid;
                    ws.sites = sites;
                    let s = ws
                        .sites
                        .iter_mut()
                        .find(|s| s.biome_id == "azure_cloud_sect" || (s.kind == crate::world_sim::SiteKind::Sect && s.tile_span() >= 4))
                        .ok_or("No Grand Sect found.")?;
                    s.snapshot = None;
                    s.id
                };
                let res = self.travel_to_site(sect_id)?;
                format!("[DEV] Entered 4-tile 5-Peak Grand Sect (168×108): {res}")
            }
            "demo_skill_range" => {
                let player = self.player().ok_or("No active protagonist.")?;
                if let Some(mut techs) = self.world_mut().get_mut::<Techniques>(player) {
                    techs.0.retain(|k| k != "sword_qi");
                    techs.0.insert(0, "sword_qi".to_string());
                } else {
                    self.world_mut().entity_mut(player).insert(Techniques(vec!["sword_qi".to_string()]));
                }
                if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
                    qi.max = qi.max.max(20);
                    qi.current = qi.max;
                }
                let ppos = self.player_pos().unwrap_or(GridPos::new(5, 5));
                let target_spot = self
                    .nearest_free_cell_except(GridPos::new(ppos.x + 3, ppos.y), &[player])
                    .unwrap_or(GridPos::new(ppos.x + 3, ppos.y));
                if let Ok(foe) = self.spawn_creature("jackal_bandit", target_spot, false) {
                    self.world_mut().entity_mut(foe).remove::<NeutralAi>().insert(HostileAi);
                }
                self.refresh_vision();
                "[DEV] Loaded Sword Qi (Range 5) in slot [1] + hostile target 3 tiles east!".to_string()
            }
            "demo_trade_stall" => {
                let player = self.player().ok_or("No active protagonist.")?;
                let ppos = self.player_pos().unwrap_or(GridPos::new(5, 5));
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.max(350);
                }
                // Give player sellable items + 1 locked heirloom item to demonstrate lock safety.
                for item_id in ["blood_ginseng", "blood_ginseng", "spirit_iron_ore", "spirit_iron_ore", "lingzhi", "meat_bun", "meat_bun"] {
                    if let Some(e) = crate::items::spawn_standard_item(self.world_mut(), item_id)
                        && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        inv.items.push(e);
                    }
                }
                if let Some(heir) = crate::items::spawn_standard_item(self.world_mut(), "spirit_iron_jian") {
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(heir) {
                        inst.locked = true;
                    }
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(heir);
                    }
                }
                let counter_pos = self
                    .nearest_free_cell_except(GridPos::new(ppos.x + 1, ppos.y), &[player])
                    .unwrap_or(GridPos::new(ppos.x + 1, ppos.y));
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "market_stall_counter",
                    Some("ironwood"),
                    counter_pos,
                    None,
                    false,
                    None,
                );
                let herb_pos = self
                    .nearest_free_cell_except(GridPos::new(ppos.x + 2, ppos.y), &[player])
                    .filter(|p| *p != counter_pos)
                    .unwrap_or(GridPos::new(ppos.x, ppos.y - 1));
                let broker_pos = self
                    .nearest_free_cell_except(GridPos::new(ppos.x, ppos.y + 1), &[player])
                    .filter(|p| *p != counter_pos && *p != herb_pos)
                    .unwrap_or(GridPos::new(ppos.x - 1, ppos.y));
                if let Ok(herb) = self.spawn_creature("herbalist", herb_pos, false) {
                    self.world_mut().entity_mut(herb).insert(DisplayName("Apothecary Lin".to_string()));
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(herb) {
                        w.copper = w.copper.max(400);
                    }
                    for item_id in [
                        "minor_healing_pill",
                        "minor_healing_pill",
                        "qi_gathering_pill",
                        "qi_gathering_pill",
                        "meridian_mending_pill",
                        "blood_ginseng",
                        "spirit_iron_jian",
                        "rustic_breathing_manual",
                    ] {
                        if let Some(it) = crate::items::spawn_standard_item(self.world_mut(), item_id)
                            && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(herb)
                        {
                            inv.items.push(it);
                        }
                    }
                }
                if let Ok(broker) = self.spawn_creature("shadow_broker", broker_pos, false) {
                    self.world_mut().entity_mut(broker).insert(DisplayName("Broker Shen".to_string()));
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(broker) {
                        w.copper = w.copper.max(600);
                    }
                    for item_id in ["sealing_cage_flag", "trap_array_flag", "earth_fire_essence", "mid_spirit_stone"] {
                        if let Some(it) = crate::items::spawn_standard_item(self.world_mut(), item_id)
                            && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(broker)
                        {
                            inv.items.push(it);
                        }
                    }
                }
                self.refresh_vision();
                "[DEV] Spawned stocked Apothecary Lin behind a Market Stall Counter + Broker Shen (+350c, 7 sellables, 1 [LOCKED] sword).".to_string()
            }
            "demo_dialogue_npc" => {
                let player = self.player().ok_or("No active protagonist.")?;
                let ppos = self.player_pos().unwrap_or(GridPos::new(5, 5));
                let ep = self
                    .nearest_free_cell_except(GridPos::new(ppos.x, ppos.y - 1), &[player])
                    .unwrap_or(GridPos::new(ppos.x + 1, ppos.y));
                let bp = self
                    .nearest_free_cell_except(GridPos::new(ppos.x + 1, ppos.y), &[player])
                    .filter(|p| *p != ep)
                    .unwrap_or(GridPos::new(ppos.x - 1, ppos.y));
                if let Ok(elder) = self.spawn_creature("sect_elder", ep, false) {
                    self.world_mut().entity_mut(elder).insert(DisplayName("Elder Mu Cang".to_string()));
                    crate::social::remember(self.world_mut(), elder, player, "shared morning tea", 26, false);
                }
                if let Ok(beggar) = self.spawn_creature("villager", bp, false) {
                    self.world_mut().entity_mut(beggar).insert(DisplayName("Elder Nine-Knots (Beggar)".to_string()));
                    crate::social::remember(self.world_mut(), beggar, player, "laughed over sour rice wine", 32, false);
                }
                self.refresh_vision();
                "[DEV] Spawned Elder Mu Cang (+26 Warm) & Elder Nine-Knots Beggar (+32 Warm) adjacent for Dialogue Studio.".to_string()
            }
            "spawn_professions_lineup" => {
                let player = self.player().ok_or("No active protagonist.")?;
                let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
                let roster: [(&str, &str, &str); 8] = [
                    ("merchant", "Merchant Shen", "emerald_market"),
                    ("herbalist", "Apothecary Su", "emerald_market"),
                    ("blacksmith", "Master Smith Tie", "emerald_market"),
                    ("shadow_broker", "Shadow Broker", "emerald_market"),
                    ("monastic_abbot", "Golden Bell Abbot", "golden_bell_monastery"),
                    ("vagrant_beggar_elder", "Nine-Knot Elder", "beggars_sect"),
                    ("innkeeper", "Innkeeper Zhou", "willow_ford"),
                    ("physician", "Physician Hua", "willow_ford"),
                ];
                let mut spawned = 0usize;
                for (idx, (cid, name, fac)) in roster.iter().enumerate() {
                    let dx = (idx as i32 % 4) * 2 - 3;
                    let dy = if idx < 4 { -2 } else { 2 };
                    let desired = GridPos::new(ppos.x + dx, ppos.y + dy);
                    let spot = self
                        .nearest_free_cell_except(desired, &[player])
                        .unwrap_or(desired);
                    // Ensure walkable open tile around lineup for clean screenshot spacing.
                    if !self.tile_map().is_walkable(spot) {
                        self.world_mut().resource_mut::<crate::grid::TileMap>().set(spot, crate::grid::Tile::Floor);
                    }
                    if self.content().creatures.contains_key(*cid)
                        && let Ok(ent) = self.spawn_creature(cid, spot, false)
                    {
                        self.world_mut()
                            .entity_mut(ent)
                            .remove::<HostileAi>()
                            .insert((DisplayName((*name).to_string()), ProperName, NeutralAi, Faction((*fac).to_string())));
                        spawned += 1;
                    }
                }
                crate::commerce::restock_settlement_merchants(self.world_mut());
                self.refresh_vision();
                format!("[DEV] Spawned {spawned}/8 distinct profession NPCs around you (apparel + overhead badges).")
            }
            "demo_overworld_landmarks" => {
                if !self.world_state().in_overworld_map {
                    let _ = self.enter_overworld();
                }
                let ppos = self.player_pos().unwrap_or(GridPos::new(40, 25));
                let showcase: [(i32, i32, &str, crate::world_sim::SiteKind, &str, u8); 5] = [
                    (-4, -1, "Jade Bazaar Market", crate::world_sim::SiteKind::MarketTown, "emerald_market", 1),
                    (-2, -1, "Golden Bell Monastery", crate::world_sim::SiteKind::Sect, "golden_bell_monastery", 4),
                    (0, -1, "Nine-Knot Beggar Camp", crate::world_sim::SiteKind::Sect, "beggars_sect", 3),
                    (2, -1, "Azure Mist Secret Realm", crate::world_sim::SiteKind::SecretRealm, "wilds", 4),
                    (4, -1, "Abyssal Void Rift (9★)", crate::world_sim::SiteKind::SecretRealm, "wilds", 9),
                ];
                {
                    let mut ws = self.world_mut().resource_mut::<WorldState>();
                    let mut next_id = ws.sites.iter().map(|s| s.id).max().unwrap_or(0).saturating_add(1);
                    for (dx, dy, sname, kind, fac, danger) in showcase {
                        let tx = (ppos.x + dx).clamp(1, ws.grid.width().max(2) - 2);
                        let ty = (ppos.y + dy).clamp(1, ws.grid.height().max(2) - 2);
                        // Clear existing showcase duplicates on the exact cell.
                        ws.sites.retain(|s| !(s.x == tx && s.y == ty));
                        ws.sites.push(crate::world_sim::OverworldSite {
                            id: next_id,
                            name: sname.to_string(),
                            kind,
                            faction: fac.to_string(),
                            biome_id: "willow_ford".to_string(),
                            realm_biome: None,
                            x: tx,
                            y: ty,
                            danger,
                            prosperity: 60,
                            cleared: false,
                            active_event: None,
                            snapshot: None,
                            discovered: true,
                            procedural_tag: None,
                            gate_rung_cleared: 0,
                            footprint: Vec::new(),
                        });
                        next_id = next_id.saturating_add(1);
                    }
                }
                // Reveal a wide window around player on overworld so all 5 landmarks show crisply.
                let (w, h) = (self.tile_map().width(), self.tile_map().height());
                for dy in -6..=6 {
                    for dx in -8..=8 {
                        let gx = (ppos.x + dx).clamp(0, w - 1);
                        let gy = (ppos.y + dy).clamp(0, h - 1);
                        self.world_mut().resource_mut::<crate::systems::PlayerVision>().explored.insert(GridPos::new(gx, gy));
                    }
                }
                self.refresh_vision();
                "[DEV] Placed 5 showcase overworld landmarks (Bazaar, Monastery, Beggar Camp, Secret Realm, 9★ Forbidden Ground).".to_string()
            }
            "demo_sprite_revamp" => {
                let player = self.player().ok_or("No active protagonist.")?;
                let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
                // Carve an open 15x11 cobblestone gallery around the player for crisp screenshot inspection.
                {
                    let mut tm = self.world_mut().resource_mut::<crate::grid::TileMap>();
                    for dy in -5..=5 {
                        for dx in -7..=7 {
                            let gp = GridPos::new(ppos.x + dx, ppos.y + dy);
                            if tm.in_bounds(gp) {
                                tm.set(gp, crate::grid::Tile::Floor);
                            }
                        }
                    }
                }
                // Top row (-3): Revamped Mohist bronze_puppet, player_automaton, player_yao_beast, player_sword_spirit, player_jiangshi, elder_spirit_boar, corpse_king
                let showcase_npcs: [(i32, i32, &str, &str); 7] = [
                    (-6, -3, "bronze_puppet", "Mohist Bronze Puppet"),
                    (-4, -3, "playable_automaton", "Sundered Automaton"),
                    (-2, -3, "playable_spirit_beast", "Nine-Tail Yao Fox"),
                    (0, -3, "playable_sword_spirit", "Sword Spirit"),
                    (2, -3, "playable_jiangshi", "Yin Jiangshi"),
                    (4, -3, "elder_spirit_boar", "Spirit Boar Boss"),
                    (6, -3, "corpse_king", "Corpse King Boss"),
                ];
                for (dx, dy, cid, nm) in showcase_npcs {
                    let sp = GridPos::new(ppos.x + dx, ppos.y + dy);
                    if self.content().creatures.contains_key(cid)
                        && let Ok(ent) = self.spawn_creature(cid, sp, false)
                    {
                        self.world_mut().entity_mut(ent).remove::<HostileAi>().insert((
                            DisplayName(nm.to_string()),
                            ProperName,
                            NeutralAi,
                        ));
                    }
                }
                // Left/Right side (-1 / +1): Workstations & New Harvest/Crop Nodes
                for (dx, dy, fid, mat) in [
                    (-6, 0, "smithing_anvil", "iron"),
                    (-4, 0, "alchemy_tripod", "bronze"),
                    (-2, 0, "carved_bed", "ironwood"),
                    (2, 0, "straw_bed", "pine"),
                ] {
                    let _ = crate::furniture::spawn_furniture(
                        self.world_mut(),
                        fid,
                        Some(mat),
                        GridPos::new(ppos.x + dx, ppos.y + dy),
                        None,
                        false,
                        None,
                    );
                }
                crate::furniture::spawn_harvest_node(self.world_mut(), "timber_tree", "ironwood", "raw_timber_log", 3, GridPos::new(ppos.x + 4, ppos.y));
                crate::furniture::spawn_harvest_node(self.world_mut(), "herb_patch", "lingzhi", "lingzhi", 3, GridPos::new(ppos.x + 6, ppos.y));
                crate::furniture::spawn_harvest_node(self.world_mut(), "fishing_spot", "spirit_carp", "spirit_carp", 3, GridPos::new(ppos.x + 6, ppos.y + 2));
                crate::furniture::spawn_harvest_node(self.world_mut(), "ore_vein", "spirit_iron", "spirit_iron_ore", 3, GridPos::new(ppos.x + 4, ppos.y + 2));
                // Bottom row (+3): Dedicated newly-sprited iconic items!
                let item_row = [
                    "cosmos_storage_ring",
                    "herb_satchel",
                    "jade_pill_gourd",
                    "sword_box",
                    "heavy_iron_halberd",
                    "bodhi_prayer_beads",
                    "spirit_carp",
                    "braised_spirit_carp",
                    "ginseng_beast_broth",
                    "blood_ginseng",
                    "frost_lotus",
                    "god_slaying_array_plate",
                ];
                for (idx, iid) in item_row.iter().enumerate() {
                    let ip = GridPos::new(ppos.x - 6 + idx as i32, ppos.y + 3);
                    if self.content().items.contains_key(*iid) {
                        let _ = self.spawn_item(iid, ip);
                    }
                }
                let _ = crate::crafts::plant_crop(self.world_mut(), player, "lingzhi");
                // Move player slightly north so Spirit Crop Sprout is cleanly visible below feet.
                if let Some(mut gp) = self.world_mut().get_mut::<GridPos>(player) {
                    *gp = GridPos::new(ppos.x, ppos.y - 1);
                }
                self.refresh_vision();
                "[DEV] Spawned Sprite Revamp Gallery (Mohist Bronze Puppet, vessels, 72x72 bosses, nodes, workstations & 12 new items).".to_string()
            }
            "refresh_dungeon" => {
                let cur_biome = self.world().resource::<ActiveBiome>().0.clone();
                if let Some(mut ws) = self.world_mut().get_resource_mut::<WorldState>() {
                    for s in &mut ws.sites {
                        if s.biome_id == cur_biome {
                            s.cleared = false;
                            s.snapshot = None;
                        }
                    }
                }
                format!("[DEV] Reset clear flags for {cur_biome} dungeons so boss/floors can refresh.")
            }
            "enter_dev_arena" => {
                let already_in = self.in_dev_arena();
                let was_ow = self.in_overworld_map();
                let prev_ow_pos = self.world_state().overworld_pos;
                let (companions, saved_entities) = collect_travellers_and_despawn_rest(
                    self.world_mut(),
                    player,
                    !already_in && !was_ow,
                );
                if !already_in {
                    if was_ow {
                        self.world_mut().resource_mut::<WorldState>().in_overworld_map = false;
                        let mut st = self.world_mut().resource_mut::<DevArenaReturnState>();
                        st.in_dev_arena = true;
                        st.was_in_overworld = true;
                        st.saved_overworld_pos = prev_ow_pos;
                        st.saved_local = None;
                    } else {
                        let old_map = self.tile_map().clone();
                        let old_explored = tileset_rows(&self.world().resource::<PlayerVision>().explored, &old_map);
                        let old_surfaces = std::mem::take(&mut *self.world_mut().resource_mut::<SurfaceMap>());
                        let snap = SiteSnapshot {
                            biome: self.world().resource::<ActiveBiome>().0.clone(),
                            zone_name: self.world().resource::<ZoneName>().0.clone(),
                            dungeon: self.world().resource::<Dungeon>().clone(),
                            active_map: old_map.to_ascii(),
                            active_explored: old_explored,
                            active_entities: saved_entities,
                            active_surfaces: old_surfaces,
                        };
                        let mut st = self.world_mut().resource_mut::<DevArenaReturnState>();
                        st.in_dev_arena = true;
                        st.was_in_overworld = false;
                        st.saved_overworld_pos = None;
                        st.saved_local = Some((snap, ppos));
                    }
                } else {
                    self.world_mut().resource_mut::<SurfaceMap>().0.clear();
                }

                let map = build_dev_arena_map();
                let spawn_pos = GridPos::new(28, 19);
                {
                    let w = self.world_mut();
                    w.insert_resource(ActiveBiome("market_town".to_string()));
                    w.insert_resource(ZoneName("Dev Playtest Proving Grounds".to_string()));
                    w.insert_resource(Dungeon::default());
                    w.insert_resource(map.clone());
                    w.insert_resource(SurfaceMap::default());
                    w.insert_resource(PlayerVision::for_map(&map));
                    crate::poi_directory::reset_floor_directory(w);
                    w.entity_mut(player)
                        .remove::<crate::poi_directory::ActivePursuit>()
                        .insert((spawn_pos, AutoTravel(None), Intent(None)));
                }
                let mut taken = vec![spawn_pos];
                for comp in companions {
                    let cp = free_arena_adj(&map, spawn_pos, &taken);
                    taken.push(cp);
                    self.world_mut()
                        .entity_mut(comp)
                        .insert((cp, AutoTravel(None), Intent(None)));
                }

                // Central Courtyard: Town Directory Signpost, Bulletin Board & Biaoju Escort Desk.
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "town_directory_signpost",
                    Some("ironwood"),
                    GridPos::new(30, 18),
                    None,
                    false,
                    None,
                );
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "town_bulletin_board",
                    Some("ironwood"),
                    GridPos::new(26, 18),
                    None,
                    false,
                    None,
                );
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "biaoju_escort_desk",
                    Some("ironwood"),
                    GridPos::new(26, 20),
                    None,
                    false,
                    None,
                );

                // West Wing Doors (closed unlocked doors on walkable Tile::Floor doorways).
                for door_pos in [
                    GridPos::new(15, 14),
                    GridPos::new(15, 24),
                    GridPos::new(28, 12),
                    GridPos::new(38, 19),
                    GridPos::new(28, 26),
                ] {
                    let _ = crate::furniture::spawn_furniture(
                        self.world_mut(),
                        "wooden_door",
                        None,
                        door_pos,
                        None,
                        true,
                        None,
                    );
                }

                // West Wing NPCs: Moving Silk Merchant Shen, Apothecary Lin + Market Stall Counter, Broker Shen.
                if let Ok(silk) = self.spawn_creature("merchant", GridPos::new(9, 13), false) {
                    self.world_mut().entity_mut(silk).remove::<HostileAi>().insert((
                        DisplayName("Silk Merchant Shen".to_string()),
                        ProperName,
                        NeutralAi,
                        Faction("emerald_market".to_string()),
                        Home(GridPos::new(9, 13)),
                        NpcSchedule {
                            work_pos: GridPos::new(9, 13),
                            leisure_pos: GridPos::new(13, 19),
                            bed_pos: GridPos::new(9, 24),
                            night_watch: false,
                        },
                    ));
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(silk) {
                        w.copper = w.copper.max(500);
                    }
                }
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "market_stall_counter",
                    Some("ironwood"),
                    GridPos::new(7, 13),
                    Some("emerald_market"),
                    false,
                    None,
                );
                if let Ok(herb) = self.spawn_creature("herbalist", GridPos::new(6, 13), false) {
                    self.world_mut().entity_mut(herb).remove::<HostileAi>().insert((
                        DisplayName("Apothecary Lin".to_string()),
                        ProperName,
                        NeutralAi,
                        Faction("emerald_market".to_string()),
                        Home(GridPos::new(6, 13)),
                    ));
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(herb) {
                        w.copper = w.copper.max(400);
                    }
                    for item_id in [
                        "minor_healing_pill",
                        "minor_healing_pill",
                        "qi_gathering_pill",
                        "meridian_mending_pill",
                        "blood_ginseng",
                    ] {
                        if let Some(it) = crate::items::spawn_standard_item(self.world_mut(), item_id)
                            && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(herb)
                        {
                            inv.items.push(it);
                        }
                    }
                }
                if let Ok(broker) = self.spawn_creature("shadow_broker", GridPos::new(6, 25), false) {
                    self.world_mut().entity_mut(broker).remove::<HostileAi>().insert((
                        DisplayName("Broker Shen".to_string()),
                        ProperName,
                        NeutralAi,
                        Faction("emerald_market".to_string()),
                        Home(GridPos::new(6, 25)),
                    ));
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(broker) {
                        w.copper = w.copper.max(600);
                    }
                }

                // North Wing: 4-Ethos Sect Trials Courtyard + Badged Examiners.
                let spawn_exam = |sim: &mut Simulation, cid: &str, name: &str, fac: &str, pos: GridPos| {
                    let use_cid = if sim.content().creatures.contains_key(cid) { cid } else { "sect_elder" };
                    if let Ok(e) = sim.spawn_creature(use_cid, pos, false) {
                        let sid = sim.world().get::<StableId>(e).map(|s| s.0);
                        sim.world_mut().entity_mut(e).remove::<HostileAi>().insert((
                            DisplayName(name.to_string()),
                            ProperName,
                            NeutralAi,
                            Faction(fac.to_string()),
                            Home(pos),
                        ));
                        if let Some(s) = sid {
                            sim.world_mut()
                                .resource_mut::<crate::sect_politics::SectPoliticsState>()
                                .examiner_factions
                                .insert(s, fac.to_string());
                        }
                    }
                };
                spawn_exam(self, "sect_elder", "Gate Proctor (Azure Cloud Sect)", "azure_cloud_sect", GridPos::new(22, 6));
                for (fid, mat, fx, fy) in [
                    ("jasper_heart_mirror", "spirit_jade", 21, 4),
                    ("elemental_spirit_pillar", "limestone", 23, 4),
                    ("courtyard_step_debris", "limestone", 22, 8),
                ] {
                    let _ = crate::furniture::spawn_furniture(self.world_mut(), fid, Some(mat), GridPos::new(fx, fy), None, false, None);
                }
                if let Ok(e) = self.spawn_creature("sect_disciple", GridPos::new(24, 6), false) {
                    self.world_mut().entity_mut(e).remove::<HostileAi>().insert((
                        DisplayName("Senior Trial Disciple".to_string()),
                        ProperName,
                        NeutralAi,
                        Faction("azure_cloud_sect".to_string()),
                    ));
                }

                spawn_exam(self, "bandit_chief", "Blood-Pit Overseer (Black Wind Stronghold)", "black_wind_bandits", GridPos::new(26, 6));
                for (idx, ix) in [26, 27].into_iter().enumerate() {
                    if let Ok(e) = self.spawn_creature("jackal_bandit", GridPos::new(ix, 4), false) {
                        self.world_mut().entity_mut(e).remove::<HostileAi>().insert((
                            DisplayName(format!("Blood-Pit Initiate #{}", idx + 1)),
                            ProperName,
                            NeutralAi,
                            Faction("black_wind_bandits".to_string()),
                        ));
                    }
                }

                spawn_exam(self, "monastic_abbot", "Ordination Abbot (Golden Bell Monastery)", "golden_bell_monastery", GridPos::new(31, 6));
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "lotus_ablution_basin", Some("bronze"), GridPos::new(30, 4), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "ordination_incense_brazier", Some("bronze"), GridPos::new(32, 4), None, false, None);
                let monk_cid = if self.content().creatures.contains_key("monastic_disciple") { "monastic_disciple" } else { "sect_disciple" };
                if let Ok(e) = self.spawn_creature(monk_cid, GridPos::new(33, 6), false) {
                    self.world_mut().entity_mut(e).remove::<HostileAi>().insert((
                        DisplayName("Arhat Trial Monk".to_string()),
                        ProperName,
                        NeutralAi,
                        Faction("golden_bell_monastery".to_string()),
                    ));
                }

                spawn_exam(self, "vagrant_beggar_elder", "Nine-Knots Elder (Nine-Knot Beggars' Sect)", "beggars_sect", GridPos::new(35, 6));
                for (idx, bx) in [35, 36].into_iter().enumerate() {
                    if let Ok(e) = self.spawn_creature("villager", GridPos::new(bx, 8), false) {
                        self.world_mut().entity_mut(e).remove::<HostileAi>().insert((
                            DisplayName(format!("Market Passerby #{}", idx + 1)),
                            ProperName,
                            NeutralAi,
                            Faction("villagers".to_string()),
                        ));
                    }
                }

                // East Wing: 7 Workstations, Altar, Bed & 4 Harvestable Nodes.
                for (fid, mat, fx, fy) in [
                    ("smithing_anvil", "iron", 41, 11),
                    ("alchemy_tripod", "bronze", 44, 11),
                    ("carpentry_bench", "ironwood", 47, 11),
                    ("spirit_loom", "ironwood", 50, 11),
                    ("smelting_furnace", "limestone", 41, 15),
                    ("cooking_hearth", "limestone", 44, 15),
                    ("inscription_desk", "ironwood", 47, 15),
                    ("ancestral_altar", "spirit_jade", 41, 22),
                    ("carved_bed", "ironwood", 44, 22),
                ] {
                    let _ = crate::furniture::spawn_furniture(self.world_mut(), fid, Some(mat), GridPos::new(fx, fy), None, false, None);
                }
                crate::furniture::spawn_harvest_node(self.world_mut(), "timber_tree", "ironwood", "raw_timber_log", 5, GridPos::new(41, 26));
                crate::furniture::spawn_harvest_node(self.world_mut(), "herb_patch", "lingzhi", "lingzhi", 5, GridPos::new(43, 26));
                crate::furniture::spawn_harvest_node(self.world_mut(), "ore_vein", "spirit_iron", "spirit_iron_ore", 5, GridPos::new(45, 26));
                crate::furniture::spawn_harvest_node(self.world_mut(), "fishing_spot", "spirit_carp", "spirit_carp", 5, GridPos::new(47, 26));

                // South Wing: Walled Combat & Range Sparring Paddock (contained foes behind south door).
                let _ = self.spawn_creature("lantern_moth", GridPos::new(25, 31), false);
                let _ = self.spawn_creature("jackal_bandit", GridPos::new(31, 31), false);

                // Phase 4 Crime, Alarm Gong & Constable Post inside Central/West Courtyard edge.
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "town_alarm_gong",
                    Some("bronze"),
                    GridPos::new(24, 21),
                    Some("emerald_market"),
                    false,
                    None,
                );
                if self.content().creatures.contains_key("six_doors_catcher")
                    && let Ok(ce) = self.spawn_creature("six_doors_catcher", GridPos::new(20, 21), false)
                {
                    self.world_mut().entity_mut(ce).remove::<HostileAi>().insert((
                        DisplayName("Catcher Shen (Six-Doors)".to_string()),
                        ProperName,
                        NeutralAi,
                        Faction("emerald_market".to_string()),
                        Home(GridPos::new(20, 21)),
                    ));
                }
                if self.content().creatures.contains_key("iron_badge_constable")
                    && let Ok(ce) = self.spawn_creature("iron_badge_constable", GridPos::new(21, 22), false)
                {
                    self.world_mut().entity_mut(ce).remove::<HostileAi>().insert((
                        DisplayName("Constable Bai (Tier 2)".to_string()),
                        ProperName,
                        NeutralAi,
                        Faction("emerald_market".to_string()),
                        Home(GridPos::new(21, 22)),
                    ));
                }

                // Keep outer walled rooms fogged until walked into or revealed by the Signpost.
                reveal_central_courtyard_only(self.world_mut(), &map);
                self.refresh_vision();
                // Re-apply courtyard-only explored mask in case initial FOV radius leaked over corners.
                // (Walls and closed doors block LOS, so refresh_vision() only sees courtyard + doorways.)
                "[DEV] Entered 56×38 Dev Playtest Proving Grounds! Central Signpost ahead, West Shops/Canal, North 4-Ethos Sect Trials, East 7 Workstations & Harvest Nodes, South Sparring Paddock.".to_string()
            }
            "leave_dev_arena" => {
                if !self.in_dev_arena() {
                    return Err("Not currently inside the Dev Playtest Arena.".to_string());
                }
                let (saved_local, was_ow, saved_ow_pos) = {
                    let mut st = self.world_mut().resource_mut::<DevArenaReturnState>();
                    st.in_dev_arena = false;
                    let sl = st.saved_local.take();
                    let wo = st.was_in_overworld;
                    st.was_in_overworld = false;
                    let sp = st.saved_overworld_pos.take();
                    (sl, wo, sp)
                };
                let (companions, _) = collect_travellers_and_despawn_rest(self.world_mut(), player, false);
                self.world_mut()
                    .entity_mut(player)
                    .remove::<crate::poi_directory::ActivePursuit>();

                if was_ow {
                    if let Some((ox, oy)) = saved_ow_pos {
                        let mut ws = self.world_mut().resource_mut::<WorldState>();
                        ws.overworld_pos = Some((ox, oy));
                    }
                    let _ = self.enter_overworld_with_step(0, 0, false);
                    let ow_pos = saved_ow_pos
                        .map(|(x, y)| GridPos::new(x, y))
                        .or_else(|| self.world_state().overworld_pos.map(|(x, y)| GridPos::new(x, y)))
                        .unwrap_or(GridPos::new(1, 1));
                    self.world_mut()
                        .entity_mut(player)
                        .insert((ow_pos, AutoTravel(None), Intent(None)));
                    self.refresh_vision();
                    "[DEV] Returned to the Continental Overworld map.".to_string()
                } else if let Some((snap, prev_pos)) = saved_local {
                    let rows: Vec<&str> = snap.active_map.iter().map(String::as_str).collect();
                    let map = TileMap::from_ascii(&rows);
                    let explored = rows_to_tileset(&snap.active_explored, &map);
                    let zname = snap.zone_name.clone();
                    {
                        let w = self.world_mut();
                        w.insert_resource(ActiveBiome(snap.biome));
                        w.insert_resource(ZoneName(snap.zone_name));
                        w.insert_resource(snap.dungeon);
                        w.insert_resource(map.clone());
                        w.insert_resource(snap.active_surfaces);
                        w.insert_resource(PlayerVision::for_map(&map));
                        crate::poi_directory::reset_floor_directory(w);
                        crate::save::spawn_entities(w, &snap.active_entities);
                    }
                    self.world_mut().resource_mut::<PlayerVision>().explored = explored;
                    self.world_mut()
                        .entity_mut(player)
                        .insert((prev_pos, AutoTravel(None), Intent(None)));
                    let mut taken = vec![prev_pos];
                    for comp in companions {
                        let cp = free_arena_adj(&map, prev_pos, &taken);
                        taken.push(cp);
                        self.world_mut()
                            .entity_mut(comp)
                            .insert((cp, AutoTravel(None), Intent(None)));
                    }
                    self.refresh_vision();
                    format!("[DEV] Returned to {zname} at [{},{}].", prev_pos.x, prev_pos.y)
                } else {
                    return Err("No saved return map was found.".to_string());
                }
            }
            "reset_poi_fog" => {
                let map = self.tile_map().clone();
                crate::poi_directory::reset_floor_directory(self.world_mut());
                self.world_mut().resource_mut::<PlayerVision>().explored = TileSet::for_map(&map);
                self.refresh_vision();
                "[DEV] Reset floor fog & Town Directory reveal state (only current LOS visible).".to_string()
            }
            "demo_biaoju_ambush" => {
                self.discover_board_contracts("biaoju_desk");
                let maybe_qid = self
                    .quest_log()
                    .quests
                    .iter()
                    .find(|q| q.objective == crate::quests::QuestObjectiveKind::EscortBiaojuCaravan && q.status != crate::quests::QuestStatus::Claimed)
                    .map(|q| (q.id, q.status));
                if let Some((qid, st)) = maybe_qid
                    && st == crate::quests::QuestStatus::Available
                {
                    let _ = self.accept_quest(qid);
                }
                let res = crate::biaoju_caravan::enter_biaoju_ambush_skirmish(self)?;
                format!("[DEV] {res}")
            }
            "demo_atlas_rumors" => self.seed_demo_atlas_showcase(),
            "demo_spawn_party" => {
                let Some(player) = self.player() else {
                    return Err("No active protagonist.".to_string());
                };
                let ppos = self.player_pos().unwrap_or(GridPos::new(5, 5));
                let psid = self.world().get::<StableId>(player).map_or(0, |s| s.0);
                let pfac = self.world().get::<Faction>(player).map_or_else(|| "jianghu".to_string(), |f| f.0.clone());
                if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                    ps.presence = ps.presence.max(82);
                }
                let mut spawned = 0usize;
                for (nm, ck, doc, off) in [
                    ("Lin Yue", "sect_disciple", crate::companions::CompanionDoctrine::GuardLeader, GridPos::new(ppos.x + 1, ppos.y)),
                    ("Brother Gu", "monastic_disciple", crate::companions::CompanionDoctrine::SupportRanged, GridPos::new(ppos.x - 1, ppos.y)),
                ] {
                    let spot = self.nearest_free_cell_except(off, &[]).unwrap_or(ppos);
                    if let Ok(ce) = self.spawn_creature(ck, spot, false) {
                        self.world_mut().entity_mut(ce)
                            .remove::<(NeutralAi, Home, HostileAi)>()
                            .insert((
                                DisplayName(nm.to_string()),
                                ProperName,
                                Faction(pfac.clone()),
                                Companion { leader: psid },
                                crate::companions::CompanionOrder { doctrine: doc, auto_pill_heal: true, hold_anchor: None, bond_xp: 25, assist_cooldown_tick: 0 },
                            ));
                        if let Ok(pill) = self.spawn_item("minor_healing_pill", spot) {
                            self.world_mut().entity_mut(pill).remove::<GridPos>();
                            if let Some(mut iv) = self.world_mut().get_mut::<Inventory>(ce) {
                                iv.items.push(pill);
                            }
                        }
                        spawned += 1;
                    }
                }
                format!("[DEV] Raised Presence (82+) & recruited {spawned} companions for Party Studio testing (Shift+C).")
            }
            "demo_herb_garden" => {
                let mut spots = free_nearby_tiles(self, ppos, 4);
                let fallbacks = [
                    GridPos::new(ppos.x + 1, ppos.y),
                    GridPos::new(ppos.x - 1, ppos.y),
                    GridPos::new(ppos.x, ppos.y + 1),
                    GridPos::new(ppos.x, ppos.y - 1),
                ];
                for fb in fallbacks {
                    if spots.len() >= 4 {
                        break;
                    }
                    if self.tile_map().in_bounds(fb) && !spots.contains(&fb) {
                        self.world_mut().resource_mut::<TileMap>().set(fb, Tile::Floor);
                        spots.push(fb);
                    }
                }
                let s0 = spots[0];
                let s1 = spots[1];
                let s2 = spots[2];
                let s3 = spots[3];
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "spirit_herb_bed",
                    Some("wood"),
                    s0,
                    None,
                    false,
                    None,
                );
                *self.world_mut().get_mut::<GridPos>(player).expect("player pos") = s1;
                let _ = crate::crafts::plant_crop(self.world_mut(), player, "lingzhi");
                *self.world_mut().get_mut::<GridPos>(player).expect("player pos") = s2;
                let _ = crate::crafts::plant_crop(self.world_mut(), player, "frost_lotus");
                if let Some((ripe_e, _, _)) = self.crop_at(s2) {
                    if let Some(mut sc) = self.world_mut().get_mut::<SpiritCrop>(ripe_e) {
                        sc.growth = crate::crafts::MATURE_CROP_GROWTH;
                    }
                    let _ = crate::crafts::bloom_crop_if_ripe(self.world_mut(), ripe_e, s2, false);
                }
                *self.world_mut().get_mut::<GridPos>(player).expect("player pos") = s3;
                let _ = crate::crafts::deploy_formation(self.world_mut(), player, "wood_gathering_array");
                *self.world_mut().get_mut::<GridPos>(player).expect("player pos") = ppos;
                for sid in ["spirit_herb_seed", "lingzhi_spore_packet", "frost_lotus_seed", "mutant_lotus_seed"] {
                    if let Ok(ie) = self.spawn_item(sid, ppos) {
                        self.world_mut().entity_mut(ie).remove::<GridPos>();
                        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                            inv.items.push(ie);
                        }
                    }
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.low_stones = w.low_stones.saturating_add(5);
                }
                self.refresh_vision();
                format!(
                    "[DEV] Spawned Herb Garden: bed=[{},{}], sprout=[{},{}], ripe=[{},{}], wood_array=[{},{}].",
                    s0.x, s0.y, s1.x, s1.y, s2.x, s2.y, s3.x, s3.y
                )
            }
            "demo_mutations_deviation" => {
                let ord = self
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|c| self.content().realms.get(&c.realm))
                    .map_or(0, |r| r.order);
                if ord < 1 {
                    if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                        c.realm = "body_tempering".to_string();
                        c.stage = 0;
                    }
                    crate::cultivation::recompute_stats(self.world_mut(), player);
                }
                for mid in ["cracked_meridians", "crimson_qi_fever", "bronze_skin"] {
                    crate::cultivation::apply_mutation(self.world_mut(), player, mid);
                }
                self.world_mut().entity_mut(player).insert(QiMishap {
                    reversed_turns: 8,
                    leaky_sword_turns: 6,
                });
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.low_stones = w.low_stones.saturating_add(8);
                }
                if let Ok(pill) = self.spawn_item("jade_marrow_cleansing_pill", ppos) {
                    self.world_mut().entity_mut(pill).remove::<GridPos>();
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(pill);
                    }
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                self.refresh_vision();
                "[DEV] Applied Cracked Meridians, Blood-Qi Fever, Bronze Skin, active QiMishap, +8 Spirit Stones & 1 Detox Elixir.".to_string()
            }
            "demo_ring_soul" => {
                let ring = self.spawn_item("ancient_soul_ring", ppos).map_err(|e| format!("{e:?}"))?;
                self.world_mut().entity_mut(ring).remove::<GridPos>();
                if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(ring)
                    && let Some(ref mut rs) = inst.ring_soul
                {
                    rs.erosion = 42;
                    rs.trust = 45;
                    rs.revealed_nature = true;
                    rs.malicious = false;
                    rs.breakthrough_aid_used = false;
                    rs.historical_note = Some("Elder Mo's Jade Band; felled by Crimson Lotus Sect".to_string());
                }
                let mut equipped_ok = false;
                if let Some(mut body) = self.world_mut().get_mut::<Body>(player)
                    && let Some(slot) = body.parts.iter_mut().find(|p| p.kind == "ring" && p.equipped.is_none())
                {
                    slot.equipped = Some(ring);
                    equipped_ok = true;
                }
                if !equipped_ok
                    && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                {
                    inv.items.push(ring);
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.low_stones = w.low_stones.saturating_add(6);
                }
                if let Ok(inc) = self.spawn_item("soul_cleansing_incense", ppos) {
                    self.world_mut().entity_mut(inc).remove::<GridPos>();
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(inc);
                    }
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                self.refresh_vision();
                format!(
                    "[DEV] Equipped ancient soul-housing ring ({}, erosion 42%, trust 45%), +6 Spirit Stones & 1 Incense.",
                    if equipped_ok { "worn" } else { "in pack" }
                )
            }
            "demo_trigger_death" => {
                let Some(player) = self.player() else {
                    return Err("No active protagonist.".to_string());
                };
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.max(250);
                    w.low_stones = w.low_stones.max(8);
                }
                if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
                    hp.current = 0;
                }
                crate::systems::handle_death(self.world_mut(), player, None);
                "[DEV] Triggered protagonist death, test Death Continuity & Ten-Hall Diyu!".to_string()
            }
            "demo_enter_diyu" => {
                if !self.all_players_dead()
                    && let Some(player) = self.player()
                {
                    if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
                        hp.current = 0;
                    }
                    crate::systems::handle_death(self.world_mut(), player, None);
                }
                let res = self.enter_diyu_underworld_trial("spectral_jian")?;
                format!("[DEV] {res}")
            }
            "demo_crime_setup" => {
                let Some(player) = self.player() else {
                    return Err("No active protagonist.".to_string());
                };
                let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
                if let Some(mut sk) = self.world_mut().get_mut::<crate::skills::LearnedSkills>(player) {
                    sk.core.entry(crate::skills::SkillId::Pickpocketing).or_default().level = 22;
                    sk.core.entry(crate::skills::SkillId::BreathStealth).or_default().level = 20;
                    sk.core.entry(crate::skills::SkillId::Appraisal).or_default().level = 18;
                    sk.core.entry(crate::skills::SkillId::TalismanInscription).or_default().level = 16;
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.max(250);
                }
                for iid in ["cloth_bolt", "stone_stele_rubbing", "iron_prison_key"] {
                    if self.content().items.contains_key(iid)
                        && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), iid)
                        && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        inv.items.push(ie);
                    }
                }
                if self.content().items.contains_key("spirit_iron_jian")
                    && let Some(se) = crate::items::spawn_standard_item(self.world_mut(), "spirit_iron_jian")
                {
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(se) {
                        inst.stolen_from = Some("azure_cloud_sect".to_string());
                    }
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(se);
                    }
                }
                let gpos = self.nearest_free_cell_except(GridPos::new(ppos.x + 2, ppos.y), &[]).unwrap_or(ppos);
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "town_alarm_gong",
                    Some("bronze"),
                    gpos,
                    Some("emerald_market"),
                    false,
                    None,
                );
                let epos = self.nearest_free_cell_except(GridPos::new(ppos.x + 1, ppos.y), &[]).unwrap_or(ppos);
                if let Ok(elder) = self.spawn_creature("sect_elder", epos, false) {
                    self.world_mut().entity_mut(elder).remove::<HostileAi>().insert((
                        DisplayName("Elder Mu (Ring Mark)".to_string()),
                        ProperName,
                        NeutralAi,
                        Faction("azure_cloud_sect".to_string()),
                    ));
                    if let Some(esid) = self.world().get::<StableId>(elder).map(|s| s.0) {
                        let _ = self.case_npc_pockets_inner(esid, false);
                    }
                }
                let bpos = self.nearest_free_cell_except(GridPos::new(ppos.x - 1, ppos.y), &[]).unwrap_or(ppos);
                if let Ok(broker) = self.spawn_creature("shadow_broker", bpos, false) {
                    self.world_mut().entity_mut(broker).remove::<HostileAi>().insert((
                        DisplayName("Shadow Broker Lin (Fence)".to_string()),
                        ProperName,
                        NeutralAi,
                        Faction("emerald_market".to_string()),
                    ));
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(broker) {
                        w.copper = w.copper.max(800);
                    }
                }
                let cpos = self.nearest_free_cell_except(GridPos::new(ppos.x, ppos.y + 1), &[]).unwrap_or(ppos);
                if self.content().creatures.contains_key("six_doors_catcher")
                    && let Ok(ce) = self.spawn_creature("six_doors_catcher", cpos, false)
                {
                    self.world_mut().entity_mut(ce).remove::<HostileAi>().insert((
                        DisplayName("Catcher Shen (Six-Doors)".to_string()),
                        ProperName,
                        NeutralAi,
                        Faction("emerald_market".to_string()),
                    ));
                }
                self.refresh_vision();
                "[DEV] Spawned Alarm Gong, Elder Mu (Storage Ring), Shadow Broker Fence, Six-Doors Catcher + [Stolen] Jian, Master Key & Stele Rubbing!".to_string()
            }
            "cycle_town_alert" => {
                let key = crate::crime_justice::current_settlement_key(self.world());
                let fac = crate::crime_justice::current_settlement_faction(self.world());
                let cur = crate::crime_justice::active_alert_level(self.world());
                let next = (cur.code() + 1) % 4;
                if next == 0 {
                    crate::crime_justice::clear_settlement_warrant(self.world_mut(), &key, &fac);
                    "[DEV] Town Alert reset to Lv 0 Calm (shutters unlocked).".to_string()
                } else {
                    let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
                    crate::crime_justice::report_witnessed_crime(
                        self,
                        &fac,
                        ppos,
                        "Dev Alarm Stress Test",
                        50,
                        next,
                    )
                }
            }
            "trigger_arrest_demo" => {
                let fac = crate::crime_justice::current_settlement_faction(self.world());
                let key = crate::crime_justice::current_settlement_key(self.world());
                let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
                let _ = crate::crime_justice::report_witnessed_crime(
                    self,
                    &fac,
                    ppos,
                    "Pickpocketing Elder's Jade Ring",
                    85,
                    2,
                );
                let (gsid, gname, gtier) = self
                    .world()
                    .iter_entities()
                    .find_map(|er| {
                        let t = crate::crime_justice::constable_tier_of(&er.get::<CreatureKind>()?.0);
                        (t > 0 && er.get::<Dead>().is_none()).then(|| {
                            (
                                er.get::<StableId>().map_or(0, |s| s.0),
                                er.get::<DisplayName>().map_or_else(|| "Catcher Shen".to_string(), |d| d.0.clone()),
                                t,
                            )
                        })
                    })
                    .unwrap_or((0, "Catcher Shen (Six-Doors)".to_string(), 3));
                crate::crime_justice::queue_arrest_confrontation(
                    self,
                    gsid,
                    &gname,
                    gtier,
                    &fac,
                    &key,
                    true,
                );
                "[DEV] Triggered Tier 3 Six-Doors Arrest Confrontation (Compass Pierced Disguise!).".to_string()
            }
            "demo_phase5_profiles" => {
                let Some(player) = self.player() else {
                    return Err("No active protagonist.".to_string());
                };
                let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
                // Give player swap-candidate weapons (one in pack, one inside a Spatial Ring) + equipped starter weapon.
                let ring_opt = crate::items::spawn_standard_item(self.world_mut(), "cosmos_storage_ring");
                let ring_sid = ring_opt.and_then(|re| {
                    let sid = self.world().get::<StableId>(re).map(|s| s.0);
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(re);
                    }
                    sid
                });
                for (wid, put_in_ring) in [
                    ("spirit_iron_jian", true),
                    ("notched_dao", false),
                    ("heavy_iron_halberd", true),
                    ("padded_robe", false),
                    ("bamboo_hat", false),
                ] {
                    if self.content().items.contains_key(wid)
                        && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), wid)
                    {
                        if put_in_ring
                            && let Some(rsid) = ring_sid
                            && let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(ie)
                        {
                            inst.container_sid = Some(rsid);
                        }
                        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                            inv.items.push(ie);
                        }
                    }
                }
                // Place Bronze Vanity Mirror beside player.
                let mpos = GridPos::new(ppos.x - 1, ppos.y);
                if self.content().furniture.contains_key("bronze_vanity_mirror") {
                    let _ = crate::furniture::spawn_furniture(
                        self.world_mut(),
                        "bronze_vanity_mirror",
                        Some("bronze"),
                        mpos,
                        None,
                        false,
                        None,
                    );
                }
                // Spawn adjacent Masked Figure (masked_elder_assassin) and distant Unknown Silhouette (sect_elder).
                let masked_pos = GridPos::new(ppos.x + 1, ppos.y);
                let mut masked_sid = 0u64;
                if let Ok(me) = self.spawn_creature("masked_elder_assassin", masked_pos, false) {
                    self.world_mut()
                        .entity_mut(me)
                        .insert((DisplayName("\"Crimson-Iron Shadow\"".to_string()), NeutralAi))
                        .remove::<HostileAi>();
                    masked_sid = self.world().get::<StableId>(me).map_or(0, |s| s.0);
                }
                let far_pos = GridPos::new((ppos.x + 18).min(self.tile_map().width() - 2), ppos.y);
                let mut sil_sid = 0u64;
                if let Ok(se) = self.spawn_creature("sect_elder", far_pos, false) {
                    self.world_mut()
                        .entity_mut(se)
                        .insert((DisplayName("Mysterious Elder".to_string()), NeutralAi));
                    sil_sid = self.world().get::<StableId>(se).map_or(0, |s| s.0);
                }
                format!("[DEV] Phase 5 ready: Mirror placed, Masked={masked_sid}, Silhouette={sil_sid}, swap gear & Cosmos Ring granted.")
            }
            "demo_phase6_jianghu" => {
                let Some(player) = self.player() else {
                    return Err("No active protagonist.".to_string());
                };
                let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.max(300);
                    w.low_stones = w.low_stones.max(6);
                }
                for iid in [
                    "lingzhi",
                    "blood_ginseng",
                    "frost_lotus",
                    "wild_spirit_moss",
                    "beast_core",
                    "bloodline_essence",
                    "spirit_iron_ore",
                    "tianji_jade_scroll",
                    "thousand_faces_mask",
                    "silver_needle_roll",
                    "three_corpse_brain_pill",
                    "hundred_venom_gu_jar",
                    "venom_insect_larva",
                    "jade_guqin_zither",
                    "iron_sword",
                    "aged_spirit_wine",
                    "aged_spirit_wine",
                ] {
                    if self.content().items.contains_key(iid)
                        && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), iid)
                        && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        inv.items.push(ie);
                    }
                }
                // Bind a sample Natal Fabao, Gu worm roster & Cauldron recipe.
                {
                    let mut na = self.world_mut().resource_mut::<crate::natal_alchemy::NatalAlchemyState>();
                    if na.natal.evolution_tier == 0 {
                        na.natal.bound_name = "Azure Cloud Jian".to_string();
                        na.natal.evolution_tier = 3;
                        na.natal.dantian_nourishment = 45;
                        na.natal.spirit_name = "Qingluan Sword Spirit".to_string();
                        na.gu_rank = na.gu_rank.max(2);
                        na.buried_wines = na.buried_wines.max(2);
                    }
                    if na.gu_roster.is_empty() {
                        na.gu_roster.push(crate::gu_worms::GuWorm {
                            id: 1,
                            species: crate::gu_worms::GuSpecies::LiquorWorm,
                            rank: 1,
                            hunger_days_left: 19,
                            dormant: false,
                            injured: false,
                            in_aperture: true,
                            is_vital: true,
                        });
                        na.gu_roster.push(crate::gu_worms::GuWorm {
                            id: 2,
                            species: crate::gu_worms::GuSpecies::MoonlightGu,
                            rank: 1,
                            hunger_days_left: 24,
                            dormant: false,
                            injured: false,
                            in_aperture: false,
                            is_vital: false,
                        });
                        na.next_gu_id = 2;
                    }
                    if na.notebook.is_empty() {
                        na.notebook.push(crate::natal_alchemy::DiscoveredCauldronFormula {
                            key: "blood_ginseng|frost_lotus|lingzhi|SteadyFlame".to_string(),
                            slot_kinds: ["lingzhi".into(), "blood_ginseng".into(), "frost_lotus".into()],
                            fire: crate::natal_alchemy::CauldronFire::SteadyFlame,
                            result_item_id: "meridian_mending_pill".into(),
                            result_name: "Meridian-Mending Pill".into(),
                            harmony_score: 78,
                            times_brewed: 1,
                        });
                    }
                }
                // Sync official titles + unlock 1 heroic + 1 sticky blunder epithet + dual alias.
                crate::titles_epithets::sync_player_official_titles(self.world_mut());
                crate::titles_epithets::award_player_epithet(self.world_mut(), "silver_needle_bodhisattva");
                crate::titles_epithets::award_player_epithet(self.world_mut(), "soot_faced_pill_bomber");
                {
                    let mut tj = self.world_mut().resource_mut::<crate::tianji_scrolls::TianjiState>();
                    tj.masked_bounty = tj.masked_bounty.max(45);
                    tj.street_fame = tj.street_fame.max(30);
                }
                // Seed multi-rank Nemesis hierarchy with a Blood-Brother pair if empty.
                {
                    let mut nb = self.world_mut().resource_mut::<crate::nemesis::NemesisBoard>();
                    nb.enabled = true;
                    if nb.records.len() < 5 {
                        let base = nb.next_id.max(1);
                        let seed_defs = [
                            (base, "Xue Ba", "Iron-Fang", "bandit_chief", "black_wind_bandits", 4u8, 18u8, 72, true, Some(base + 1)),
                            (base + 1, "Hu San", "Red Sash", "masked_elder_assassin", "black_wind_bandits", 3u8, 14u8, 55, true, Some(base)),
                            (base + 2, "Gao Feng", "Nine-Fingers", "bandit", "black_wind_bandits", 2u8, 9u8, 35, true, None),
                            (base + 3, "Liu Mei", "Cold Needle", "masked_cutthroat", "black_wind_bandits", 1u8, 6u8, 0, false, None),
                            (base + 4, "Zhao Kui", "Wolf-Eye", "raider", "black_wind_bandits", 0u8, 3u8, 15, true, None),
                        ];
                        for (id, name, ep, ck, fac, rk, lv, gr, knows, bb) in seed_defs {
                            if nb.records.iter().any(|r| r.id == id) {
                                continue;
                            }
                            nb.records.push(crate::nemesis::NemesisRecord {
                                id,
                                name: name.to_string(),
                                epithet: ep.to_string(),
                                creature: ck.to_string(),
                                faction: fac.to_string(),
                                rank: rk,
                                level: lv,
                                grudge: gr,
                                personality: vec!["fierce".into()],
                                persona: Some(Persona { sex: Sex::Male, age: 24 + rk as u32 * 6 }),
                                portrait: None,
                                traits: vec![crate::nemesis::NemesisTrait::IronSkin, crate::nemesis::NemesisTrait::Reckless],
                                revealed: if knows { 1 } else { 0 },
                                scars: if rk >= 3 { vec!["jagged sword scar across the brow".into()] } else { Vec::new() },
                                history: vec![crate::world_sim::ChronicleEntry { day: 1, category: "Feud".into(), text: "Crossed blades near the Jade road.".into() }],
                                status: crate::nemesis::NemesisStatus::Active,
                                trophies: Vec::new(),
                                knows_player: knows,
                                times_beat_player: if rk >= 3 { 1 } else { 0 },
                                times_fled: if rk == 2 { 1 } else { 0 },
                                cheated_death: 0,
                                encounters: if knows { 2 } else { 0 },
                                adapted_element: if rk >= 3 { Some("Fire".into()) } else { None },
                                blood_brother: bb,
                            });
                        }
                        nb.next_id = base + 5;
                    } else {
                        if let Some(r0) = nb.records.get_mut(0) {
                            r0.knows_player = true;
                            r0.encounters = 2;
                            r0.grudge = 72;
                            r0.revealed = 1;
                        }
                        if let Some(r1) = nb.records.get_mut(1) {
                            r1.creature = "masked_elder_assassin".to_string();
                            r1.knows_player = true;
                            r1.encounters = 1;
                            r1.grudge = 48;
                            r1.revealed = 0;
                        }
                    }
                }
                // Spawn nearby NPCs & bond sample Spouse, Child Heir, and Ancestor Tablet for Clan Studio.
                let pid = self.world().get::<StableId>(player).map(|s| s.0).unwrap_or(1);
                let sp_pos = GridPos::new(ppos.x + 1, ppos.y);
                let ch_pos = GridPos::new(ppos.x, ppos.y + 1);
                if let Ok(sp_e) = self.spawn_creature("villager", sp_pos, false) {
                    self.world_mut().entity_mut(sp_e).insert((DisplayName("Su Wanqing".to_string()), ProperName, NeutralAi));
                    if let Some(sid) = self.world().get::<StableId>(sp_e).map(|s| s.0) {
                        self.bond(StableId(pid), StableId(sid), crate::social::Bond::Spouse);
                    }
                }
                if let Ok(ch_e) = self.spawn_creature("villager", ch_pos, false) {
                    self.world_mut().entity_mut(ch_e).insert((
                        DisplayName("Lin Xiaoyu".to_string()),
                        ProperName,
                        NeutralAi,
                        Persona { sex: Sex::Female, age: 16 },
                    ));
                    if let Some(sid) = self.world().get::<StableId>(ch_e).map(|s| s.0) {
                        self.bond(StableId(pid), StableId(sid), crate::social::Bond::Child);
                    }
                }
                {
                    let mut clan = self.world_mut().resource_mut::<crate::family::ClanState>();
                    if clan.name.is_empty() {
                        clan.name = "Jade-Pine Clan".to_string();
                    }
                    clan.reputation = clan.reputation.max(40);
                    if clan.ancestors.is_empty() {
                        clan.ancestors.push(crate::family::AncestorEntry {
                            id: 9901,
                            name: "Lin Zhenhai".to_string(),
                            realm: "Core Formation".to_string(),
                            age: 142,
                            cause: "ascended".to_string(),
                            epithet: "Old Patriarch · \"Iron-Pine Sword\"".to_string(),
                        });
                    }
                }
                // Populate sample Three-Corpse leash & Spirit-Ice alert for Physician Studio preview.
                {
                    let mut mm = self.world_mut().resource_mut::<crate::martial_medicine::MartialMedicineState>();
                    if mm.leashed_servants.is_empty() {
                        mm.leashed_servants.push(crate::martial_medicine::ThreeCorpseLeash {
                            victim_name: "Captive Elder Wei".to_string(),
                            victim_sid: 0,
                            days_remaining: 24,
                            obedient: true,
                        });
                    }
                    mm.bloodline_purity_pct = mm.bloodline_purity_pct.max(50);
                }
                "[DEV] Phase 6 Jianghu demo ready (Fabao, Cauldron reagents, Tianji booklet, Mask, Nemesis pyramid, Clan & Sticky Epithet)!".to_string()
            }
            "demo_phase7_studios" => {
                // Building materials + copper/stones for Architect Brush Palette.
                for (iid, cnt) in [
                    ("timber_plank", 12),
                    ("cut_stone_block", 12),
                    ("polished_jade_slab", 6),
                ] {
                    for _ in 0..cnt {
                        if let Ok(ie) = self.spawn_item(iid, ppos) {
                            self.world_mut().entity_mut(ie).remove::<GridPos>();
                            if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                                inv.items.push(ie);
                            }
                        }
                    }
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.max(300);
                    w.low_stones = w.low_stones.max(12);
                }
                // Enroll in Azure Cloud Sect + open 7-Year Grand Sect Tournament.
                {
                    let mut pol = self.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>();
                    pol.enrolled_faction = Some("azure_cloud_sect".to_string());
                    pol.enrolled_name = "Azure Cloud Sect".to_string();
                    pol.rank = crate::sect::SectRank::InnerDisciple;
                    pol.merit = pol.merit.max(120);
                    pol.trial_passed = true;
                }
                let _ = self.sect_politics_act_inner(crate::sect_politics::SectPoliticsAction::StartGrandTournament, false);
                // Seed Heart-Demon >= 25 for crimson mid-dialogue whispers.
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.heart_demon = cult.heart_demon.max(38);
                }
                // Seed Imperial Jinshi exam session.
                let _ = self.imperial_action_inner(crate::mortal_empire::ImperialAction::StartJinshiExam, false);
                // Seed active Beast Tide & Bagua Hexagram omen.
                let _ = self.ecology_action_inner(crate::ecology_phenomena::PhenomenaAction::MigrateAndCheckBeastTide(0), false);
                let _ = self.ecology_action_inner(crate::ecology_phenomena::PhenomenaAction::CastHexagramDivination(false), false);
                // Spawn one nearby speaker NPC if none is adjacent for Heart-Demon whisper testing.
                let adj = GridPos::new(ppos.x + 1, ppos.y);
                if self.tile_map().is_walkable(adj)
                    && let Ok(ne) = self.spawn_creature("merchant", adj, false)
                {
                    self.world_mut().entity_mut(ne).insert((DisplayName("Envoy Shen".to_string()), ProperName, NeutralAi));
                }
                "[DEV] Phase 7 demo ready (Architect mats, Grand Tournament, Jinshi Exam, Beast Tide, Hexagram & Heart-Demon=38)!".to_string()
            }
            "demo_phase8_ascension" => {
                // Seed nearby wild Magma Pool, Frost Vent & Nine-Earth Gravity Stele + Celestial Gate.
                crate::surfaces::place_surface(
                    self.world_mut(),
                    GridPos::new(ppos.x - 1, ppos.y),
                    crate::surfaces::SurfaceKind::MagmaPool,
                    None,
                );
                crate::surfaces::place_surface(
                    self.world_mut(),
                    GridPos::new(ppos.x + 1, ppos.y),
                    crate::surfaces::SurfaceKind::FrostVent,
                    None,
                );
                let gspot = GridPos::new(ppos.x, ppos.y - 1);
                if self.content().furniture.contains_key("nine_earth_gravity_stele") {
                    let _ = crate::furniture::spawn_furniture(
                        self.world_mut(),
                        "nine_earth_gravity_stele",
                        Some("basalt"),
                        gspot,
                        None,
                        false,
                        None,
                    );
                }
                let gate_spot = GridPos::new(ppos.x + 2, ppos.y - 1);
                if self.content().furniture.contains_key("golden_celestial_gate") {
                    let _ = crate::furniture::spawn_furniture(
                        self.world_mut(),
                        "golden_celestial_gate",
                        Some("spirit_jade"),
                        gate_spot,
                        None,
                        false,
                        None,
                    );
                }
                let mut weapon_sids = Vec::new();
                for wid in ["spirit_iron_jian", "flying_needle"] {
                    if self.content().items.contains_key(wid)
                        && let Ok(ie) = self.spawn_item(wid, ppos)
                    {
                        self.world_mut().entity_mut(ie).remove::<GridPos>();
                        if let Some(sid) = self.world().get::<StableId>(ie).map(|s| s.0) {
                            weapon_sids.push(sid);
                        }
                        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                            inv.items.push(ie);
                        }
                    }
                }
                let mut fenshen_sid = None;
                if self.content().creatures.contains_key("soul_fenshen_clone")
                    && let Ok(fe) = self.spawn_creature("soul_fenshen_clone", GridPos::new(ppos.x - 1, ppos.y + 1), false)
                {
                    fenshen_sid = self.world().get::<StableId>(fe).map(|s| s.0);
                }
                {
                    let mut ap = self.world_mut().resource_mut::<crate::ascension_paths::AscensionPathsState>();
                    ap.tixiu.realm = crate::ascension_paths::BodyTemperingRealm::DragonElephantSaint;
                    ap.tixiu.blood_vitality = 120;
                    ap.tixiu.max_blood_vitality = 140;
                    ap.tixiu.crucible_progress = 640;
                    ap.tixiu.region_tiers = [3, 5, 4, 6, 4];
                    ap.tixiu.region_exp = [25, 40, 15, 50, 30];
                    ap.tixiu.overdrive_turns = 8;
                    ap.tixiu.over_temper_streak = 2;
                    ap.tixiu.dharma_totem = crate::ascension_paths::YaoDharmaTotem::DragonElephant;
                    ap.soul.soul_tier = 6;
                    ap.soul.soul_force = 115;
                    ap.soul.max_soul_force = 140;
                    ap.soul.severings = [true, true, false];
                    ap.soul.active_severing_choice = Some(crate::ascension_paths::SoulSeveringChoice::PassionateYouQing);
                    ap.soul.active_severing_trial = Some(3);
                    ap.soul.fenshen_sid = fenshen_sid;
                    ap.soul.bound_blade_sids = weapon_sids;
                    ap.soul.telekinetic_blades = ap.soul.bound_blade_sids.len() as u8;
                }
                {
                    let mut imm = self.world_mut().resource_mut::<crate::immortal::ImmortalState>();
                    imm.celestial_gate_open = true;
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
                    hp.current = hp.max;
                }
                "[DEV] Phase 8 demo ready (Wild Crucibles, 5-Region Ti Xiu + Overdrive + Totem, Soul-Severing 3 + Bound Blades, Open Celestial Gate)!".to_string()
            }
            "demo_phase19_world_depth" => {
                // Phase 19 showcase: Thunderstorm weather, SteamFog tiles, Mountain Crane mount,
                // 50-yr buried wine jar, active Imperial Decree, Rank 3 Official, Biaoju Mercenary,
                // orbiting Artifact Spirit Avatar, and Nemesis Duel Writ alert!
                let cur_day = self.world().resource::<crate::systems::GameTime>().day() as u32;
                let ppos = self.player_pos().unwrap_or(GridPos::new(20, 15));
                {
                    let mut wd = self.world_mut().resource_mut::<crate::world_depth::WorldDepthState>();
                    wd.weather_override = Some(crate::world_depth::WeatherKind::Thunderstorm);
                    wd.active_decree = crate::world_depth::ImperialDecree::WarTaxHike;
                    wd.decree_until_day = cur_day + 25;
                    wd.nemesis_scheme_alerts = vec![
                        "Nemesis Elder Bloodfang nailed a [DUEL WRIT] onto the town Bulletin Board!".to_string(),
                    ];
                }
                crate::world_depth::register_tamed_mount(self.world_mut(), "mountain_crane", "Jade-Wing Crane");
                crate::world_depth::register_tamed_mount(self.world_mut(), "spirit_deer", "White-Antler Spirit Deer");
                let _ = self.toggle_mount("mount_mountain_crane");
                {
                    let mut emp = self.world_mut().resource_mut::<crate::mortal_empire::MortalEmpireState>();
                    emp.civil_rank = crate::mortal_empire::CivilRank::ProvincialGovernor;
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.add(CurrencyKind::CopperCash, 400);
                }
                let _ = self.hire_biaoju_mercenary(2);
                {
                    let mut hs = self.world_mut().resource_mut::<crate::furniture::HomesteadState>();
                    if hs.buried_wines.is_empty() {
                        hs.next_wine_id = 2;
                        hs.buried_wines.push(crate::furniture::BuriedWineJar {
                            id: 1,
                            label: "Cellar Jar #1 (Jade Lotus)".to_string(),
                            buried_day: cur_day.saturating_sub(520),
                            dilation_bonus_days: 0,
                        });
                    }
                }
                // Spawn SteamFog tactical smoke bank + orbiting Artifact Spirit Avatar
                for dx in [2, 3, 4] {
                    crate::surfaces::place_surface(self.world_mut(), GridPos::new(ppos.x + dx, ppos.y - 1), crate::surfaces::SurfaceKind::SteamFog, Some(40));
                }
                if let Some(mut na) = self.world_mut().get_resource_mut::<crate::natal_alchemy::NatalAlchemyState>() {
                    na.natal.evolution_tier = na.natal.evolution_tier.max(4);
                    na.natal.bound_name = "Azure Cloud Sword".to_string();
                    na.natal.spirit_name = "Frost-Wing Sword Spirit".to_string();
                    na.natal.phantom_avatar_active = true;
                }
                let snap = self.world().resource::<crate::natal_alchemy::NatalAlchemyState>().natal.clone();
                crate::natal_alchemy::spawn_artifact_avatar(self.world_mut(), player, ppos, &snap);
                let _ = crate::items::spawn_standard_item(self.world_mut(), "aged_spirit_wine").map(|we| {
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(we);
                    }
                });
                "Phase 19 World Depth showcase seeded (Thunderstorm, Crane Mount, 50yr Wine, Merc, Decree, SteamFog & Fabao Avatar).".to_string()
            }
            "demo_phase20a_non_human_world" => {
                // Phase 20A showcase: SpiritBeast protagonist, 3 discovered non-human enclaves,
                // travel straight into Ten-Thousand-Peaks Yao Court, plus a recruited Fox-Spirit
                // ally and a revealed disguised YinGhost scholar nearby.
                use crate::species::{NonHumanState, PlayableSpecies};
                let sp = PlayableSpecies::SpiritBeast;
                self.world_mut().entity_mut(player).insert((
                    NonHumanState::new(sp),
                    Appearance {
                        glyph: '@',
                        palette_index: 29,
                        sprite: Some(sp.default_sprite().to_string()),
                    },
                ));
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.add(CurrencyKind::CopperCash, 300);
                }
                let drop_pos = self.player_pos().unwrap_or_default();
                for it_id in ["beast_core", "huaxing_veil_pill", "veil_cloak_talisman"] {
                    if self.content().items.contains_key(it_id)
                        && let Ok(ie) = self.spawn_item(it_id, drop_pos)
                    {
                        if let Ok(mut iem) = self.world_mut().get_entity_mut(ie) {
                            iem.remove::<GridPos>();
                        }
                        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                            inv.items.push(ie);
                        }
                    }
                }
                for eid in ["enclave_yao_court", "enclave_ghost_town", "enclave_mohist_vault"] {
                    let _ = self.chart_non_human_enclave_rumor(eid);
                }
                let yao_site_id = self
                    .world_state()
                    .sites
                    .iter()
                    .find(|s| s.faction == "enclave_yao_court")
                    .map(|s| s.id);
                if let Some(sid) = yao_site_id {
                    let _ = self.travel_to_site_with(sid, false, false);
                }
                let ppos = self.player_pos().unwrap_or(GridPos::new(20, 15));
                let psid = self.world().get::<StableId>(player).map_or(0, |s| s.0);
                if let Some(ally_spot) = self.nearest_free_cell_except(GridPos::new(ppos.x + 1, ppos.y), &[player])
                    && let Ok(ae) = self.spawn_creature("herbalist", ally_spot, false)
                {
                    let mut nh = NonHumanState::new(PlayableSpecies::SpiritBeast);
                    nh.human_form = true;
                    self.world_mut().entity_mut(ae).remove::<NeutralAi>().insert((
                        DisplayName("Bai Ling (Fox-Kin)".to_string()),
                        nh,
                        crate::non_human_world::HiddenNonHuman { revealed: true, secret_kept: true },
                        Companion { leader: psid },
                        crate::companions::CompanionOrder::default(),
                    ));
                }
                if let Some(sch_spot) = self.nearest_free_cell_except(GridPos::new(ppos.x - 1, ppos.y), &[player])
                    && let Ok(se) = self.spawn_creature("villager", sch_spot, false)
                {
                    let mut nh = NonHumanState::new(PlayableSpecies::YinGhost);
                    nh.human_form = true;
                    self.world_mut().entity_mut(se).insert((
                        DisplayName("Scholar Gu Yin".to_string()),
                        nh,
                        crate::non_human_world::HiddenNonHuman { revealed: true, secret_kept: false },
                        NeutralAi,
                    ));
                }
                self.refresh_vision();
                "Phase 20A Non-Human Living World seeded (Yao Court Enclave, 3 charted enclaves, Fox-Kin Ally & revealed Yin-Ghost Scholar).".to_string()
            }
            "demo_phase20bc_evolution_and_nemesis" => {
                // Phase 20B/20C showcase: Flood Dragon Spirit Beast with conquered Huaxing Tribulation,
                // racial hotbar skill bound, plus 2 social Nemeses added onto the diverse 7-faction board.
                use crate::species::{NonHumanState, PlayableSpecies, YaoLineage};
                let sp = PlayableSpecies::SpiritBeast;
                let mut nh = NonHumanState::new(sp);
                nh.yao_lineage = YaoLineage::FloodDragon;
                nh.huaxing_tribulation_cleared = true;
                nh.human_form = true;
                self.world_mut().entity_mut(player).insert((
                    nh,
                    Appearance {
                        glyph: '@',
                        palette_index: 29,
                        sprite: Some(sp.default_sprite().to_string()),
                    },
                ));
                let _ = self.bind_racial_hotbar_skill();
                crate::nemesis::mint_social_nemesis(
                    self.world_mut(),
                    "Lady Lin Wanqing",
                    "sect_disciple",
                    "azure_cloud_sect",
                    62,
                    "humiliated in broken-engagement 3-year duel pact",
                );
                crate::nemesis::mint_social_nemesis(
                    self.world_mut(),
                    "Elder Huo Feng",
                    "playable_spirit_beast",
                    "enclave_yao_court",
                    54,
                    "exposed true Yao form before town guards",
                );
                crate::cultivation::recompute_stats(self.world_mut(), player);
                "Phase 20B/20C showcase seeded (Flood Dragon Yao, Huaxing cleared, racial skill bound, 9 diverse Nemeses).".to_string()
            }
            "demo_phase20d_xinmo_overhaul" => {
                use crate::ascension_paths::{AscensionPathsState, XinmoDemonSeed, XinmoHostImpulse};
                use crate::species::{NonHumanState, PlayableSpecies};
                let ppos = self.player_pos().unwrap_or_default();
                let sp = PlayableSpecies::HeartDemon;
                self.world_mut().entity_mut(player).insert((
                    NonHumanState::new(sp),
                    Appearance {
                        glyph: '@',
                        palette_index: 27,
                        sprite: Some(sp.default_sprite().to_string()),
                    },
                ));
                let _ = self.bind_racial_hotbar_skill();
                let mk_cult = |realm: &str, stage: u8| Cultivation {
                    realm: realm.to_string(),
                    stage,
                    progress: 0,
                    method: None,
                    breakthrough_aid: 0,
                    heart_demon: 0,
                    karma: 0,
                    golden_core_grade: None,
                    pill_repeats: Default::default(),
                    last_spar_day: 0,
                    last_train_day: 0,
                };
                let host_spot = self.nearest_free_cell_except(ppos.step(crate::Direction::E), &[player]).unwrap_or(ppos);
                let host_e = self.spawn_creature("sect_disciple", host_spot, false).ok();
                let mut host_sid = 0u64;
                if let Some(he) = host_e {
                    let hport = crate::portrait::build_custom_portrait(self.content(), 20204, 0, Persona { sex: Sex::Male, age: 24 }, PlayableSpecies::Human, None);
                    self.world_mut().entity_mut(he).insert((
                        DisplayName("Senior Disciple Lin Xuan".to_string()),
                        mk_cult("foundation_establishment", 2),
                        NpcSchedule { work_pos: host_spot, leisure_pos: host_spot, bed_pos: host_spot, night_watch: false },
                    ));
                    if let Some(hp) = hport {
                        self.world_mut().entity_mut(he).insert(hp);
                    }
                    host_sid = self.world().get::<StableId>(he).map_or(0, |s| s.0);
                    let _ = self.anchor_live_host_target(host_sid);
                }
                // Spawn 2 extra nearby mortal vessels for the showcase list.
                let v1_spot = self.nearest_free_cell_except(host_spot.step(crate::Direction::SE), &[player]).unwrap_or(host_spot);
                let v1_sid = if let Ok(v1) = self.spawn_creature("sect_elder", v1_spot, false) {
                    self.world_mut().entity_mut(v1).insert((
                        DisplayName("Elder Su Qing".to_string()),
                        mk_cult("core_formation", 1),
                    ));
                    self.world().get::<StableId>(v1).map_or(0, |s| s.0)
                } else {
                    0
                };
                let v2_spot = self.nearest_free_cell_except(host_spot.step(crate::Direction::SW), &[player]).unwrap_or(host_spot);
                let v2_sid = if let Ok(v2) = self.spawn_creature("merchant", v2_spot, false) {
                    self.world_mut().entity_mut(v2).insert((
                        DisplayName("Merchant Han".to_string()),
                        mk_cult("qi_condensation", 4),
                    ));
                    self.world().get::<StableId>(v2).map_or(0, |s| s.0)
                } else {
                    0
                };
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.xinmo.true_demon_name = "Night-Mirror Xinmo".to_string();
                    ap.xinmo.erosion = 72;
                    ap.xinmo.masquerade = 88;
                    ap.xinmo.host_obsession = 76;
                    ap.xinmo.whisper_impulse = XinmoHostImpulse::SeekSolitude;
                    ap.xinmo.seeded_hosts = vec![
                        XinmoDemonSeed {
                            sid: v1_sid,
                            name: "Elder Su Qing".to_string(),
                            realm: "core_formation".to_string(),
                            faction: "azure_cloud_sect".to_string(),
                            site_id: 0,
                            site_name: "Lotus Village".to_string(),
                            sprite: "sect_elder".to_string(),
                            portrait: None,
                            planted_day: 1,
                            ripeness: 65,
                            is_synthetic: v1_sid == 0,
                        },
                        XinmoDemonSeed {
                            sid: v2_sid,
                            name: "Merchant Han".to_string(),
                            realm: "qi_condensation".to_string(),
                            faction: "willow_ford".to_string(),
                            site_id: 0,
                            site_name: "Lotus Village".to_string(),
                            sprite: "merchant".to_string(),
                            portrait: None,
                            planted_day: 3,
                            ripeness: 30,
                            is_synthetic: v2_sid == 0,
                        },
                    ];
                    ap.xinmo.demon_seeds = ap.xinmo.seeded_hosts.len() as u8;
                }
                let _ = host_sid;
                crate::cultivation::recompute_stats(self.world_mut(), player);
                "Phase 20D Xinmo overhaul seeded (riding Lin Xuan, Seek Solitude, erosion 72%, 2 Demon-Seeds).".to_string()
            }
            "demo_phase21_goldmine" => {
                // Seed Sword Spirit weapon, 2 spirit stones, lightning rod flag, Gu worms, and wine jar for showcase.
                let ppos = self.player_pos().unwrap_or_default();
                let mut sword_sid = 0u64;
                if let Ok(sw) = self.spawn_item("rusted_jian", ppos) {
                    self.world_mut().entity_mut(sw).remove::<GridPos>();
                    sword_sid = self.world().get::<StableId>(sw).map_or(0, |s| s.0);
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(sw);
                    }
                }
                for _ in 0..2 {
                    if let Ok(st) = self.spawn_item("spirit_stone", ppos) {
                        self.world_mut().entity_mut(st).remove::<GridPos>();
                        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                            inv.items.push(st);
                        }
                    }
                }
                if self.content().items.contains_key("lightning_rod_flag")
                    && let Ok(flag) = self.spawn_item("lightning_rod_flag", ppos)
                {
                    self.world_mut().entity_mut(flag).remove::<GridPos>();
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(flag);
                    }
                }
                if sword_sid != 0 {
                    crate::chaos::bind_sword_spirit(self.world_mut(), sword_sid);
                    let cur_zone = self.world().resource::<crate::sim::ZoneName>().0.clone();
                    let mut cs = self.world_mut().resource_mut::<crate::chaos::ChaosState>();
                    cs.sword_spirit.jealousy = 72;
                    cs.sword_spirit.rebellious = true;
                    cs.planted_rods.push((ppos.x + 1, ppos.y));
                    cs.rods_zone = cur_zone;
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper += 80;
                }
                "Phase 21 Goldmine seeded: jealous Sword Spirit (72/100), 2 spirit stones, planted Lightning Rod + flag.".to_string()
            }
            "demo_phase22_shenanigans" => {
                // Travel to a Market Town first so open_auction() seeds a real live AuctionSession.
                if let Some(mkt_id) = self
                    .world()
                    .resource::<crate::world_sim::WorldState>()
                    .sites
                    .iter()
                    .find(|s| s.kind == crate::world_sim::SiteKind::MarketTown)
                    .map(|s| s.id)
                    && self.world().resource::<crate::world_sim::WorldState>().current_site != mkt_id
                {
                    let _ = self.travel_to_site_with(mkt_id, false, false);
                }
                let ppos = self.player_pos().unwrap_or_default();
                let psid = self.world().get::<StableId>(player).map_or(0, |s| s.0);
                // 1. Spawn an unarmed recruited companion to showcase the CompanionStudioUI Equipped Gear fix.
                let comp_pos = self.nearest_free_cell_except(ppos.step(crate::Direction::E), &[player]).unwrap_or(ppos);
                let comp_sid = if let Ok(ce) = self.spawn_creature("villager", comp_pos, false) {
                    if let Some(mut body) = self.world_mut().get_mut::<Body>(ce) {
                        for bp in &mut body.parts {
                            bp.equipped = None;
                        }
                    }
                    self.world_mut().entity_mut(ce).insert((
                        DisplayName("Brother Gu".to_string()),
                        Companion { leader: psid },
                        crate::companions::CompanionOrder {
                            doctrine: crate::companions::CompanionDoctrine::SupportRanged,
                            auto_pill_heal: true,
                            hold_anchor: None,
                            bond_xp: 25,
                            assist_cooldown_tick: 0,
                        },
                    ));
                    self.world().get::<StableId>(ce).map_or(0, |s| s.0)
                } else {
                    0
                };
                // 2. Give player a [Stolen] sword, counterfeit knife, aged wine, and thousand-faces mask.
                if let Ok(sw) = self.spawn_item("rusted_jian", ppos) {
                    self.world_mut().entity_mut(sw).remove::<GridPos>();
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(sw) {
                        inst.stolen_from = Some("azure_cloud_sect".to_string());
                    }
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(sw);
                    }
                }
                if let Ok(cf) = self.spawn_item("notched_dao", ppos) {
                    self.world_mut().entity_mut(cf).remove::<GridPos>();
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(cf) {
                        inst.counterfeit = true;
                    }
                    self.world_mut()
                        .entity_mut(cf)
                        .insert(DisplayName("Ancient Patriarch Sabre (Fake)".to_string()));
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(cf);
                    }
                }
                for iid in ["aged_spirit_wine", "thousand_faces_mask"] {
                    if self.content().items.contains_key(iid)
                        && let Ok(it) = self.spawn_item(iid, ppos)
                    {
                        self.world_mut().entity_mut(it).remove::<GridPos>();
                        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                            inv.items.push(it);
                        }
                    }
                }
                if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                    ps.hygiene = 12;
                    ps.sanity = 30;
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper += 250;
                }
                // 3. Seed an open AuctionSession + Three-Year Duel Pact + ensure active Nemesis.
                let _ = self.open_auction();
                {
                    let mut lb = self.world_mut().resource_mut::<crate::living_bonds::LivingBondsState>();
                    if lb.duel_pacts.is_empty() {
                        lb.duel_pacts.push(crate::living_bonds::ThreeYearDuelPact {
                            rival_name: "Proud Scion Wu".to_string(),
                            faction_id: "azure_cloud_sect".to_string(),
                            faction_name: "Azure Cloud Sect".to_string(),
                            due_day: 360,
                            resolved: false,
                            won: false,
                        });
                    }
                }
                let _ = self.world_mut().resource_mut::<crate::tianji_scrolls::TianjiState>();
                format!("Phase 22 Shenanigans seeded (unarmed companion sid={comp_sid}, [Stolen]+Fake gear, hygiene=12, Auction & Duel Pact).")
            }
            "demo_auction_hall" => {
                if let Some(m_id) = self
                    .world()
                    .resource::<crate::world_sim::WorldState>()
                    .sites
                    .iter()
                    .position(|s| s.kind == crate::world_sim::SiteKind::MarketTown)
                    && self.world().resource::<crate::world_sim::WorldState>().current_site != m_id as u16
                {
                    let _ = self.travel_to_site_with(m_id as u16, false, false);
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.receive_copper_value(2500);
                }
                let ppos = self.player_pos().unwrap_or(GridPos::new(1, 1));
                for _ in 0..2 {
                    if self.content().items.contains_key("aged_spirit_wine")
                        && let Ok(it) = self.spawn_item("aged_spirit_wine", ppos)
                    {
                        self.world_mut().entity_mut(it).remove::<GridPos>();
                        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                            inv.items.push(it);
                        }
                    }
                }
                let curtain_pos = self.world().iter_entities().find_map(|er| {
                    er.get::<PlacedFurniture>()
                        .is_some_and(|pf| pf.def_id == "auction_velvet_curtain")
                        .then(|| er.get::<GridPos>().copied())
                        .flatten()
                });
                if let Some(cp) = curtain_pos
                    && let Some(mut gp) = self.world_mut().get_mut::<GridPos>(player)
                {
                    *gp = cp;
                }
                match self.enter_auction_hall_inner(false) {
                    Ok(m) => m,
                    Err(e) => format!("Auction Hall demo fallback: {e}"),
                }
            }
            "demo_phase23_sandbox" => {
                let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.receive_copper_value(500);
                }
                if self.content().items.contains_key("aged_spirit_wine")
                    && let Ok(it) = self.spawn_item("aged_spirit_wine", ppos)
                {
                    self.world_mut().entity_mut(it).remove::<GridPos>();
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(it);
                    }
                }
                {
                    let mut eco = self.world_mut().resource_mut::<crate::ecology_phenomena::EcologyPhenomenaState>();
                    eco.tamed_flames = vec![
                        "Nine-Serpent Crimson Lotus Flame".to_string(),
                        "Void-Devouring Nether Bone Fire".to_string(),
                    ];
                    eco.active_flame_idx = 0;
                    eco.flame_jealousy = 50;
                    eco.ghost_market_open = true;
                }
                {
                    let mut na = self.world_mut().resource_mut::<crate::natal_alchemy::NatalAlchemyState>();
                    na.next_gu_id = na.next_gu_id.max(1) + 1;
                    let gid = na.next_gu_id;
                    na.gu_roster.push(crate::gu_worms::GuWorm {
                        id: gid,
                        species: crate::gu_worms::GuSpecies::ChainsawCentipedeGu,
                        rank: 2,
                        hunger_days_left: 20,
                        dormant: false,
                        injured: false,
                        in_aperture: true,
                        is_vital: false,
                    });
                }
                // Spawn nearby wild boar, bronze vanity mirror, and 3-tile IceSheet -> MagmaPool runway.
                let boar_pos = GridPos::new(ppos.x + 2, ppos.y);
                if self.content().creatures.contains_key("wild_boar") {
                    let _ = self.spawn_creature("wild_boar", boar_pos, false);
                }
                if self.content().furniture.contains_key("bronze_vanity_mirror") {
                    let _ = crate::furniture::spawn_furniture(
                        self.world_mut(),
                        "bronze_vanity_mirror",
                        Some("bronze"),
                        GridPos::new(ppos.x - 1, ppos.y),
                        None,
                        false,
                        None,
                    );
                }
                for dx in 1..=3 {
                    let ip = GridPos::new(ppos.x + dx, ppos.y + 2);
                    if self.tile_map().in_bounds(ip) && self.tile_map().is_walkable(ip) {
                        crate::surfaces::place_surface(
                            self.world_mut(),
                            ip,
                            crate::surfaces::SurfaceKind::IceSheet,
                            None,
                        );
                    }
                }
                let mp = GridPos::new(ppos.x + 4, ppos.y + 2);
                if self.tile_map().in_bounds(mp) && self.tile_map().is_walkable(mp) {
                    crate::surfaces::place_surface(
                        self.world_mut(),
                        mp,
                        crate::surfaces::SurfaceKind::MagmaPool,
                        None,
                    );
                }
                "Phase 23 Sandbox seeded (2 Heavenly Flames @ 50% jealousy, Rank-2 Chainsaw Centipede, wild boar, vanity mirror, IceSheet -> MagmaPool runway, Ghost Market OPEN).".to_string()
            }
            "demo_phase24_celestial" => {
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.realm = "true_immortal".to_string();
                    c.stage = 1;
                    c.method = Some("empyrean_monarch_canon".to_string());
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.add(CurrencyKind::ImmortalSpiritJade, 5);
                    w.add(CurrencyKind::CopperCash, 200);
                }
                {
                    let mut imm = self.world_mut().resource_mut::<crate::immortal::ImmortalState>();
                    imm.ascended = true;
                    imm.merit = imm.merit.max(120);
                    imm.office = Some("bimawen_cloud_stable_keeper".to_string());
                }
                self.world_mut().resource_mut::<crate::diyu_celestial::CelestialDiyuState>().incense_power = 40;
                self.world_mut().resource_mut::<crate::continuity::DiyuContinuityState>().hell_grudge_escapes = 1;
                if self.immortal_state().current_world != "jade_cloud_heaven" {
                    let _ = self.switch_plane("jade_cloud_heaven");
                }
                let p2 = self.player().unwrap_or(player);
                let ppos2 = self.player_pos().unwrap_or(GridPos::new(10, 10));
                for iid in ["counterfeit_joss_paper", "bottled_meng_po_soup", "qilin_manure_fuel"] {
                    if self.content().items.contains_key(iid)
                        && let Ok(it) = self.spawn_item(iid, ppos2)
                    {
                        self.world_mut().entity_mut(it).remove::<GridPos>();
                        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(p2) {
                            inv.items.push(it);
                        }
                    }
                }
                {
                    let mut hd = self.world_mut().resource_mut::<crate::heaven_court_depth::HeavenCourtDepthState>();
                    if hd.faith_shrines.is_empty() {
                        hd.faith_shrines.push(crate::heaven_court_depth::MortalFaithShrine {
                            site_id: 0,
                            site_name: "Willow Ford".to_string(),
                            devotees: 120,
                            crisis: Some("False-God Heresy".to_string()),
                            consecrated_day: 1,
                        });
                    }
                }
                if self.content().furniture.contains_key("ascension_dao_stele") {
                    let _ = crate::furniture::spawn_furniture(
                        self.world_mut(),
                        "ascension_dao_stele",
                        Some("spirit_jade"),
                        GridPos::new(ppos2.x + 1, ppos2.y),
                        None,
                        false,
                        None,
                    );
                }
                if self.content().creatures.contains_key("jackal_bandit")
                    && let Ok(ne) = self.spawn_creature("jackal_bandit", GridPos::new(ppos2.x + 3, ppos2.y), false)
                {
                    let nid = {
                        let mut nb = self.world_mut().resource_mut::<crate::nemesis::NemesisBoard>();
                        nb.enabled = true;
                        let id = nb.next_id.max(1);
                        nb.next_id = id + 1;
                        nb.records.push(crate::nemesis::NemesisRecord {
                            id,
                            name: "Old Rival Gao".to_string(),
                            epithet: "Grudge-Keeper".to_string(),
                            creature: "jackal_bandit".to_string(),
                            faction: "black_wind_bandits".to_string(),
                            rank: 2,
                            level: 3,
                            grudge: 70,
                            personality: Vec::new(),
                            persona: None,
                            portrait: None,
                            traits: Vec::new(),
                            revealed: 0,
                            scars: Vec::new(),
                            history: Vec::new(),
                            status: crate::nemesis::NemesisStatus::Active,
                            trophies: Vec::new(),
                            knows_player: true,
                            times_beat_player: 0,
                            times_fled: 0,
                            cheated_death: 0,
                            encounters: 1,
                            adapted_element: None,
                            blood_brother: None,
                        });
                        id
                    };
                    self.world_mut()
                        .entity_mut(ne)
                        .insert((DisplayName("Old Rival Gao".to_string()), ProperName, crate::nemesis::NemesisMark(nid)));
                }
                "Phase 24 Celestial Sandbox seeded (Bimawen office, Jade Cloud Heaven, False-God shrine, Ascension Stele, Joss Paper, Meng Po Soup, Qilin Manure, Legally-Dead tax exempt, active Nemesis).".to_string()
            }
            "demo_part7_wacky" => {
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.receive_copper_value(300);
                    w.add(CurrencyKind::SpiritStone, 3);
                }
                for iid in ["bamboo_hat", "bamboo_hat", "spirit_umbrella", "spirit_umbrella", "cursed_estate_box"] {
                    if let Some(it) = crate::items::spawn_standard_item(self.world_mut(), iid)
                        && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        inv.items.push(it);
                    }
                }
                let day = self.world().resource::<crate::systems::GameTime>().day() as u32;
                {
                    let mut wm = self.world_mut().resource_mut::<crate::wacky_mini::WackyMiniState>();
                    wm.mlm_active = true;
                    wm.mlm_rank = 1;
                    wm.mlm_direct_recruits = vec![
                        "Gullible Cousin Zhou".to_string(),
                        "Sleepy Outer Disciple Lin".to_string(),
                    ];
                    wm.mlm_downline_cousins = 3;
                    wm.mlm_heat = 28;
                    wm.mlm_last_log = "2 direct recruits + 3 cousins awaiting daily Qi tithe.".to_string();
                    wm.haunted_inn_active = true;
                    wm.haunted_inn_step = 0;
                    wm.haunted_inn_rules = vec![
                        "Rule 1: Do not answer if someone calls your name twice after midnight.".to_string(),
                        "Rule 2: Leave one rice bowl outside Room 4 before snuffing the lamp.".to_string(),
                        "Rule 3: Never look at the innkeeper's shadow when pouring tea.".to_string(),
                    ];
                    wm.haunted_inn_last_log = "Candle flickering inside Room 4.".to_string();
                    wm.tabloid_recent_hooks.push((
                        "cauldron_boom".to_string(),
                        "Soaked cultivators hoard bamboo hats ahead of rumored thunderstorm!".to_string(),
                    ));
                }
                crate::wacky_mini::publish_tabloid_issue(self.world_mut(), day.max(1));
                let kind = match arg {
                    "beggar" => crate::wacky_mini::WorldEventKind::OldBeggarScam,
                    "mlm" => crate::wacky_mini::WorldEventKind::MlmPitch,
                    "tabloid" => crate::wacky_mini::WorldEventKind::TabloidHawker,
                    "bookie" => crate::wacky_mini::WorldEventKind::WeatherBookie,
                    "umbrella" => crate::wacky_mini::WorldEventKind::UmbrellaFrenzy,
                    _ => crate::wacky_mini::WorldEventKind::HauntedInnArrival,
                };
                self.world_mut().resource_mut::<crate::wacky_mini::WackyMiniState>().pending_event = None;
                let _ = crate::wacky_mini::trigger_specific_world_event(self.world_mut(), kind);
                format!("Phase 25 (Part VII) organic encounter queued ({kind:?}) with 300c, 3 stones, rain gear, and estate box!")
            }
            "demo_phase9_heaven" => {
                // Elevate player to True Immortal, seed ascended kin, faith shrines, merit, and switch to Jade Cloud Heaven.
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.realm = "true_immortal".to_string();
                    c.stage = 1;
                    c.method = Some("empyrean_monarch_canon".to_string());
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.add(CurrencyKind::ImmortalSpiritJade, 10);
                }
                {
                    let mut imm = self.world_mut().resource_mut::<crate::immortal::ImmortalState>();
                    imm.ascended = true;
                    imm.merit += 180;
                    if imm.ascended_kin.is_empty() {
                        imm.ascended_kin.push(crate::immortal::AscendedKin {
                            name: "Su Qingwan".to_string(),
                            relation: "Sworn Companion".to_string(),
                            origin_faction: "azure_cloud_sect".to_string(),
                            world_id: "jade_cloud_heaven".to_string(),
                            realm: "true_immortal".to_string(),
                            ascended_mortal_day: 42,
                        });
                    }
                }
                {
                    let mut cd = self.world_mut().resource_mut::<crate::diyu_celestial::CelestialDiyuState>();
                    cd.incense_power += 60;
                    cd.faith_fiefdoms = 2;
                }
                {
                    let mut hd = self.world_mut().resource_mut::<crate::heaven_court_depth::HeavenCourtDepthState>();
                    if hd.faith_shrines.is_empty() {
                        hd.faith_shrines.push(crate::heaven_court_depth::MortalFaithShrine {
                            site_id: 0,
                            site_name: "Willow River Village".to_string(),
                            devotees: 340,
                            crisis: None,
                            consecrated_day: 1,
                        });
                        hd.faith_shrines.push(crate::heaven_court_depth::MortalFaithShrine {
                            site_id: 1,
                            site_name: "Lantern Market Town".to_string(),
                            devotees: 520,
                            crisis: Some("Bandit Tribute Raid".to_string()),
                            consecrated_day: 5,
                        });
                    }
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
                    hp.current = hp.max;
                }
                let _ = self.switch_plane("jade_cloud_heaven");
                "[DEV] Phase 9A Heaven demo ready (Jade Cloud Continent, 16 Mystical Clans, Faith Shrines, Merit 180, 10 Immortal Jade)!".to_string()
            }
            "demo_phase9b_sprites" => {
                // Carve a clean 14x10 clearing around the player to showcase all new 48x48 & 96x96 sprites.
                let (mw, mh) = (self.tile_map().width(), self.tile_map().height());
                for dy in -5..=4 {
                    for dx in -8..=7 {
                        let gx = (ppos.x + dx).clamp(1, mw - 2);
                        let gy = (ppos.y + dy).clamp(1, mh - 2);
                        self.world_mut()
                            .resource_mut::<crate::grid::TileMap>()
                            .set(GridPos::new(gx, gy), crate::grid::Tile::Floor);
                    }
                }
                for (fid, dx, dy) in [
                    ("golden_celestial_gate", -5, -2),
                    ("immortal_ascension_pool", -3, -2),
                    ("yaochi_peach_tree", -1, -2),
                    ("bagua_pill_furnace", 1, -2),
                ] {
                    if self.content().furniture.contains_key(fid) {
                        let _ = crate::furniture::spawn_furniture(
                            self.world_mut(),
                            fid,
                            Some("spirit_jade"),
                            GridPos::new((ppos.x + dx).clamp(1, mw - 2), (ppos.y + dy).clamp(1, mh - 2)),
                            None,
                            false,
                            None,
                        );
                    }
                }
                for (cid, dx, dy, is_2x2) in [
                    ("tianbing_guard", 3, -2, false),
                    ("jade_sovereign_haotian", 5, -2, false),
                    ("star_iron_void_behemoth", -7, 1, true),
                    ("primordial_jade_horn_dragon", -4, 1, true),
                    ("nine_plume_astral_roc", 2, 1, true),
                    ("abyssal_nether_qilin", 5, 1, true),
                ] {
                    let sp = GridPos::new((ppos.x + dx).clamp(1, mw - 3), (ppos.y + dy).clamp(1, mh - 3));
                    if self.content().creatures.contains_key(cid)
                        && let Ok(ce) = self.spawn_creature(cid, sp, false)
                    {
                        let mut em = self.world_mut().entity_mut(ce);
                        em.remove::<HostileAi>();
                        em.insert((NeutralAi, Faction("jianghu".to_string())));
                        if is_2x2 {
                            em.insert(MultiTileFootprint::TWO_BY_TWO);
                        }
                    }
                }
                self.refresh_vision();
                "[DEV] Phase 9B Sprite Showcase ready (6x 48x48 + 96x96 2x2 bosses)!".to_string()
            }
            "demo_gear_overhaul" => {
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.realm = "immortal_monarch".to_string();
                    c.stage = 0;
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                let (mw, mh) = (self.tile_map().width(), self.tile_map().height());
                for dy in -4..=4 {
                    for dx in -6..=6 {
                        let gx = (ppos.x + dx).clamp(1, mw - 2);
                        let gy = (ppos.y + dy).clamp(1, mh - 2);
                        self.world_mut()
                            .resource_mut::<crate::grid::TileMap>()
                            .set(GridPos::new(gx, gy), crate::grid::Tile::Floor);
                    }
                }
                let p_sid = self.world().get::<StableId>(player).map_or(0, |s| s.0);
                // Clear existing starter gear into inventory or remove so showcase loadout sits cleanly.
                let old_eq: Vec<Entity> = self
                    .world_mut()
                    .get_mut::<Body>(player)
                    .map(|mut b| b.parts.iter_mut().filter_map(|p| p.equipped.take()).collect())
                    .unwrap_or_default();
                for oe in old_eq {
                    if let Ok(ent) = self.world_mut().get_entity_mut(oe) {
                        ent.despawn();
                    }
                }
                let equip_showcase = |sim: &mut Simulation, id: &str, ref_lv: u8, encs: &[&str], socks: &[&str], bind: bool| {
                    if let Some(it) = crate::items::spawn_standard_item(sim.world_mut(), id) {
                        if let Some(mut inst) = sim.world_mut().get_mut::<ItemInstance>(it) {
                            inst.refinement = ref_lv;
                            for e in encs {
                                inst.enchantments.push((*e).to_string());
                            }
                            for s in socks {
                                inst.sockets.push((*s).to_string());
                            }
                            if bind {
                                inst.bound_to = Some(p_sid);
                            }
                        }
                        if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(player) {
                            inv.items.push(it);
                        }
                        sim.submit(Action::Equip(it));
                        sim.advance_until_input();
                    }
                };
                equip_showcase(
                    self,
                    "haotian_celestial_jian",
                    5,
                    &["celestial_emperor_edict", "nine_heavens_thunder"],
                    &["primordial_dragon_pearl", "immortal_spirit_jade"],
                    true,
                );
                equip_showcase(self, "phoenix_plume_fan", 3, &["phoenix_nirvana_brand"], &[], false);
                equip_showcase(self, "celestial_jade_diadem", 3, &["vajra_indestructible"], &[], false);
                equip_showcase(self, "empyrean_cloud_armor", 4, &["dantian_reservoir_seal"], &["immortal_spirit_jade"], false);
                equip_showcase(self, "celestial_gold_vambraces", 2, &[], &[], false);
                equip_showcase(self, "dragon_claw_armguards", 2, &[], &[], false);
                equip_showcase(self, "qilin_scale_greaves", 2, &[], &[], false);
                equip_showcase(self, "nine_heavens_tread_boots", 2, &[], &[], false);
                equip_showcase(self, "haotian_jade_seal_sash", 3, &[], &[], false);
                equip_showcase(self, "empyrean_dao_sovereign_ring", 2, &[], &[], false);
                equip_showcase(self, "primordial_dragon_band", 2, &[], &[], false);

                crate::cultivation::recompute_stats(self.world_mut(), player);
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = h.max;
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = q.max;
                }
                for cid in [
                    "demon_sovereign_dao",
                    "yama_soul_judge_staff",
                    "void_behemoth_gauntlets",
                    "green_jade_dog_staff",
                    "azure_cloud_jian",
                    "frost_jade_jian",
                    "dragon_scale_war_robe",
                    "astral_roc_feather_boots",
                    "thunder_marrow_ring",
                    "jade_clarity_pendant",
                ] {
                    if let Some(it) = crate::items::spawn_standard_item(self.world_mut(), cid)
                        && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        inv.items.push(it);
                    }
                }
                let rows: [(i32, &[&str]); 4] = [
                    (-3, &["haotian_celestial_jian", "nine_heavens_immortal_jian", "starfall_heaven_jian", "frost_jade_jian", "azure_cloud_jian", "demon_sovereign_dao", "asura_cleaver_dao", "black_wind_blood_dao", "marshal_heaven_halberd", "imperial_dragon_spear"]),
                    (-2, &["void_behemoth_gauntlets", "iron_palm_bracer_claws", "vajra_copper_gauntlets", "yama_soul_judge_staff", "green_jade_dog_staff", "arhat_zen_staff", "phoenix_plume_fan", "iron_rib_scholar_fan", "immortal_sword_pin_needles", "starlight_flying_needles"]),
                    (2, &["celestial_jade_diadem", "primordial_dragon_crown", "yama_nether_crown", "empyrean_cloud_armor", "dragon_scale_war_robe", "nether_soul_shroud", "azure_cloud_dao_robe", "monastic_kasaya_robe", "celestial_gold_vambraces", "dragon_claw_armguards"]),
                    (3, &["qilin_scale_greaves", "vajra_bronze_greaves", "nine_heavens_tread_boots", "astral_roc_feather_boots", "cloud_step_boots", "haotian_jade_seal_sash", "dragon_pearl_waist_jade", "yama_karma_mirror_belt", "empyrean_dao_sovereign_ring", "primordial_dragon_band"]),
                ];
                for (dy, ids) in rows {
                    let start_x = -(ids.len() as i32 / 2);
                    for (i, id) in ids.iter().enumerate() {
                        let gx = (ppos.x + start_x + i as i32).clamp(1, mw - 2);
                        let gy = (ppos.y + dy).clamp(1, mh - 2);
                        if let Some(it) = crate::items::spawn_standard_item(self.world_mut(), id) {
                            crate::items::place_on_ground(self.world_mut(), it, GridPos::new(gx, gy));
                        }
                    }
                }
                self.refresh_vision();
                "[DEV] Gear Overhaul showcase ready (11 slots equipped, 40 relics displayed)!".to_string()
            }
            "demo_v053_martial_choreography" => {
                let psid = self.world().get::<StableId>(player).map(|s| s.0).unwrap_or(0);
                // Equip & blood-bind an Azure Cloud Jian so the orbiting flying sword projects immediately.
                if let Some(jian) = crate::items::spawn_standard_item(self.world_mut(), "azure_cloud_jian") {
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(jian) {
                        inst.bound_to = Some(psid);
                        inst.refinement = inst.refinement.max(3);
                    }
                    let arm_idx = self.world().get::<Body>(player).and_then(|b| {
                        b.parts.iter().position(|p| !p.internal && matches!(p.kind.as_str(), "hand" | "arm"))
                    });
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(jian);
                    }
                    if let Some(slot) = arm_idx {
                        crate::items::handle_equipped(self.world_mut(), player, jian, slot);
                    }
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.max = q.max.max(60);
                    q.current = q.max;
                }
                {
                    let mut mc = self
                        .world_mut()
                        .get::<crate::martial_arts::MartialChoreography>(player)
                        .cloned()
                        .unwrap_or_default();
                    mc.stance = crate::martial_arts::MartialStance::Still;
                    mc.still_draw_charges = 2;
                    mc.intent_exp.insert(crate::martial_arts::WeaponIntentKind::Sword, 110);
                    mc.intent_exp.insert(crate::martial_arts::WeaponIntentKind::Fist, 42);
                    self.world_mut().entity_mut(player).insert(mc);
                }
                if let Some(mut sk) = self.world_mut().get_mut::<crate::skills::LearnedSkills>(player) {
                    sk.core.entry(crate::skills::SkillId::QinggongLightness).or_default().level = 5;
                    sk.core.entry(crate::skills::SkillId::Swordplay).or_default().level = 12;
                }
                // Place a short timber fence and lotus pond near the player for Qinggong showcase.
                {
                    let mut map = self.world_mut().resource_mut::<TileMap>();
                    for dx in 2..=4 {
                        let fp = GridPos::new(ppos.x + dx, ppos.y - 2);
                        if map.in_bounds(fp) {
                            map.set(fp, Tile::TimberFence);
                        }
                    }
                    for dx in -4..=-2 {
                        let wp = GridPos::new(ppos.x + dx, ppos.y + 1);
                        if map.in_bounds(wp) {
                            map.set(wp, Tile::LotusPond);
                        }
                    }
                    for dx in -2..=2 {
                        for dy in -1..=0 {
                            let cp = GridPos::new(ppos.x + dx, ppos.y + dy);
                            if map.in_bounds(cp) && !map.is_walkable(cp) {
                                map.set(cp, Tile::Floor);
                            }
                        }
                    }
                }
                // Spawn 2 sparring bandits with clear intent badges (`brace` and `aim`).
                let b1_pos = GridPos::new(ppos.x + 2, ppos.y);
                if let Ok(b1) = self.spawn_creature("jackal_bandit", b1_pos, false) {
                    self.world_mut().entity_mut(b1).insert(TacticalState {
                        intent: Some(EnemyIntentKind::Brace),
                        braced_turns: 2,
                        ..Default::default()
                    });
                }
                let b2_pos = GridPos::new(ppos.x - 3, ppos.y - 2);
                if let Ok(b2) = self.spawn_creature("jackal_bandit", b2_pos, false) {
                    self.world_mut().entity_mut(b2).insert(TacticalState {
                        intent: Some(EnemyIntentKind::Aim),
                        intent_target: Some(ppos),
                        ..Default::default()
                    });
                }
                self.refresh_vision();
                "[DEV] Phase 1 Martial Choreography showcase ready (Orbiting Sword II, Qinggong, Brace & Aim foes)!".to_string()
            }
            "demo_v053_phase2_rainy_inn" => {
                // Set rainstorm at dusk so rain streaks, warm lanterns, and nocturnal "inn" music shine.
                {
                    let mut gt = self.world_mut().resource_mut::<crate::systems::GameTime>();
                    let day_ticks = crate::systems::TICKS_PER_DAY;
                    gt.ticks = (gt.ticks / day_ticks) * day_ticks + (day_ticks * 19) / 24;
                }
                self.world_mut()
                    .resource_mut::<crate::world_depth::WorldDepthState>()
                    .weather_override = Some(crate::world_depth::WeatherKind::Rainstorm);
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.receive_copper_value(250);
                }
                // Clear a cozy 11x7 timber-floored inn interior centered around ppos.
                {
                    let mut map = self.world_mut().resource_mut::<TileMap>();
                    for dy in -3..=3 {
                        for dx in -5..=5 {
                            let tp = GridPos::new(ppos.x + dx, ppos.y + dy);
                            if map.in_bounds(tp) {
                                let is_border = dx == -5 || dx == 5 || dy == -3 || dy == 3;
                                map.set(tp, if is_border && !(dy == 3 && dx == 0) { Tile::Wall } else { Tile::Floor });
                            }
                        }
                    }
                }
                // Remove old blocking creatures/props inside the showcase room for clean composition.
                let old_ents: Vec<Entity> = self
                    .world()
                    .iter_entities()
                    .filter_map(|er| {
                        if er.id() == player {
                            return None;
                        }
                        let p = er.get::<GridPos>().copied()?;
                        ((p.x - ppos.x).abs() <= 4 && (p.y - ppos.y).abs() <= 2
                            && (er.contains::<PlacedFurniture>() || er.contains::<CreatureKind>()))
                        .then_some(er.id())
                    })
                    .collect();
                for oe in old_ents {
                    if self.world().get_entity(oe).is_ok() {
                        let _ = self.world_mut().despawn(oe);
                    }
                }
                // Place authentic Rainy Inn theater props.
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "teahouse_rumor_table", Some("bamboo"), GridPos::new(ppos.x + 1, ppos.y), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "storyteller_drum_stand", Some("ironwood"), GridPos::new(ppos.x - 2, ppos.y - 1), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "tavern_stool", Some("ironwood"), GridPos::new(ppos.x, ppos.y + 1), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "tavern_stool", Some("ironwood"), GridPos::new(ppos.x + 2, ppos.y + 1), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "clay_wine_jar", Some("stone"), GridPos::new(ppos.x + 1, ppos.y - 1), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "clay_wine_jar", Some("stone"), GridPos::new(ppos.x - 3, ppos.y + 1), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(ppos.x - 1, ppos.y - 1), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(ppos.x + 3, ppos.y - 1), None, false, None);
                // Place Storyteller, Innkeeper, a seated patron, and 2 rowdy ruffians in hurl range.
                if let Ok(st) = self.spawn_creature("storyteller", GridPos::new(ppos.x - 2, ppos.y - 2), false) {
                    self.world_mut().entity_mut(st).insert(Home(GridPos::new(ppos.x - 2, ppos.y - 2)));
                }
                if let Ok(ik) = self.spawn_creature("innkeeper", GridPos::new(ppos.x + 2, ppos.y - 2), false) {
                    self.world_mut().entity_mut(ik).insert(Home(GridPos::new(ppos.x + 2, ppos.y - 2)));
                }
                let _ = self.spawn_creature("villager", GridPos::new(ppos.x + 1, ppos.y + 1), false);
                if let Ok(r1) = self.spawn_creature("jackal_bandit", GridPos::new(ppos.x, ppos.y + 2), false) {
                    self.world_mut().entity_mut(r1).remove::<HostileAi>().insert(NeutralAi);
                }
                if let Ok(r2) = self.spawn_creature("jackal_bandit", GridPos::new(ppos.x + 2, ppos.y - 1), false) {
                    self.world_mut().entity_mut(r2).remove::<HostileAi>().insert(NeutralAi);
                }
                self.refresh_vision();
                "[DEV] Phase 2 Rainy Inn Theater showcase ready (Storyteller, Tea Table, Wine Jars, Stools & Lanterns)!".to_string()
            }
            "demo_v053_phase3_cultivation" => {
                // Foundation peak ready for Golden Core Crucible, enclosed Feng Shui sanctuary,
                // spirit vein, Heaven-Mending Elixir, complete Nine-Yin 3/3 + Solitary Nine Swords 2/3.
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.realm = "foundation_establishment".to_string();
                    cult.stage = 2;
                    cult.progress = 9999;
                    cult.heart_demon = 0;
                    if cult.method.is_none() {
                        cult.method = Some("azure_cloud_sutra".to_string());
                    }
                }
                if self.world().get::<DaoMastery>(player).is_none() {
                    self.world_mut().entity_mut(player).insert(DaoMastery::default());
                }
                if let Some(mut dm) = self.world_mut().get_mut::<DaoMastery>(player) {
                    dm.daos.insert("sword".to_string(), 60);
                }
                // Enclosed cozy Feng Shui meditation hall with SpiritVein & MeditationDais.
                {
                    let mut map = self.world_mut().resource_mut::<TileMap>();
                    for dy in -3..=3 {
                        for dx in -4..=4 {
                            let tp = GridPos::new(ppos.x + dx, ppos.y + dy);
                            if map.in_bounds(tp) {
                                let border = dx == -4 || dx == 4 || dy == -3 || dy == 3;
                                map.set(tp, if border && !(dy == 3 && dx == 0) { Tile::Wall } else { Tile::Floor });
                            }
                        }
                    }
                }
                crate::surfaces::place_surface(self.world_mut(), ppos, crate::surfaces::SurfaceKind::SpiritVein, None);
                self.world_mut()
                    .resource_mut::<crate::world_depth::WorldDepthState>()
                    .weather_override = Some(crate::world_depth::WeatherKind::SpiritMist);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "spirit_bonsai", None, GridPos::new(ppos.x - 2, ppos.y - 1), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "incense_brazier", None, GridPos::new(ppos.x + 2, ppos.y - 1), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(ppos.x - 2, ppos.y + 1), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(ppos.x + 2, ppos.y + 1), None, false, None);
                // Grant Heaven-Mending Elixir + 3 Nine-Yin fragments + 2 Solitary Nine Swords fragments.
                for id in [
                    "heaven_mending_elixir",
                    "fragment_nine_yin_upper",
                    "fragment_nine_yin_middle",
                    "fragment_nine_yin_lower",
                    "fragment_solitary_sword_upper",
                    "fragment_solitary_sword_middle",
                ] {
                    if self.content().items.contains_key(id)
                        && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), id)
                        && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        inv.items.push(ie);
                    }
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                self.refresh_vision();
                "[DEV] Phase 3 Cultivation Rituals showcase ready (Crucible Grade 0-1, Biguan, Nine-Yin 3/3, Solitary Swords 2/3)!".to_string()
            }
            "demo_v053_phase4_jianghu_code" => {
                // Clean 11x7 courtyard with high Face, active Weijunzi mask, 2 witnesses,
                // 1 unpaid Life Debt (En), 1 matured Blood Feud (Chou), Cocky Ruffian, and Wounded Cutthroat.
                {
                    let mut map = self.world_mut().resource_mut::<TileMap>();
                    for dy in -3..=3 {
                        for dx in -5..=5 {
                            let tp = GridPos::new(ppos.x + dx, ppos.y + dy);
                            if map.in_bounds(tp) {
                                let border = dx == -5 || dx == 5 || dy == -3 || dy == 3;
                                map.set(tp, if border && !(dy == 3 && dx == 0) { Tile::Wall } else { Tile::Floor });
                            }
                        }
                    }
                }
                let old_ents: Vec<Entity> = self
                    .world()
                    .iter_entities()
                    .filter_map(|er| {
                        if er.id() == player {
                            return None;
                        }
                        let p = er.get::<GridPos>().copied()?;
                        ((p.x - ppos.x).abs() <= 4 && (p.y - ppos.y).abs() <= 2
                            && (er.contains::<PlacedFurniture>() || er.contains::<CreatureKind>()))
                        .then_some(er.id())
                    })
                    .collect();
                for oe in old_ents {
                    if self.world().get_entity(oe).is_ok() {
                        let _ = self.world_mut().despawn(oe);
                    }
                }
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(ppos.x - 3, ppos.y - 2), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(ppos.x + 3, ppos.y - 2), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(ppos.x - 3, ppos.y + 2), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(ppos.x + 3, ppos.y + 2), None, false, None);

                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.max(120);
                } else {
                    self.world_mut().entity_mut(player).insert(Wallet { copper: 120, ..Default::default() });
                }
                if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
                    hp.current = (hp.max - 12).max(10);
                }
                if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
                    qi.current = (qi.max - 8).max(0);
                }

                for id in ["en_debt_jade_tally", "gentleman_jade_mask"] {
                    if self.content().items.contains_key(id)
                        && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), id)
                        && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        inv.items.push(ie);
                    }
                }

                {
                    let mut jc = self.world_mut().resource_mut::<crate::jianghu_code::JianghuCodeState>();
                    jc.face = 78;
                    jc.public_renown = 65;
                    jc.secret_karma = 48;
                    jc.unmasked_hypocrite = false;
                    jc.evidence = vec![
                        crate::jianghu_code::EvidenceEntry {
                            id: 1,
                            witness_name: "Teahouse Runner Chen".to_string(),
                            holder_faction: "willow_ford".to_string(),
                            deed: "slipped black-lotus dust into the elder's cup".to_string(),
                            day: 12,
                            destroyed: false,
                        },
                        crate::jianghu_code::EvidenceEntry {
                            id: 2,
                            witness_name: "Elder Zhou".to_string(),
                            holder_faction: "azure_cloud_sect".to_string(),
                            deed: "stole a tribute jade ledger by night".to_string(),
                            day: 14,
                            destroyed: false,
                        },
                    ];
                    jc.life_debts = vec![crate::jianghu_code::LifeDebt {
                        id: 3,
                        debtor_sid: 0,
                        debtor_name: "Sword-Sister Bai Mei".to_string(),
                        faction: "azure_cloud_sect".to_string(),
                        reason: "rescued at Misty Gorge".to_string(),
                        day_owed: 9,
                        repaid: false,
                    }];
                    jc.blood_feuds = vec![crate::jianghu_code::BloodFeud {
                        id: 4,
                        avenger_name: "Yan Qing".to_string(),
                        slain_kin: "Master Yan".to_string(),
                        faction: "azure_cloud_sect".to_string(),
                        origin_day: 1,
                        days_elapsed: 60,
                        maturity_days: 45,
                        realm_tier: 2,
                        emerged: false,
                        resolved: false,
                        avenger_sid: None,
                    }];
                    jc.next_entry_id = 10;
                }

                // Spawn Cocky Ruffian 3 tiles east (full HP -> Glance target)
                let ruff_pos = GridPos::new(ppos.x + 3, ppos.y);
                if let Ok(ruff) = self.spawn_creature("jackal_bandit", ruff_pos, false) {
                    self.world_mut()
                        .entity_mut(ruff)
                        .remove::<NeutralAi>()
                        .insert((HostileAi, DisplayName("Cocky Ruffian".to_string()), ProperName));
                }
                // Spawn Wounded Cutthroat 1 tile south (20% HP -> Spare & Bind En target)
                let cut_pos = GridPos::new(ppos.x, ppos.y + 1);
                if let Ok(cut) = self.spawn_creature("masked_cutthroat", cut_pos, false) {
                    self.world_mut()
                        .entity_mut(cut)
                        .remove::<NeutralAi>()
                        .insert((HostileAi, DisplayName("Wounded Cutthroat".to_string()), ProperName));
                    if let Some(mut hp) = self.world_mut().get_mut::<Health>(cut) {
                        hp.current = (hp.max / 5).max(1);
                    }
                }
                self.refresh_vision();
                "[DEV] Phase 4 En-Chou showcase ready (Face 78, Weijunzi Mask, 2 Witnesses, En Debt, Matured Chou Feud, Cocky Ruffian & Wounded Cutthroat)!".to_string()
            }
            "demo_v053_phase5_wulin_and_legacy" => {
                // Festive Lantern courtyard with all 6 new sprites, hidden sweeper, and loyal disciple.
                {
                    let mut map = self.world_mut().resource_mut::<TileMap>();
                    for dy in -3..=3 {
                        for dx in -5..=5 {
                            let tp = GridPos::new(ppos.x + dx, ppos.y + dy);
                            if map.in_bounds(tp) {
                                let border = dx == -5 || dx == 5 || dy == -3 || dy == 3;
                                map.set(tp, if border && !(dy == 3 && dx == 0) { Tile::Wall } else { Tile::Floor });
                            }
                        }
                    }
                }
                let old_ents: Vec<Entity> = self
                    .world()
                    .iter_entities()
                    .filter_map(|er| {
                        if er.id() == player {
                            return None;
                        }
                        let p = er.get::<GridPos>().copied()?;
                        ((p.x - ppos.x).abs() <= 4 && (p.y - ppos.y).abs() <= 2
                            && (er.contains::<PlacedFurniture>() || er.contains::<CreatureKind>()))
                        .then_some(er.id())
                    })
                    .collect();
                for oe in old_ents {
                    if self.world().get_entity(oe).is_ok() {
                        let _ = self.world_mut().despawn(oe);
                    }
                }
                // Festival override for showcase ambiance.
                self.world_mut().resource_mut::<crate::festivals::FestivalState>().festival_override =
                    Some(crate::festivals::FestivalKind::LanternYuanxiao);
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.realm = "foundation_establishment".to_string();
                    cult.stage = 2;
                    cult.heart_demon = 25;
                }
                if self.world().get::<DaoMastery>(player).is_none() {
                    self.world_mut().entity_mut(player).insert(DaoMastery::default());
                }
                if let Some(mut dm) = self.world_mut().get_mut::<DaoMastery>(player) {
                    dm.daos.insert("sword".to_string(), 65);
                }
                let player_sid = self.world().get::<StableId>(player).map_or(0, |s| s.0);
                let player_fac = self
                    .world()
                    .get::<Faction>(player)
                    .map(|f| f.0.clone())
                    .unwrap_or_else(|| "player".to_string());

                let _ = crate::furniture::spawn_furniture(self.world_mut(), "weiqi_stone_board", Some("limestone"), GridPos::new(ppos.x - 2, ppos.y), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "guqin_zither_stand", Some("ironwood"), GridPos::new(ppos.x + 2, ppos.y), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "sky_lantern_stand", Some("bamboo"), GridPos::new(ppos.x - 1, ppos.y - 2), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "sky_lantern_stand", Some("bamboo"), GridPos::new(ppos.x + 1, ppos.y - 2), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "ghost_market_stall", Some("ironwood"), GridPos::new(ppos.x + 3, ppos.y - 2), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "inheritance_cave_gate", Some("basalt"), GridPos::new(ppos.x - 3, ppos.y - 2), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "cliff_poem_stele", Some("limestone"), GridPos::new(ppos.x + 3, ppos.y + 1), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "wulin_summons_stele", Some("spirit_jade"), GridPos::new(ppos.x, ppos.y - 2), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(ppos.x - 4, ppos.y + 2), None, false, None);
                let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(ppos.x + 4, ppos.y + 2), None, false, None);

                if let Ok(monk) = self.spawn_creature("hidden_sweeper_monk", GridPos::new(ppos.x - 1, ppos.y + 1), false) {
                    self.world_mut().entity_mut(monk).insert(DisplayName("Old Temple Sweeper".to_string()));
                }
                if let Ok(disc) = self.spawn_creature("sect_disciple", GridPos::new(ppos.x + 1, ppos.y + 1), false) {
                    self.world_mut()
                        .entity_mut(disc)
                        .remove::<HostileAi>()
                        .remove::<NeutralAi>()
                        .insert((
                            DisplayName("Disciple Lin Yue".to_string()),
                            ProperName,
                            Companion { leader: player_sid },
                            Faction(player_fac),
                        ));
                }
                self.refresh_vision();
                "[DEV] Phase 5 Wulin Dahui, Four Arts, Festivals & Legacy showcase ready!".to_string()
            }
            "demo_v053_phase6_festival_cycle" => {
                use crate::festivals::{FestivalKind, FestivalState};
                let mode = arg.trim().to_ascii_lowercase();
                let next_ov = match mode.as_str() {
                    "lantern" => Some(FestivalKind::LanternYuanxiao),
                    "qingming" => Some(FestivalKind::Qingming),
                    "mid_autumn" | "moon" => Some(FestivalKind::MidAutumnZhongqiu),
                    "ghost" | "zhongyuan" => Some(FestivalKind::GhostZhongyuan),
                    _ => None,
                };
                if mode == "mid_autumn" || mode == "moon" {
                    // Ready Foundation peak sanctuary for Mid-Autumn +15 Moon Qi Crucible preview.
                    if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                        cult.realm = "foundation_establishment".to_string();
                        cult.stage = 2;
                        cult.progress = 9999;
                        cult.heart_demon = 0;
                    }
                    crate::surfaces::place_surface(
                        self.world_mut(),
                        ppos,
                        crate::surfaces::SurfaceKind::SpiritVein,
                        None,
                    );
                } else {
                    {
                        let mut map = self.world_mut().resource_mut::<TileMap>();
                        for dy in -3..=3 {
                            for dx in -5..=5 {
                                let tp = GridPos::new(ppos.x + dx, ppos.y + dy);
                                if map.in_bounds(tp) {
                                    let border = dx == -5 || dx == 5 || dy == -3 || dy == 3;
                                    map.set(tp, if border && !(dy == 3 && dx == 0) { Tile::Wall } else { Tile::Floor });
                                }
                            }
                        }
                    }
                    let _ = crate::furniture::spawn_furniture(self.world_mut(), "sky_lantern_stand", Some("bamboo"), GridPos::new(ppos.x - 2, ppos.y - 1), None, false, None);
                    let _ = crate::furniture::spawn_furniture(self.world_mut(), "sky_lantern_stand", Some("bamboo"), GridPos::new(ppos.x + 2, ppos.y - 1), None, false, None);
                    let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(ppos.x - 3, ppos.y + 1), None, false, None);
                    let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(ppos.x + 3, ppos.y + 1), None, false, None);
                }
                self.world_mut().resource_mut::<FestivalState>().festival_override = next_ov;
                self.sync_festival_world_props();
                let label = next_ov.map_or("Normal Calendar Day", |f| f.label());
                format!("[DEV] Phase 6 Festival Cycle switched to: {label}")
            }
            "demo_phase1_storage" => {
                let adj = self
                    .nearest_free_cell_except(GridPos::new(ppos.x + 1, ppos.y), &[])
                    .unwrap_or(GridPos::new(ppos.x + 1, ppos.y));
                let chest = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "wooden_chest",
                    Some("wood"),
                    adj,
                    None,
                    false,
                    None,
                );
                let mut chest_sid = 0u64;
                if let Some(ce) = chest {
                    chest_sid = self.world().get::<StableId>(ce).map_or(0, |s| s.0);
                    if self.world().get::<Inventory>(ce).is_none() {
                        self.world_mut().entity_mut(ce).insert(Inventory::default());
                    }
                    if self.world().get::<Wallet>(ce).is_none() {
                        self.world_mut().entity_mut(ce).insert(Wallet::default());
                    }
                    if let Some(mut cw) = self.world_mut().get_mut::<Wallet>(ce) {
                        cw.copper = 45;
                        cw.low_stones = 3;
                    }
                    for id in [
                        "blood_ginseng",
                        "blood_ginseng",
                        "lingzhi",
                        "spirit_iron_ore",
                        "spirit_iron_ore",
                        "minor_healing_pill",
                        "spirit_iron_jian",
                    ] {
                        if self.content().items.contains_key(id)
                            && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), id)
                            && let Some(mut cinv) = self.world_mut().get_mut::<Inventory>(ce)
                        {
                            cinv.items.push(ie);
                        }
                    }
                }
                let mut ring_sid = 0u64;
                for id in [
                    "cosmos_storage_ring",
                    "herb_satchel",
                    "jade_pill_gourd",
                    "blood_ginseng",
                    "blood_ginseng",
                    "qi_gathering_pill",
                    "qi_gathering_pill",
                    "spirit_iron_ore",
                    "raw_timber_log",
                ] {
                    if self.content().items.contains_key(id)
                        && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), id)
                    {
                        if id == "cosmos_storage_ring" && ring_sid == 0 {
                            ring_sid = self.world().get::<StableId>(ie).map_or(0, |s| s.0);
                        }
                        if let Some(mut pinv) = self.world_mut().get_mut::<Inventory>(player) {
                            pinv.items.push(ie);
                        }
                    }
                }
                if self.world().get::<Wallet>(player).is_none() {
                    self.world_mut().entity_mut(player).insert(Wallet::default());
                }
                if let Some(mut pw) = self.world_mut().get_mut::<Wallet>(player) {
                    pw.copper = pw.copper.max(120);
                    pw.low_stones = pw.low_stones.max(5);
                }
                // Pre-store 1 qi pill inside the cosmos ring so Ring Split View immediately shows content too.
                if ring_sid > 0 {
                    let pill_sid = self
                        .world()
                        .get::<Inventory>(player)
                        .and_then(|inv| {
                            inv.items.iter().copied().find(|&e| {
                                self.world()
                                    .get::<ItemKind>(e)
                                    .is_some_and(|k| k.0 == "qi_gathering_pill")
                            })
                        })
                        .and_then(|e| self.world().get::<StableId>(e).map(|s| s.0));
                    if let Some(ps) = pill_sid {
                        let _ = self.move_stack_to_container_inner(ps, Some(ring_sid), false, false);
                    }
                }
                format!("[DEV] Storage showcase ready! chest_sid={chest_sid} ring_sid={ring_sid}")
            }
            "demo_oaths_disciples_tablets" => {
                let player = self.player().ok_or("No active protagonist.")?;
                let ppos = self.player_pos().unwrap_or_default();
                let player_sid = self.world().get::<StableId>(player).map_or(0, |s| s.0);
                // Ensure Wit >= 65 for Oath-Lawyer fine-print clauses, full Qi, and offerings.
                if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                    ps.wit = ps.wit.max(65);
                }
                let needs_promo = self
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|pc| self.content().realms.get(&pc.realm))
                    .is_none_or(|r| r.order < 2);
                if needs_promo && let Some(mut pc) = self.world_mut().get_mut::<Cultivation>(player) {
                    pc.realm = "qi_condensation".to_string();
                    pc.stage = pc.stage.max(2);
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.max = q.max.max(30);
                    q.current = q.max;
                }
                if self.world().get::<Wallet>(player).is_none() {
                    self.world_mut().entity_mut(player).insert(Wallet::default());
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.max(120);
                }
                for id in ["soul_cleansing_incense", "ancestral_spirit_tablet"] {
                    if self.content().items.contains_key(id)
                        && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), id)
                        && let Some(mut pinv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        pinv.items.push(ie);
                    }
                }
                if self.content().techniques.contains_key("iron_palm") {
                    if let Some(mut ts) = self.world_mut().get_mut::<Techniques>(player) {
                        if !ts.0.iter().any(|t| t == "iron_palm") {
                            ts.0.push("iron_palm".to_string());
                        }
                    } else {
                        self.world_mut().entity_mut(player).insert(Techniques(vec!["iron_palm".to_string()]));
                    }
                }
                // Ensure 1 fallen ancestor exists for enshrinement.
                if self.world().resource::<crate::family::ClanState>().ancestors.is_empty() {
                    self.world_mut()
                        .resource_mut::<crate::family::ClanState>()
                        .ancestors
                        .push(crate::family::AncestorEntry {
                            id: 900_001,
                            name: "Elder Lin Qing".to_string(),
                            realm: "Core Formation".to_string(),
                            age: 142,
                            cause: "Fell holding the mountain gate".to_string(),
                            epithet: "Jade-Bell Guardian".to_string(),
                        });
                }
                // Ensure 1 adjacent Spirit Tablet exists.
                let tab_spot = crate::grid::Direction::ALL
                    .iter()
                    .map(|d| ppos.step(*d))
                    .find(|p| self.tile_map().in_bounds(*p) && self.tile_map().is_walkable(*p))
                    .unwrap_or(ppos);
                let existing_tab = {
                    let mut q = self.world_mut().query::<(Entity, &StableId, &GridPos, &SpiritTablet)>();
                    q.iter(self.world())
                        .find(|(_, _, gp, _)| gp.chebyshev(ppos) <= 1)
                        .map(|(_, s, _, _)| s.0)
                };
                let tablet_sid = if let Some(sid) = existing_tab {
                    sid
                } else {
                    let tsid = {
                        let mut n = self.world_mut().resource_mut::<crate::sim::NextStableId>();
                        n.0 += 1;
                        StableId(n.0)
                    };
                    self.world_mut().spawn((
                        tsid,
                        tab_spot,
                        DisplayName("Spirit Tablet of Elder Lin Qing".to_string()),
                        Appearance {
                            glyph: 'T',
                            palette_index: 29,
                            sprite: Some("ancestral_spirit_tablet".to_string()),
                        },
                        SpiritTablet {
                            ancestor_id: 900_001,
                            ancestor_name: "Elder Lin Qing".to_string(),
                            ancestor_realm: "Core Formation".to_string(),
                            realm_order: 4,
                            incense_turns: 45,
                            last_counsel_day: 0,
                        },
                    ));
                    tsid.0
                };
                // Pick two walkable adjacent tiles for the disciple and admirer NPCs.
                let adj_spots: Vec<GridPos> = crate::grid::Direction::ALL
                    .iter()
                    .map(|d| ppos.step(*d))
                    .filter(|p| self.tile_map().in_bounds(*p) && self.tile_map().is_walkable(*p))
                    .collect();
                let disc_pos = adj_spots.first().copied().unwrap_or(ppos);
                let adm_pos = adj_spots.get(1).copied().unwrap_or(disc_pos);
                let disc_e = self
                    .spawn_creature("villager", disc_pos, false)
                    .map_err(|e| format!("{e:?}"))?;
                let adm_e = self
                    .spawn_creature("villager", adm_pos, false)
                    .map_err(|e| format!("{e:?}"))?;
                let disc_sid = self.world().get::<StableId>(disc_e).map_or(0, |s| s.0);
                let adm_sid = self.world().get::<StableId>(adm_e).map_or(0, |s| s.0);
                self.world_mut().entity_mut(disc_e).insert(DisplayName("Shen Xiao".to_string()));
                self.world_mut().entity_mut(adm_e).insert(DisplayName("Su Wan'er".to_string()));
                if let Some(mut dc) = self.world_mut().get_mut::<Cultivation>(disc_e) {
                    dc.realm = "body_tempering".to_string();
                    dc.stage = 1;
                    dc.last_train_day = 0;
                }
                if let Some(mut ac) = self.world_mut().get_mut::<Cultivation>(adm_e) {
                    ac.realm = "qi_condensation".to_string();
                    ac.stage = 2;
                }
                // Bond personal disciple & admirer.
                crate::social::note_names(self.world_mut(), &[player, disc_e, adm_e]);
                {
                    let mut g = self.world_mut().resource_mut::<crate::social::SocialGraph>();
                    g.bond(StableId(player_sid), StableId(disc_sid), crate::social::Bond::Disciple);
                }
                crate::social::remember(self.world_mut(), adm_e, player, "saved me beneath the plum eaves", 40, false);
                crate::social::remember(self.world_mut(), disc_e, player, "accepted me as an inner disciple", 35, false);
                // Seed active loophole oath (Non-Aggression, WhileWearingFootwear) and standard BloodTradePact.
                let today = self.world().resource::<crate::systems::GameTime>().day() as u32;
                {
                    let mut ledger = self.world_mut().resource_mut::<crate::oaths::OathLedger>();
                    ledger.next_id += 1;
                    let id1 = ledger.next_id;
                    ledger.oaths.push(crate::oaths::HeartDemonOath {
                        id: id1,
                        swearer: player_sid,
                        counterparty: disc_sid,
                        kind: crate::oaths::OathKind::NonAggression,
                        sworn_day: today,
                        expires_day: Some(today.saturating_add(30)),
                        broken: false,
                        clause: crate::oaths::OathClause::WhileWearingFootwear,
                    });
                    ledger.next_id += 1;
                    let id2 = ledger.next_id;
                    ledger.oaths.push(crate::oaths::HeartDemonOath {
                        id: id2,
                        swearer: player_sid,
                        counterparty: adm_sid,
                        kind: crate::oaths::OathKind::BloodTradePact,
                        sworn_day: today,
                        expires_day: Some(today.saturating_add(30)),
                        broken: false,
                        clause: crate::oaths::OathClause::Standard,
                    });
                }
                // Seed unveiled obsession on Su Wan'er.
                self.world_mut()
                    .resource_mut::<crate::oaths::ObsessionLedger>()
                    .0
                    .insert(
                        adm_sid,
                        crate::oaths::ObsessionEntry {
                            holder: adm_sid,
                            target: player_sid,
                            obsession: 62,
                            concealment: 20,
                            mask_slipped: true,
                            stolen_keepsakes: vec!["Jade Hairpin".to_string()],
                            last_event_day: 0,
                            resolution: None,
                        },
                    );
                crate::knowledge::reveal_to_player(
                    self.world_mut(),
                    adm_e,
                    crate::knowledge::KNOW_INNER_HEART,
                );
                format!(
                    "[DEV] Oaths/Disciples/Tablets showcase ready! disciple_sid={disc_sid} admirer_sid={adm_sid} tablet_sid={tablet_sid}"
                )
            }
            "demo_dongfu_estate" => {
                let player = self.player().ok_or("No active protagonist.")?;
                let player_sid = self.world().get::<StableId>(player).map_or(0, |s| s.0);
                // Ensure surface floor 0 and plenty of coin + materials.
                if self.in_overworld_map() {
                    let _ = self.enter_local_tile();
                }
                if self.world().get::<Wallet>(player).is_none() {
                    self.world_mut().entity_mut(player).insert(Wallet::default());
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.max(900);
                }
                for (id, want) in [
                    ("timber_plank", 4usize),
                    ("cut_stone_block", 4usize),
                    ("polished_jade_slab", 4usize),
                ] {
                    if self.content().items.contains_key(id) {
                        let have = crate::crafts::count_inventory_item(self.world(), player, id) as usize;
                        for _ in have..want {
                            if let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), id)
                                && let Some(mut pinv) = self.world_mut().get_mut::<Inventory>(player)
                            {
                                pinv.items.push(ie);
                            }
                        }
                    }
                }
                // Advance game clock to at least Day 4 so accrued essence >= 180c (3+ days at Rank 2 = 60c/d).
                let min_ticks = crate::systems::TICKS_PER_DAY * 3 + 10;
                if self.world().resource::<crate::systems::GameTime>().ticks < min_ticks {
                    self.world_mut().resource_mut::<crate::systems::GameTime>().ticks = min_ticks;
                }
                let (ox, oy) = self.world_state().player_overworld_pos();
                {
                    let mut ws = self.world_mut().resource_mut::<crate::world_sim::WorldState>();
                    ws.deeded_cells.insert((ox, oy));
                    crate::dongfu::set_dongfu_vein_tier_at(&mut ws, ox, oy, 2);
                    crate::dongfu::set_dongfu_vein_last_harvest_at(&mut ws, ox, oy, 0);
                    if !ws.dongfu_parcels.iter().any(|(x, y, _)| *x == ox && *y == oy) {
                        ws.dongfu_parcels.push((ox, oy, 6));
                    }
                    // Register a second owned Dongfu estate parcel so the directory shows 2 estates.
                    let (ex, ey) = (ox + 2, oy + 1);
                    ws.deeded_cells.insert((ex, ey));
                    crate::dongfu::set_dongfu_vein_tier_at(&mut ws, ex, ey, 1);
                    if !ws.dongfu_parcels.iter().any(|(x, y, _)| *x == ex && *y == ey) {
                        ws.dongfu_parcels.push((ex, ey, 4));
                    }
                }
                // Build a clean 5x5 enclosed Jade Chamber centered around the player, plus an adjacent 5x4 pill room.
                let (mw, mh) = (self.tile_map().width(), self.tile_map().height());
                let raw_p = self.player_pos().unwrap_or(GridPos::new(mw / 2, mh / 2));
                let cx = raw_p.x.clamp(5, mw - 12);
                let cy = raw_p.y.clamp(5, mh - 7);
                let center = GridPos::new(cx, cy);
                if let Some(mut gp) = self.world_mut().get_mut::<GridPos>(player) {
                    *gp = center;
                }
                // Clear existing structures/furniture inside the two-room footprint.
                let in_footprint = |p: GridPos| {
                    p.x >= cx - 2 && p.x <= cx + 7 && p.y >= cy - 2 && p.y <= cy + 2
                };
                let stale: Vec<Entity> = self
                    .world()
                    .iter_entities()
                    .filter(|er| {
                        (er.contains::<PlacedStructure>() || er.contains::<PlacedFurniture>())
                            && er.get::<GridPos>().is_some_and(|p| in_footprint(*p))
                    })
                    .map(|er| er.id())
                    .collect();
                for se in stale {
                    if self.world().get_entity(se).is_ok() {
                        self.world_mut().despawn(se);
                    }
                }
                let spawn_struct = |sim: &mut Simulation, pos: GridPos, kind: BuildKind, spr: &str| {
                    let sid = {
                        let mut n = sim.world_mut().resource_mut::<crate::sim::NextStableId>();
                        n.0 += 1;
                        StableId(n.0)
                    };
                    sim.world_mut().spawn((
                        sid,
                        pos,
                        DisplayName(kind.label().to_string()),
                        Appearance { glyph: '#', palette_index: 29, sprite: Some(spr.to_string()) },
                        PlacedStructure { kind, builder_id: player_sid },
                    ));
                };
                // Room 1 (5x5 centered at cx, cy): Jade walls, south CaveDoor, MeditationDais + SpiritWell.
                {
                    let mut map = self.world_mut().resource_mut::<TileMap>();
                    for y in (cy - 2)..=(cy + 2) {
                        for x in (cx - 2)..=(cx + 2) {
                            let gp = GridPos::new(x, y);
                            let border = x == cx - 2 || x == cx + 2 || y == cy - 2 || y == cy + 2;
                            if border {
                                if x == cx && y == cy + 2 {
                                    map.set(gp, Tile::JadeFloor);
                                } else {
                                    map.set(gp, Tile::Wall);
                                }
                            } else {
                                map.set(gp, Tile::JadeFloor);
                            }
                        }
                    }
                    // Room 2 (5x4 adjacent east: x in cx+3..=cx+7, y in cy-2..=cy+1): Spirit Wood walls + PillFurnace + HerbPlot.
                    for y in (cy - 2)..=(cy + 1) {
                        for x in (cx + 3)..=(cx + 7) {
                            let gp = GridPos::new(x, y);
                            let border = x == cx + 3 || x == cx + 7 || y == cy - 2 || y == cy + 1;
                            if border {
                                if x == cx + 5 && y == cy + 1 {
                                    map.set(gp, Tile::WoodFloor);
                                } else {
                                    map.set(gp, Tile::Wall);
                                }
                            } else {
                                map.set(gp, Tile::WoodFloor);
                            }
                        }
                    }
                }
                for y in (cy - 2)..=(cy + 2) {
                    for x in (cx - 2)..=(cx + 2) {
                        let gp = GridPos::new(x, y);
                        self.world_mut().resource_mut::<crate::systems::PlayerVision>().explored.insert(gp);
                        if x == cx - 2 || x == cx + 2 || y == cy - 2 || y == cy + 2 {
                            if x == cx && y == cy + 2 {
                                spawn_struct(self, gp, BuildKind::CaveDoor, "dongfu_door");
                            } else {
                                spawn_struct(self, gp, BuildKind::JadeStoneWall, "jade_cloud_terrace_wall");
                            }
                        }
                    }
                }
                spawn_struct(self, GridPos::new(cx, cy - 1), BuildKind::MeditationDais, "furn_pedestal");
                spawn_struct(self, GridPos::new(cx + 1, cy), BuildKind::SpiritWell, "furn_lotus_basin");
                crate::surfaces::place_surface(self.world_mut(), center, crate::surfaces::SurfaceKind::SpiritVein, None);

                for y in (cy - 2)..=(cy + 1) {
                    for x in (cx + 3)..=(cx + 7) {
                        let gp = GridPos::new(x, y);
                        self.world_mut().resource_mut::<crate::systems::PlayerVision>().explored.insert(gp);
                        if x == cx + 3 || x == cx + 7 || y == cy - 2 || y == cy + 1 {
                            if x == cx + 5 && y == cy + 1 {
                                spawn_struct(self, gp, BuildKind::CaveDoor, "dongfu_door");
                            } else {
                                spawn_struct(self, gp, BuildKind::SpiritWoodWall, "misty_bamboo_forest_wall");
                            }
                        }
                    }
                }
                spawn_struct(self, GridPos::new(cx + 5, cy - 1), BuildKind::PillFurnace, "furn_alchemy_tripod");
                spawn_struct(self, GridPos::new(cx + 6, cy), BuildKind::HerbPlot, "node_herb_patch");

                let room_count = self.inspect_feng_shui_rooms().len();
                format!("[DEV] Dongfu Estate showcase ready! parcel=[{ox},{oy}] vein_tier=2 rooms={room_count}")
            }
            "demo_captives_cells" => {
                let player = self.player().ok_or("No active protagonist.")?;
                let player_sid = self.world().get::<StableId>(player).map_or(0, |s| s.0);
                let ppos = self.player_pos().unwrap_or_default();
                let needs_promo = self
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|pc| self.content().realms.get(&pc.realm))
                    .is_none_or(|r| r.order < 3);
                if needs_promo && let Some(mut pc) = self.world_mut().get_mut::<Cultivation>(player) {
                    pc.realm = "foundation_establishment".to_string();
                    pc.stage = pc.stage.max(1);
                }
                if self.world().get::<Wallet>(player).is_none() {
                    self.world_mut().entity_mut(player).insert(Wallet::default());
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.max(120);
                }
                for _ in 0..2 {
                    if self.content().items.contains_key("meridian_sealing_chains")
                        && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), "meridian_sealing_chains")
                        && let Some(mut pinv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        pinv.items.push(ie);
                    }
                }
                let adj_spots: Vec<GridPos> = crate::grid::Direction::ALL
                    .iter()
                    .map(|d| ppos.step(*d))
                    .filter(|p| self.tile_map().in_bounds(*p) && self.tile_map().is_walkable(*p))
                    .collect();
                let cap_pos = adj_spots.first().copied().unwrap_or(ppos);
                let wk_pos = adj_spots.get(1).copied().unwrap_or(cap_pos);

                let cap_e = self
                    .spawn_creature("villager", cap_pos, false)
                    .map_err(|e| format!("{e:?}"))?;
                let wk_e = self
                    .spawn_creature("villager", wk_pos, false)
                    .map_err(|e| format!("{e:?}"))?;
                let cap_sid = self.world().get::<StableId>(cap_e).map_or(0, |s| s.0);
                let wk_sid = self.world().get::<StableId>(wk_e).map_or(0, |s| s.0);

                if let Ok(mut em) = self.world_mut().get_entity_mut(cap_e) {
                    em.remove::<(HostileAi, NeutralAi)>();
                    em.insert((
                        DisplayName("Black-Wind Lieutenant".to_string()),
                        Faction("black_wind_bandits".to_string()),
                        CagedCaptive {
                            captor_id: player_sid,
                            orig_faction: "black_wind_bandits".to_string(),
                            interrogations: 0,
                        },
                    ));
                }
                if let Some(mut cc) = self.world_mut().get_mut::<Cultivation>(cap_e) {
                    cc.realm = "qi_condensation".to_string();
                    cc.stage = 2;
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(cap_e) {
                    q.current = 0;
                }
                if let Ok(mut em) = self.world_mut().get_entity_mut(wk_e) {
                    em.remove::<NeutralAi>();
                    em.insert((
                        DisplayName("Iron-Blade Scout".to_string()),
                        Faction("black_wind_bandits".to_string()),
                        HostileAi,
                    ));
                }
                if let Some(mut h) = self.world_mut().get_mut::<Health>(wk_e) {
                    h.max = h.max.max(24);
                    h.current = 3;
                }
                format!("[DEV] Captives & Cells showcase ready! captive_sid={cap_sid} weakened_sid={wk_sid}")
            }
            "demo_forbidden_organs" => {
                let player = self.player().ok_or("No active protagonist.")?;
                let player_sid = self.world().get::<StableId>(player).map_or(0, |s| s.0);
                let ppos = self.player_pos().unwrap_or_default();
                let player_faction = self
                    .world()
                    .get::<Faction>(player)
                    .map_or_else(|| "jianghu".to_string(), |f| f.0.clone());

                crate::skills::awaken_or_boost(
                    self.world_mut(),
                    player,
                    crate::skills::SkillRef::Core(crate::skills::SkillId::OrganButchery),
                    4,
                );
                crate::skills::awaken_or_boost(
                    self.world_mut(),
                    player,
                    crate::skills::SkillRef::Core(crate::skills::SkillId::BreathStealth),
                    2,
                );

                let needs_root = self
                    .world()
                    .get::<SpiritRoot>(player)
                    .is_none_or(|r| r.0 == "no_root");
                if needs_root {
                    if let Some(mut sr) = self.world_mut().get_mut::<SpiritRoot>(player) {
                        sr.0 = "dual_root".to_string();
                    } else {
                        self.world_mut()
                            .entity_mut(player)
                            .insert(SpiritRoot("dual_root".to_string()));
                    }
                }
                let needs_promo = self
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|pc| self.content().realms.get(&pc.realm))
                    .is_none_or(|r| r.order < 3);
                if needs_promo && let Some(mut pc) = self.world_mut().get_mut::<Cultivation>(player)
                {
                    pc.realm = "foundation_establishment".to_string();
                    pc.stage = pc.stage.max(1);
                }

                let existing_specimen = OrganSpecimen {
                    kind: OrganKind::SpiritRoot,
                    payload: "thunder_root".to_string(),
                    grade: 6,
                    donor_id: 900101,
                    donor_name: "Elder Lei Zhen".to_string(),
                    donor_faction: "azure_cloud_sect".to_string(),
                };
                if let Some(mut grafted) = self.world_mut().get_mut::<GraftedOrgans>(player) {
                    grafted.chimera_root = Some("thunder_root".to_string());
                    if !grafted
                        .records
                        .iter()
                        .any(|r| r.donor_id == existing_specimen.donor_id)
                    {
                        grafted.records.push(existing_specimen);
                    }
                } else {
                    self.world_mut().entity_mut(player).insert(GraftedOrgans {
                        chimera_root: Some("thunder_root".to_string()),
                        records: vec![existing_specimen],
                    });
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);

                if self.world().get::<Inventory>(player).is_none() {
                    self.world_mut()
                        .entity_mut(player)
                        .insert(Inventory::default());
                }
                for _ in 0..2 {
                    if self.content().items.contains_key("corpse_refining_talisman")
                        && let Some(ie) = crate::items::spawn_standard_item(
                            self.world_mut(),
                            "corpse_refining_talisman",
                        )
                        && let Some(mut pinv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        pinv.items.push(ie);
                    }
                }

                let mut core_item_sid = 0u64;
                if self.content().items.contains_key("harvested_golden_core")
                    && let Some(ie) = crate::items::spawn_standard_item(
                        self.world_mut(),
                        "harvested_golden_core",
                    )
                {
                    core_item_sid = self.world().get::<StableId>(ie).map_or(0, |s| s.0);
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(ie) {
                        inst.organ = Some(OrganSpecimen {
                            kind: OrganKind::GoldenCore,
                            payload: "golden_core_grade_3".to_string(),
                            grade: 3,
                            donor_id: 900103,
                            donor_name: "Elder Shen Mu".to_string(),
                            donor_faction: "azure_cloud_sect".to_string(),
                        });
                    }
                    if let Some(mut pinv) = self.world_mut().get_mut::<Inventory>(player) {
                        pinv.items.push(ie);
                    }
                }

                let first_physique_id = self
                    .content()
                    .physiques
                    .keys()
                    .next()
                    .cloned()
                    .unwrap_or_else(|| "iron_bone_body".to_string());
                let mut essence_item_sid = 0u64;
                if self.content().items.contains_key("bloodline_essence")
                    && let Some(ie) =
                        crate::items::spawn_standard_item(self.world_mut(), "bloodline_essence")
                {
                    essence_item_sid = self.world().get::<StableId>(ie).map_or(0, |s| s.0);
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(ie) {
                        inst.organ = Some(OrganSpecimen {
                            kind: OrganKind::BloodlineEssence,
                            payload: first_physique_id,
                            grade: 4,
                            donor_id: 900104,
                            donor_name: "Crimson Ape King".to_string(),
                            donor_faction: "beasts".to_string(),
                        });
                    }
                    if let Some(mut pinv) = self.world_mut().get_mut::<Inventory>(player) {
                        pinv.items.push(ie);
                    }
                }

                let adj_spots: Vec<GridPos> = crate::grid::Direction::ALL
                    .iter()
                    .map(|d| ppos.step(*d))
                    .filter(|p| self.tile_map().in_bounds(*p) && self.tile_map().is_walkable(*p))
                    .collect();
                let corpse_pos = adj_spots.first().copied().unwrap_or(ppos);
                let thrall_pos = adj_spots.get(1).copied().unwrap_or(corpse_pos);
                let mut watcher_pos = thrall_pos;
                'find_watcher: for r in 2i32..=4 {
                    for dy in -r..=r {
                        for dx in -r..=r {
                            if dx.abs().max(dy.abs()) != r {
                                continue;
                            }
                            let cand = GridPos::new(ppos.x + dx, ppos.y + dy);
                            if self.tile_map().in_bounds(cand)
                                && self.tile_map().is_walkable(cand)
                                && cand != corpse_pos
                                && cand != thrall_pos
                            {
                                watcher_pos = cand;
                                break 'find_watcher;
                            }
                        }
                    }
                }

                let corpse_e = self
                    .spawn_creature("villager", corpse_pos, false)
                    .map_err(|e| format!("{e:?}"))?;
                let corpse_sid = self.world().get::<StableId>(corpse_e).map_or(0, |s| s.0);
                if let Ok(mut em) = self.world_mut().get_entity_mut(corpse_e) {
                    em.remove::<(BlocksMovement, HostileAi, NeutralAi)>();
                    em.insert((
                        DisplayName("Fallen Core Disciple".to_string()),
                        Faction("azure_cloud_sect".to_string()),
                        SpiritRoot("ice_root".to_string()),
                        Dead,
                        Corpse {
                            decay_ticks: 3 * crate::systems::TICKS_PER_DAY as u32,
                            harvested: 0,
                        },
                    ));
                }
                if let Some(mut h) = self.world_mut().get_mut::<Health>(corpse_e) {
                    h.current = 0;
                }
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(corpse_e) {
                    c.realm = "golden_core".to_string();
                    c.stage = 1;
                    c.golden_core_grade = Some(4);
                }

                let thrall_e = self
                    .spawn_creature("villager", thrall_pos, false)
                    .map_err(|e| format!("{e:?}"))?;
                let thrall_sid = self.world().get::<StableId>(thrall_e).map_or(0, |s| s.0);
                if let Ok(mut em) = self.world_mut().get_entity_mut(thrall_e) {
                    em.remove::<(HostileAi, NeutralAi, Persona, PersonalityTraits, RomancePref)>();
                    em.insert((
                        DisplayName("Iron-Bone Corpse Thrall".to_string()),
                        Faction(player_faction),
                        Companion { leader: player_sid },
                        CorpsePuppet {
                            donor_id: 900102,
                            donor_name: "Iron-Bone Bandit Chief".to_string(),
                            donor_faction: "black_wind_bandits".to_string(),
                        },
                    ));
                }

                let watcher_e = self
                    .spawn_creature("villager", watcher_pos, false)
                    .map_err(|e| format!("{e:?}"))?;
                if let Ok(mut em) = self.world_mut().get_entity_mut(watcher_e) {
                    em.remove::<HostileAi>();
                    em.insert((
                        DisplayName("Azure Cloud Patrol Elder".to_string()),
                        Faction("azure_cloud_sect".to_string()),
                        NeutralAi,
                    ));
                }
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(watcher_e) {
                    c.realm = "golden_core".to_string();
                    c.stage = 2;
                }

                self.refresh_vision();
                format!(
                    "[DEV] Forbidden Organ Alchemy showcase ready! corpse_sid={corpse_sid} core_item_sid={core_item_sid} essence_item_sid={essence_item_sid} thrall_sid={thrall_sid}"
                )
            }
            "demo_duels_pacts_mishaps" => {
                let player = self.player().ok_or("No active protagonist.")?;
                let ppos = self.player_pos().unwrap_or_default();
                let cur_day = (self.world().resource::<crate::systems::GameTime>().ticks
                    / crate::systems::TICKS_PER_DAY) as u32
                    + 1;
                if self.world().get::<Wallet>(player).is_none() {
                    self.world_mut().entity_mut(player).insert(Wallet::default());
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.max(300);
                }
                let needs_promo = self
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|pc| self.content().realms.get(&pc.realm))
                    .is_none_or(|r| r.order < 3);
                if needs_promo && let Some(mut pc) = self.world_mut().get_mut::<Cultivation>(player)
                {
                    pc.realm = "foundation_establishment".to_string();
                    pc.stage = pc.stage.max(1);
                }
                self.world_mut().entity_mut(player).insert(QiMishap {
                    reversed_turns: 12,
                    leaky_sword_turns: 15,
                });
                crate::duels::record_deed(
                    self.world_mut(),
                    "defeated the iron sabre master at Bamboo Crossing",
                );
                crate::duels::record_deed(
                    self.world_mut(),
                    "exposed a shadow guild envoy in the rain",
                );
                self.world_mut()
                    .resource_mut::<crate::world_sim::WorldState>()
                    .pending_sore_loser_ambush = Some("azure_cloud_sect".to_string());

                let pact_idx = {
                    let mut lb = self
                        .world_mut()
                        .resource_mut::<crate::living_bonds::LivingBondsState>();
                    let idx = lb.duel_pacts.len();
                    lb.duel_pacts.push(crate::living_bonds::ThreeYearDuelPact {
                        rival_name: "Young Master Yan Qing".to_string(),
                        faction_id: "azure_cloud_sect".to_string(),
                        faction_name: "Azure Cloud Sect".to_string(),
                        due_day: cur_day + 14,
                        resolved: false,
                        won: false,
                    });
                    idx
                };

                let hero_name = self
                    .world()
                    .get::<DisplayName>(player)
                    .map_or_else(|| "Hero".to_string(), |n| n.0.clone());
                let imp_spot = crate::grid::Direction::ALL
                    .iter()
                    .map(|d| ppos.step(*d))
                    .find(|p| self.tile_map().in_bounds(*p) && self.tile_map().is_walkable(*p))
                    .unwrap_or(ppos);
                let imp_kind = if self.content().creatures.contains_key("jianghu_impostor") {
                    "jianghu_impostor"
                } else {
                    "villager"
                };
                let imp_e = self
                    .spawn_creature(imp_kind, imp_spot, false)
                    .map_err(|e| format!("{e:?}"))?;
                let impostor_sid = self.world().get::<StableId>(imp_e).map_or(0, |s| s.0);
                if let Ok(mut em) = self.world_mut().get_entity_mut(imp_e) {
                    em.insert((
                        DisplayName("Flashy Fraud".to_string()),
                        ImpostorState {
                            claims_name: hero_name.clone(),
                            boast: format!("Stand back! I am the famous {hero_name}!"),
                            settled: false,
                        },
                    ));
                }

                self.refresh_vision();
                format!(
                    "[DEV] Honor Duels, 3-Year Pacts & Qi Mishaps showcase ready! pact_idx={pact_idx} impostor_sid={impostor_sid}"
                )
            }
            "demo_backlog_gems" => {
                let player = self.player().ok_or("No active protagonist.")?;
                let ppos = self.player_pos().unwrap_or_default();
                let cur_day = (self.world().resource::<crate::systems::GameTime>().ticks
                    / crate::systems::TICKS_PER_DAY) as u32
                    + 1;
                if self.world().get::<Wallet>(player).is_none() {
                    self.world_mut().entity_mut(player).insert(Wallet::default());
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.max(200);
                }
                let needs_promo = self
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|pc| self.content().realms.get(&pc.realm))
                    .is_none_or(|r| r.order < 4);
                if needs_promo && let Some(mut pc) = self.world_mut().get_mut::<Cultivation>(player)
                {
                    pc.realm = "golden_core".to_string();
                    pc.stage = pc.stage.max(1);
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.max = q.max.max(60);
                    q.current = q.current.max(50);
                }
                {
                    let mut cd = self
                        .world_mut()
                        .resource_mut::<crate::diyu_celestial::CelestialDiyuState>();
                    cd.reincarnation_cycle = 2;
                    cd.sealed_past_life_memories = true;
                    cd.awakened_memory_pct = 75;
                    cd.incense_power = 90;
                    cd.faith_fiefdoms = 2;
                    cd.unlocked_past_life_techniques.clear();
                }
                let site_names: Vec<(u16, String)> = self
                    .world()
                    .resource::<crate::world_sim::WorldState>()
                    .sites
                    .iter()
                    .take(2)
                    .map(|s| (s.id, s.name.clone()))
                    .collect();
                {
                    let mut hd = self
                        .world_mut()
                        .resource_mut::<crate::heaven_court_depth::HeavenCourtDepthState>();
                    for (sid, sname) in site_names {
                        if !hd.faith_shrines.iter().any(|sh| sh.site_id == sid) {
                            hd.faith_shrines.push(
                                crate::heaven_court_depth::MortalFaithShrine {
                                    site_id: sid,
                                    site_name: sname,
                                    devotees: 120,
                                    crisis: None,
                                    consecrated_day: cur_day,
                                },
                            );
                        }
                    }
                }
                if self.world().get_resource::<crate::chaos::ChaosState>().is_none() {
                    self.world_mut()
                        .insert_resource(crate::chaos::ChaosState::default());
                }
                {
                    let mut cs = self.world_mut().resource_mut::<crate::chaos::ChaosState>();
                    cs.pills_escaped = cs.pills_escaped.max(1);
                    cs.pill_chaos_stage = cs.pill_chaos_stage.max(1);
                    cs.pill_chaos_rumor =
                        "Townsfolk swear a glowing elixir sprinted past the tea stall!".to_string();
                }
                let mut pill_pos = ppos;
                'find_pill: for r in [2i32, 1, 3] {
                    for dy in -r..=r {
                        for dx in -r..=r {
                            if dx.abs().max(dy.abs()) != r {
                                continue;
                            }
                            let cand = GridPos::new(ppos.x + dx, ppos.y + dy);
                            if self.tile_map().in_bounds(cand) && self.tile_map().is_walkable(cand) {
                                pill_pos = cand;
                                break 'find_pill;
                            }
                        }
                    }
                }
                let pill_sid = {
                    let mut n = self
                        .world_mut()
                        .resource_mut::<crate::sim::NextStableId>();
                    n.0 += 1;
                    n.0
                };
                self.world_mut().spawn((
                    (
                        StableId(pill_sid),
                        CreatureKind("sentient_pill".to_string()),
                        DisplayName("awakened heaven elixir".to_string()),
                        Appearance {
                            glyph: '!',
                            palette_index: 29,
                            sprite: Some("sentient_pill".to_string()),
                        },
                        pill_pos,
                    ),
                    (
                        Energy {
                            current: 0,
                            speed: 135,
                        },
                        Health {
                            current: 12,
                            max: 12,
                        },
                        Combat {
                            damage: crate::content::IntRange { min: 1, max: 1 },
                            accuracy: 50,
                            armor: 0,
                        },
                        Faction("neutral_elixirs".to_string()),
                        Vision { radius: 8 },
                    ),
                    (
                        BlocksMovement,
                        Intent::default(),
                        AutoTravel::default(),
                        Viewshed::default(),
                        SentientPill {
                            item_id: "captured_sentient_pill".to_string(),
                            turns_left: 14,
                        },
                    ),
                ));
                self.refresh_vision();
                format!("[DEV] Backlog Gems showcase ready! pill_sid={pill_sid}")
            }
            _ => return Err(format!("Unknown dev command: {cmd}")),
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
