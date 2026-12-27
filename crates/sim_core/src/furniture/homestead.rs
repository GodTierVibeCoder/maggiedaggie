//! Harvest regrowth, wildlife AI, homestead ticks, doors, traps, secrets, fishing, and buried wine.

use crate::components::*;
use crate::content::{ContentRegistry, FurnitureCategory};
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::persona_stats::PersonaStats;
use crate::rng::SimRng;
use crate::save::ReplayCommand;
use crate::sim::Simulation;
use crate::skills::{SkillId, practice, skill_level};
use crate::systems::push_log;
use bevy_ecs::prelude::*;
use std::collections::BTreeSet;
use super::*;

/// Regrow depleted harvest nodes after 3 in-game days.
pub fn tick_harvest_node_regrowth(world: &mut World) {
    let ticks = world.get_resource::<crate::systems::GameTime>().map_or(0, |t| t.ticks);
    let ready: Vec<Entity> = {
        let mut q = world.query::<(Entity, &HarvestableNode)>();
        q.iter(world)
            .filter(|(_, hn)| hn.remaining == 0 && hn.regrow_at_tick > 0 && ticks >= hn.regrow_at_tick)
            .map(|(e, _)| e)
            .collect()
    };
    for e in ready {
        if let Some(mut hn) = world.get_mut::<HarvestableNode>(e) {
            hn.remaining = hn.max_remaining.max(2);
            hn.regrow_at_tick = 0;
        }
    }
}

/// Deterministic wildlife grazing and skittish fleeing AI.
pub fn tick_wildlife_ai(world: &mut World) {
    if world
        .get_resource::<crate::tutorial::TutorialState>()
        .is_some_and(|t| t.academy_mode)
    {
        return;
    }
    let ticks = world.get_resource::<crate::systems::GameTime>().map_or(0, |t| t.ticks);
    if !ticks.is_multiple_of(2) {
        return;
    }
    let mut critters: Vec<(u64, Entity, GridPos, WildlifeAi)> = {
        let mut q = world.query_filtered::<(Entity, &StableId, &GridPos, &WildlifeAi), Without<Dead>>();
        q.iter(world).map(|(e, sid, p, ai)| (sid.0, e, *p, ai.clone())).collect()
    };
    if critters.is_empty() {
        return;
    }
    critters.sort_by_key(|(sid, ..)| *sid);
    let threat_pos = world
        .query_filtered::<&GridPos, With<DirectPlayerControl>>()
        .iter(world)
        .next()
        .copied();
    let mut blocked: BTreeSet<GridPos> = world
        .query_filtered::<&GridPos, With<BlocksMovement>>()
        .iter(world)
        .copied()
        .collect();
    for (_sid, ce, cpos, mut ai) in critters {
        let dist = threat_pos.map_or(99, |tp| tp.chebyshev(cpos));
        if ai.skittish && dist <= 3 {
            ai.fleeing_turns = 3;
            if let Some(tp) = threat_pos {
                let away_dx = (cpos.x - tp.x).signum();
                let away_dy = (cpos.y - tp.y).signum();
                let dest = GridPos::new(cpos.x + away_dx, cpos.y + away_dy);
                let can_step = world.resource::<TileMap>().in_bounds(dest)
                    && world.resource::<TileMap>().get(dest).is_walkable()
                    && !blocked.contains(&dest);
                if can_step && let Some(mut gp) = world.get_mut::<GridPos>(ce) {
                    blocked.remove(&cpos);
                    blocked.insert(dest);
                    *gp = dest;
                }
            }
        } else if ai.fleeing_turns > 0 {
            ai.fleeing_turns -= 1;
        } else if ai.graze_cooldown > 0 {
            ai.graze_cooldown -= 1;
        } else {
            let dir = crate::grid::Direction::ALL[(world.resource_mut::<SimRng>().below(8)) as usize];
            let dest = cpos.step(dir);
            let within_home = ai.home_pos.is_none_or(|hp| hp.chebyshev(dest) <= 5);
            let tile = world.resource::<TileMap>().get(dest);
            let valid_tile = if ai.kind == "canal_koi" {
                matches!(tile, Tile::CanalWater | Tile::SwiftRiver)
            } else {
                matches!(tile, Tile::Floor | Tile::TallGrass | Tile::DirtTrail)
            };
            if within_home && valid_tile && !blocked.contains(&dest) && let Some(mut gp) = world.get_mut::<GridPos>(ce) {
                blocked.remove(&cpos);
                blocked.insert(dest);
                *gp = dest;
            }
            ai.graze_cooldown = 3;
        }
        if let Some(mut comp) = world.get_mut::<WildlifeAi>(ce) {
            *comp = ai;
        }
    }
}

/// Advance homestead herb beds and let `FarmHerbs` disciples tend them autonomously.
pub fn tick_homestead_and_chores(world: &mut World) {
    crate::teahouse::tick_teahouse_drink(world);
    let ticks = world.get_resource::<crate::systems::GameTime>().map_or(0, |t| t.ticks);
    if ticks == 0 || !ticks.is_multiple_of(120) {
        return;
    }
    if world.get_resource::<HomesteadState>().is_none() {
        world.insert_resource(HomesteadState::default());
    }
    let has_farmer = world
        .query_filtered::<&crate::sect::ColonistAi, Without<Dead>>()
        .iter(world)
        .any(|c| c.job == crate::sect::SectJob::FarmHerbs);
    let env_bonuses: Vec<(GridPos, u8)> = world
        .resource::<HomesteadState>()
        .herb_plots
        .iter()
        .map(|p| (p.pos, crate::crafts::crop_environment_bonuses(world, p.pos).step_bonus))
        .collect();
    let mut harvested = 0u32;
    {
        let mut hs = world.resource_mut::<HomesteadState>();
        for (plot, (_, env_step)) in hs.herb_plots.iter_mut().zip(env_bonuses) {
            let base: u8 = if has_farmer { 25 } else { 10 };
            let boost = base
                .saturating_add(env_step.saturating_mul(6))
                .saturating_add(if plot.spirit_infused { 10 } else { 0 });
            plot.growth = plot.growth.saturating_add(boost).min(100);
            if has_farmer {
                plot.tended_today = true;
            }
            if has_farmer && plot.growth >= 100 {
                plot.growth = 0;
                plot.tended_today = false;
                plot.spirit_infused = false;
                harvested += 1;
            }
        }
    }
    if harvested > 0 {
        if let Some(mut sect) = world.get_resource_mut::<crate::sect::SectState>() {
            sect.spirit_stones = sect.spirit_stones.saturating_add(harvested as i32 * 2);
        }
        push_log(world, format!("Sect disciples tend and harvest {harvested} ripe spirit herb bed(s) (+{} sect stones).", harvested * 2));
    }
}

/// Used when bumping into a tile: opens an unlocked closed `PlacedFurniture` door automatically.
pub fn try_bump_open_door(world: &mut World, actor: Entity, pos: GridPos) -> Option<String> {
    let door = world.iter_entities().find_map(|e| {
        let p = e.get::<GridPos>().copied()?;
        let pf = e.get::<PlacedFurniture>()?;
        let is_door = world
            .resource::<ContentRegistry>()
            .furniture
            .get(&pf.def_id)
            .is_some_and(|d| d.category == FurnitureCategory::Door);
        (p == pos && is_door && pf.closed).then_some((e.id(), pf.locked))
    })?;
    let (door_e, locked) = door;
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    if locked {
        let has_key = is_player && crate::crime_justice::player_has_item_kind(world, actor, "iron_prison_key");
        if !has_key {
            return Some(if is_player {
                "The door is bolted shut! Find a yamen master key or wait out the Gong Alarm.".to_string()
            } else {
                String::new()
            });
        }
        if let Some(mut pf) = world.get_mut::<PlacedFurniture>(door_e) {
            pf.locked = false;
            pf.closed = false;
        }
        if let Some(mut app) = world.get_mut::<Appearance>(door_e) {
            app.sprite = Some("furn_door_open".to_string());
        }
        world.entity_mut(door_e).remove::<BlocksMovement>();
        crate::systems::invalidate_all_viewsheds(world);
        return Some("Your yamen master key silently unbolts the locked shutter!".to_string());
    }
    if let Some(mut pf) = world.get_mut::<PlacedFurniture>(door_e) {
        pf.closed = false;
    }
    if let Some(mut app) = world.get_mut::<Appearance>(door_e) {
        app.sprite = Some("furn_door_open".to_string());
    }
    world.entity_mut(door_e).remove::<BlocksMovement>();
    crate::systems::invalidate_all_viewsheds(world);
    Some(if is_player {
        "You push the door open.".to_string()
    } else {
        String::new()
    })
}

pub(crate) fn furniture_at_or_adjacent(world: &mut World, ppos: GridPos, target_sid: u64) -> Result<(Entity, GridPos, PlacedFurniture), String> {
    let mut q = world.query::<(Entity, &StableId, &GridPos, &PlacedFurniture)>();
    q.iter(world)
        .find(|(_, sid, pos, _)| sid.0 == target_sid && pos.chebyshev(ppos) <= 1)
        .map(|(e, _, pos, pf)| (e, *pos, pf.clone()))
        .ok_or_else(|| "Stand next to that fixture to interact with it.".to_string())
}

pub(crate) fn any_faction_witness_sees(world: &mut World, faction: &str, player_pos: GridPos) -> bool {
    let mut q = world.query_filtered::<(&Faction, Option<&Viewshed>, &GridPos), (With<BlocksMovement>, Without<Dead>)>();
    q.iter(world).any(|(f, vs, pos)| {
        f.0 == faction
            && pos.chebyshev(player_pos) <= 12
            && vs.is_some_and(|v| v.visible.contains(player_pos))
    })
}

pub(super) fn turn_nearby_faction_hostile(world: &mut World, faction: &str, origin: GridPos) {
    let witnesses: Vec<Entity> = {
        let mut q = world.query_filtered::<(Entity, &Faction, &GridPos), (With<NeutralAi>, Without<Dead>)>();
        q.iter(world)
            .filter(|(_, f, pos)| f.0 == faction && pos.chebyshev(origin) <= 16)
            .map(|(e, ..)| e)
            .collect()
    };
    for e in witnesses {
        world.entity_mut(e).remove::<NeutralAi>().insert(HostileAi);
    }
}

pub(crate) fn detonate_chest_trap(world: &mut World, actor: Entity, pos: GridPos, trap: ChestTrapKind, owner: Option<&str>) -> String {
    match trap {
        ChestTrapKind::PoisonNeedle => {
            if let Some(mut hp) = world.get_mut::<Health>(actor) {
                hp.current = (hp.current - 5).max(1);
            }
            if let Some(mut ps) = world.get_mut::<PersonaStats>(actor) {
                ps.sanity = ps.sanity.saturating_sub(4);
            }
            "SNAP! A hidden Poison-Needle Spring punctures your wrist! (-5 HP)".to_string()
        }
        ChestTrapKind::ThunderTalisman => {
            if let Some(mut hp) = world.get_mut::<Health>(actor) {
                hp.current = (hp.current - 8).max(1);
            }
            "BOOM! A Thunder-Seal Trap detonates in violet sparks! (-8 HP)".to_string()
        }
        ChestTrapKind::NumbingMiasma => {
            let _ = crate::meridians::injure_specific_part_kind(world, actor, &["arm", "hand"]);
            if let Some(mut en) = world.get_mut::<Energy>(actor) {
                en.current -= 100;
            }
            "HISSS! Numbing-Miasma fumes erupt from the clasp, locking your arm!".to_string()
        }
        ChestTrapKind::SoulAlarmBell => {
            if let Some(fac) = owner {
                turn_nearby_faction_hostile(world, fac, pos);
                crate::social::add_reputation(world, fac, -15);
            }
            "CLANG! A Soul-Alarm Bell chimes across the ward, guards rush toward you!".to_string()
        }
    }
}

impl Simulation {
    /// Reveal any concealed `secret_trapdoor` within Chebyshev distance 2 of the player.
    pub fn search_nearby_secrets(&mut self) -> Result<String, String> {
        self.search_nearby_secrets_inner(true)
    }

    pub(crate) fn search_nearby_secrets_inner(&mut self, record: bool) -> Result<String, String> {
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let hidden: Vec<(Entity, String)> = self
            .world_mut()
            .query::<(Entity, &GridPos, &mut PlacedFurniture)>()
            .iter(self.world())
            .filter(|(_, p, pf)| pf.concealed && p.chebyshev(ppos) <= 2)
            .map(|(e, _, pf)| (e, pf.def_id.clone()))
            .collect();
        let count = hidden.len();
        for (e, _) in hidden {
            if let Some(mut pf) = self.world_mut().get_mut::<PlacedFurniture>(e) {
                pf.concealed = false;
            }
        }
        if record {
            self.push_replay(ReplayCommand::SearchTrapdoors);
        }
        let msg = if count > 0 {
            format!("Tapping the flagstones reveals {count} concealed cellar trapdoor(s)!")
        } else {
            "You tap along the floor and walls, finding no hidden mechanisms nearby.".to_string()
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Harvest an adjacent tree, bamboo grove, boulder, ore vein, or jade seam.
    pub fn harvest_node(&mut self, node: Entity) -> Result<String, String> {
        let sid = self.world().get::<StableId>(node).map(|s| s.0).ok_or("Invalid resource node.")?;
        self.harvest_node_inner(sid, true)
    }

    pub(crate) fn harvest_node_inner(&mut self, target_sid: u64, record: bool) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Step onto a local parcel first.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let (node_e, node_pos, data) = self
            .world_mut()
            .query::<(Entity, &StableId, &GridPos, &HarvestableNode)>()
            .iter(self.world())
            .find(|(_, sid, pos, _)| sid.0 == target_sid && pos.chebyshev(ppos) <= 1)
            .map(|(e, _, pos, h)| (e, *pos, h.clone()))
            .ok_or_else(|| "Stand next to the tree, rock, or ore vein to harvest it.".to_string())?;

        if data.remaining == 0 {
            return Err("That resource node is depleted and still regrowing.".to_string());
        }
        let g_skill = match data.node_kind.as_str() {
            "herb_patch" => SkillId::Herbalism,
            "ore_vein" | "jade_seam" | "stone_outcrop" => SkillId::Mining,
            "fishing_spot" => SkillId::Fishing,
            _ => SkillId::Logging,
        };
        let matching_tool = match data.node_kind.as_str() {
            "herb_patch" => Some("jade_sickle"),
            "ore_vein" | "jade_seam" | "stone_outcrop" => Some("spirit_pickaxe"),
            "tree" | "timber_tree" | "bamboo_grove" => Some("woodcutter_axe"),
            _ => None,
        };
        let has_tool = matching_tool.is_some_and(|tid| {
            let in_inv = self.world().get::<Inventory>(player).is_some_and(|inv| {
                inv.items.iter().any(|&it| self.world().get::<ItemKind>(it).is_some_and(|k| k.0 == tid))
            });
            let eq = self.world().get::<Body>(player).is_some_and(|b| {
                b.equipped().any(|it| self.world().get::<ItemKind>(it).is_some_and(|k| k.0 == tid))
            });
            in_inv || eq
        });
        let g_pwr = crate::skills::effective_skill_power(skill_level(self.world(), player, g_skill));
        let bonus_yield = self.world_mut().resource_mut::<SimRng>().chance((12 + g_pwr * 3).clamp(10, 85) as u32);
        let qty = (if bonus_yield { 2 } else { 1 }) + usize::from(has_tool);
        let use_mat = data.node_kind != "herb_patch";
        let spawn_id = if self.content().items.contains_key(&data.yield_item) {
            data.yield_item.as_str()
        } else {
            "lingzhi"
        };
        let item_base_name = self.content().items[spawn_id].name.clone();
        let mat_name = self
            .content()
            .materials
            .get(&data.material)
            .map_or(data.material.as_str(), |m| m.name.as_str())
            .to_string();
        for _ in 0..qty {
            if let Ok(item_e) = self.spawn_item(spawn_id, ppos) {
                if use_mat {
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(item_e) {
                        inst.material_id = Some(data.material.clone());
                    }
                    if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(item_e) {
                        dn.0 = format!("{mat_name} {item_base_name}");
                    }
                }
                if let Ok(mut e) = self.world_mut().get_entity_mut(item_e) {
                    e.remove::<GridPos>();
                }
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(item_e);
                }
            }
        }
        // Small chance for Miners to uncover a raw spirit stone inside ore/jade seams (boosted by pickaxe).
        let mut extra_note = String::new();
        let shard_odds = ((8 + g_pwr) + if has_tool { 15 } else { 0 }).min(55) as u32;
        if matches!(data.node_kind.as_str(), "ore_vein" | "jade_seam")
            && self.world_mut().resource_mut::<SimRng>().chance(shard_odds)
            && self.content().items.contains_key("spirit_stone")
            && let Ok(st_e) = self.spawn_item("spirit_stone", ppos)
        {
            if let Ok(mut e) = self.world_mut().get_entity_mut(st_e) {
                e.remove::<GridPos>();
            }
            if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                inv.items.push(st_e);
            }
            extra_note = " + 1 bonus spirit stone!".to_string();
        }

        practice(self.world_mut(), player, g_skill, 2);
        practice(self.world_mut(), player, SkillId::HeavyImpact, 1);
        crate::cultivation::gain_body_exp(self.world_mut(), player, 2);
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_HARVESTED_NODE);

        let exhausted = data.remaining <= 1;
        let in_realm = self.biome().kind == crate::content::BiomeKind::Realm;
        if exhausted {
            if in_realm {
                let _ = self.world_mut().despawn(node_e);
            } else {
                let regrow_tick = self.world().resource::<crate::systems::GameTime>().ticks + crate::systems::TICKS_PER_DAY * 3;
                if let Some(mut hn) = self.world_mut().get_mut::<HarvestableNode>(node_e) {
                    hn.remaining = 0;
                    hn.regrow_at_tick = regrow_tick;
                    if hn.max_remaining == 0 {
                        hn.max_remaining = 3;
                    }
                }
                self.world_mut().entity_mut(node_e).remove::<BlocksMovement>();
            }
        } else if let Some(mut hn) = self.world_mut().get_mut::<HarvestableNode>(node_e) {
            hn.remaining -= 1;
        }
        if record {
            self.push_replay(ReplayCommand::HarvestNode(target_sid));
        }
        let item_label = self
            .content()
            .items
            .get(spawn_id)
            .map_or_else(|| spawn_id.to_string(), |i| i.name.clone());
        let suffix = if exhausted { " (exhausted)" } else { "" };
        let disp_name = if use_mat {
            format!("{mat_name} {item_label}")
        } else {
            item_label.clone()
        };
        let qty_str = if qty > 1 { format!("{qty}× ") } else { String::new() };
        let msg = format!("Harvested {qty_str}{disp_name} at [{},{}]{extra_note}{suffix}.", node_pos.x, node_pos.y);
        self.world_mut()
            .resource_mut::<crate::scene_popups::ScenePopupQueue>()
            .push_floating(node_pos, format!("+{qty} {item_label}"), "loot");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Fish at an adjacent water tile (`CanalWater` / `SwiftRiver` / `HotSpring`) using a fishing rod or bare hands.
    pub fn fish_at_water(&mut self, water_pos: GridPos) -> Result<String, String> {
        self.fish_at_water_inner(water_pos, true)
    }

    pub(crate) fn fish_at_water_inner(&mut self, water_pos: GridPos, record: bool) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Enter a local river or canal parcel first.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        if ppos.chebyshev(water_pos) > 1 {
            return Err("Stand beside the water bank to cast your line.".to_string());
        }
        let tile = self.tile_map().get(water_pos);
        if !matches!(tile, Tile::CanalWater | Tile::SwiftRiver | Tile::HotSpring) {
            return Err("That tile is not fishable water.".to_string());
        }
        let has_rod = self.world().get::<Inventory>(player).is_some_and(|inv| {
            inv.items.iter().any(|e| self.world().get::<ItemKind>(*e).is_some_and(|k| k.0 == "bamboo_fishing_rod"))
        }) || self.world().get::<Body>(player).is_some_and(|b| {
            b.equipped().any(|e| self.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "bamboo_fishing_rod"))
        });
        let has_gu_lure = self.world().get::<Inventory>(player).is_some_and(|inv| {
            inv.items.iter().any(|e| self.world().get::<ItemKind>(*e).is_some_and(|k| k.0.contains("gu_") || k.0.contains("spirit_moss") || k.0.contains("herb")))
        });
        let weather = crate::world_depth::active_weather_for_player(self.world());
        let fish_lv = skill_level(self.world(), player, SkillId::Fishing);
        let pwr = crate::skills::effective_skill_power(fish_lv);
        let (_, _, _, _, _, gu_luck) = crate::gu_worms::active_gu_bonuses(self.world(), player);
        let has_angler = self
            .world()
            .get::<crate::destiny::DestinyFate>(player)
            .is_some_and(|f| f.has_boon("golden_angler"));
        let bait_bonus = if has_gu_lure { 14 } else { 0 };
        let angler_catch = if has_angler { 6 } else { 0 };
        let catch_chance = (if has_rod { 58 } else { 32 } + pwr * 2 + bait_bonus + angler_catch + weather.rare_fishing_bonus()).min(96) as u32;
        self.world_mut().resource_mut::<crate::systems::GameTime>().ticks += 15;
        practice(self.world_mut(), player, SkillId::Fishing, if has_rod { 4 } else { 2 });

        let roll = self.world_mut().resource_mut::<SimRng>().range_inclusive(1, 100) as u32;
        let msg = if roll <= catch_chance {
            let rare_roll = self.world_mut().resource_mut::<SimRng>().range_inclusive(1, 100) as u32;
            let rare_boost = (weather.rare_fishing_bonus()
                + if has_gu_lure { 8 } else { 0 }
                + gu_luck.max(-20) / 2
                + if has_angler { 4 } else { 0 })
                .max(0) as u32;
            if rare_roll <= 3 && self.content().creatures.contains_key("jackal_bandit") {
                let dry_spot = Direction::ALL.iter().map(|d| ppos.step(*d)).find(|p| {
                    self.tile_map().is_walkable(*p)
                        && !matches!(
                            self.tile_map().get(*p),
                            Tile::CanalWater | Tile::SwiftRiver | Tile::HotSpring
                        )
                });
                if let Some(ds) = dry_spot
                    && let Ok(sm) = self.spawn_creature("jackal_bandit", ds, false)
                {
                    self.world_mut()
                        .entity_mut(sm)
                        .remove::<HostileAi>()
                        .insert((NeutralAi, Home(ds)));
                    if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(sm) {
                        dn.0 = "Half-Drowned Black-Wind Smuggler".to_string();
                    }
                    if let Some(pouch) = crate::items::spawn_standard_item(self.world_mut(), "storage_pouch")
                        && let Some(mut sinv) = self.world_mut().get_mut::<Inventory>(sm)
                    {
                        sinv.items.push(pouch);
                    }
                    push_log(
                        self.world_mut(),
                        "Your hook snags a half-drowned Black-Wind smuggler by the collar! Gasping, he crawls onto the bank.",
                    );
                }
            }
            let caught_id = if rare_roll <= (6 + pwr as u32 + rare_boost / 2).min(38) && self.content().items.contains_key("golden_whisker_catfish") {
                "golden_whisker_catfish"
            } else if rare_roll <= (11 + rare_boost / 3) && self.content().items.contains_key("inscribed_jade_slip") {
                "inscribed_jade_slip"
            } else if rare_roll <= (16 + rare_boost / 3) && self.content().items.contains_key("storage_pouch") {
                "storage_pouch"
            } else if self.content().items.contains_key("spirit_carp") {
                "spirit_carp"
            } else {
                "meat_bun"
            };
            let cname = self.content().items.get(caught_id).map_or(caught_id, |d| d.name.as_str()).to_string();
            if let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), caught_id)
                && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
            {
                inv.items.push(ie);
            }
            self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(ppos, format!("+{cname}"), "loot");
            let method = if has_rod { "Your bamboo rod bends, " } else { "Lunging bare-handed into the ripples, " };
            let bait_note = if has_gu_lure { " [Herb/Gu Bait]" } else { "" };
            let w_note = if weather.rare_fishing_bonus() > 0 { format!(" [{}]", weather.label()) } else { String::new() };
            format!("{method}you land a {cname}!{bait_note}{w_note}")
        } else {
            let hint = if has_rod { "" } else { " (Craft a fishing rod to improve odds.)" };
            format!("The water ripples quietly; nothing bites this cast.{hint}")
        };
        if record {
            self.push_replay(ReplayCommand::FishAtWater(water_pos));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Bury a carried `aged_spirit_wine` jar in your Dongfu/Spirit-Gourd cellar to mature across years.
    pub fn bury_spirit_wine(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let wine_e = self
            .world()
            .get::<Inventory>(player)
            .and_then(|inv| {
                inv.items.iter().copied().find(|&e| {
                    self.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "aged_spirit_wine")
                })
            })
            .ok_or("Carry a jar of Aged Spirit Wine first (brew via Alchemy/Kitchen).")?;
        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.retain(|&x| x != wine_e);
        }
        self.world_mut().despawn(wine_e);
        let day = self.world().resource::<crate::systems::GameTime>().day() as u32;
        let mut hs = self.world_mut().resource_mut::<HomesteadState>();
        let id = hs.next_wine_id.max(1);
        hs.next_wine_id = id + 1;
        let label = format!("Cellar Jar #{id}");
        hs.buried_wines.push(BuriedWineJar {
            id,
            label: label.clone(),
            buried_day: day,
            dilation_bonus_days: 0,
        });
        let msg = format!("Sealed and buried {label} beneath cool jade earth. (10 days = 1 cellar year!)");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Unearth a maturing spirit wine jar for scaled cultivation progress, Qi, and Sanity bonuses.
    pub fn unearth_aged_wine(&mut self, jar_id: u64) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let day = self.world().resource::<crate::systems::GameTime>().day() as u32;
        let jar = {
            let mut hs = self.world_mut().resource_mut::<HomesteadState>();
            let pos = hs
                .buried_wines
                .iter()
                .position(|j| j.id == jar_id)
                .ok_or("Buried wine jar not found.")?;
            hs.buried_wines.remove(pos)
        };
        let yrs = jar.years_aged(day);
        let tier = jar.tier_label(day);
        let (prog, san, hd) = match yrs {
            0..=9 => (4, 8, 2),
            10..=29 => (10, 14, 6),
            30..=49 => (18, 20, 10),
            50..=99 => (28, 26, 16),
            _ => (45, 35, 24),
        };
        if let Some(mut c) = self.world_mut().get_mut::<crate::components::Cultivation>(player) {
            c.progress += prog;
            c.heart_demon = c.heart_demon.saturating_sub(hd);
        }
        if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
            ps.sanity = (ps.sanity + san).min(100);
        }
        let msg = format!("Unearthed {} ({yrs}-yr {tier}): +{prog} Dao prog, +{san} Sanity, -{hd} Heart Demon!", jar.label);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
