//! [`Simulation`]: the headless facade that owns the ECS world and drives turns.

use crate::components::*;
use crate::content::{AiKind, BiomeDef, ContentRegistry, CreatureDef, ItemDef};
use crate::events::{EventQueue, MessageLog};
use crate::grid::{GridPos, TileMap};
use crate::mapgen;
use crate::cultivation;
use crate::names::{self, NameRng};
use crate::items;
use crate::rng::{SimRng, WorldSeed, splitmix64, streams};
use crate::systems::*;
use bevy_ecs::prelude::*;
use std::collections::VecDeque;
use std::fmt;

/// Upper bound on actor turns processed by one [`Simulation::advance`] call.
pub const MAX_TURNS_PER_ADVANCE: u32 = 10_000;

/// World-generation settings.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WorldConfig {
    pub seed: u64,
    /// Force a biome by id; `None` picks one using biome `spawn_weight`s.
    pub biome: Option<String>,
    /// Creature id of the protagonist body.
    pub protagonist: String,
}

impl Default for WorldConfig {
    fn default() -> Self {
        Self { seed: 0, biome: None, protagonist: "wanderer".to_string() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimError {
    UnknownBiome(String),
    UnknownCreature(String),
    UnknownItem(String),
    NoBiomes,
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SimError::UnknownBiome(id) => write!(f, "unknown biome `{id}`"),
            SimError::UnknownCreature(id) => write!(f, "unknown creature `{id}`"),
            SimError::UnknownItem(id) => write!(f, "unknown item `{id}`"),
            SimError::NoBiomes => write!(f, "no biomes are loaded"),
        }
    }
}

impl std::error::Error for SimError {}

/// Why [`Simulation::advance`] returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvanceOutcome {
    /// A `DirectPlayerControl` entity is ready and the command queue is empty.
    AwaitingInput,
    /// Every player-controlled entity is dead.
    PlayerDead,
    /// No living actors exist.
    NoActors,
    /// Hit [`MAX_TURNS_PER_ADVANCE`]; call again to keep simulating.
    BudgetExhausted,
}

/// Id of the biome the active chunk belongs to.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct ActiveBiome(pub String);

/// Generated name of the active zone (e.g. "Hall of Shattered Jade").
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct ZoneName(pub String);

/// Commands queued by the human for whichever `DirectPlayerControl` entity acts next.
#[derive(Resource, Debug, Default)]
pub struct PlayerCommands(pub VecDeque<Action>);

#[derive(Resource, Debug, Default)]
pub(crate) struct NextStableId(pub(crate) u64);

/// Read-only view of an entity for renderers and UIs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityView {
    pub entity: Entity,
    pub id: StableId,
    pub pos: GridPos,
    pub name: String,
    pub glyph: char,
    pub palette_index: u8,
    pub sprite: Option<String>,
    /// Content id of the creature/item definition (default sprite key).
    pub kind: Option<String>,
    pub health: Option<(i32, i32)>,
    pub is_player: bool,
    pub is_creature: bool,
    /// Hostile relative to the first player-controlled entity's faction.
    pub hostile: bool,
    pub dead: bool,
    /// Currently visible to the player's side (always true when nobody is player-controlled).
    pub visible: bool,
}

pub struct Simulation {
    world: World,
    turn_schedule: Schedule,
    tick_schedule: Schedule,
    vision_schedule: Schedule,
    /// Seed + every submitted command, when the world was generated (enables replay).
    pub(crate) replay: Option<crate::save::ReplayLog>,
}

impl Simulation {
    /// Generate a new world: pick a biome, carve the active chunk, spawn protagonist, creatures and loot.
    pub fn new(content: ContentRegistry, config: WorldConfig) -> Result<Self, SimError> {
        let mut mapgen_rng = SimRng::derive(config.seed, streams::MAPGEN);
        let biome = match &config.biome {
            Some(id) => content.biomes.get(id).ok_or_else(|| SimError::UnknownBiome(id.clone()))?,
            None => {
                let biomes: Vec<&BiomeDef> = content.biomes.values().collect();
                *mapgen_rng.pick_weighted(&biomes, |b| b.spawn_weight).ok_or(SimError::NoBiomes)?
            }
        }
        .clone();
        if !content.creatures.contains_key(&config.protagonist) {
            return Err(SimError::UnknownCreature(config.protagonist));
        }

        let generated = mapgen::rooms_and_corridors(&biome.map, &mut mapgen_rng);
        let mut sim = Self::with_map(content, config.seed, &biome.id, generated.map)?;

        let start = generated.rooms[0].center();
        sim.spawn_creature(&config.protagonist, start, true)?;

        let mut rng = SimRng::derive(config.seed, streams::SPAWNING);
        for (i, room) in generated.rooms.iter().enumerate() {
            if i > 0 {
                let count = rng.range_inclusive(biome.creatures_per_room.min, biome.creatures_per_room.max);
                for _ in 0..count {
                    let Some(entry) = rng.pick_weighted(&biome.spawns, |s| s.weight) else { break };
                    if let Some(pos) = sim.find_free_cell(room, &mut rng) {
                        sim.spawn_creature(&entry.creature, pos, false)?;
                    }
                }
            }
            let count = rng.range_inclusive(biome.items_per_room.min, biome.items_per_room.max);
            for _ in 0..count {
                let Some(entry) = rng.pick_weighted(&biome.loot, |l| l.weight) else { break };
                let pos = room.random_cell(&mut rng);
                sim.spawn_loot(&entry.item, pos, &mut rng)?;
            }
        }
        sim.replay = Some(crate::save::ReplayLog { config, commands: Vec::new() });
        Ok(sim)
    }

    /// Build an empty simulation around a prepared map (for scenarios and tests).
    pub fn with_map(content: ContentRegistry, seed: u64, biome_id: &str, map: TileMap) -> Result<Self, SimError> {
        if !content.biomes.contains_key(biome_id) {
            return Err(SimError::UnknownBiome(biome_id.to_string()));
        }
        let mut world = World::new();
        let mut name_rng = NameRng(SimRng::derive(seed, streams::NAMES));
        let biome = &content.biomes[biome_id];
        let zone_name = biome
            .place_name_pool
            .as_ref()
            .and_then(|pool| content.name_pools.get(pool))
            .map(|pool| names::generate(pool, &mut name_rng.0))
            .unwrap_or_else(|| biome.name.clone());
        world.insert_resource(ZoneName(zone_name));
        world.insert_resource(name_rng);
        world.insert_resource(content);
        world.insert_resource(WorldSeed(seed));
        world.insert_resource(SimRng::derive(seed, streams::GAMEPLAY));
        world.insert_resource(ActiveBiome(biome_id.to_string()));
        world.insert_resource(PlayerVision::for_map(&map));
        world.insert_resource(map);
        world.insert_resource(GameTime::default());
        world.insert_resource(CurrentActor::default());
        world.insert_resource(TurnOutcome::default());
        world.insert_resource(EventQueue::default());
        world.insert_resource(MessageLog::default());
        world.insert_resource(PlayerCommands::default());
        world.insert_resource(NextStableId::default());

        let mut tick_schedule = Schedule::default();
        tick_schedule.add_systems(grant_energy);

        let mut turn_schedule = Schedule::default();
        turn_schedule.add_systems(
            (
                begin_turn,
                decide_auto_travel,
                cultivation::decide_auto_meditation,
                decide_ai_action,
                items::resolve_item_intent,
                cultivation::resolve_cultivation_intent,
                resolve_intent,
                process_events,
                despawn_dead,
            )
                .chain(),
        );

        let mut vision_schedule = Schedule::default();
        vision_schedule.add_systems(update_vision);

        Ok(Self { world, turn_schedule, tick_schedule, vision_schedule, replay: None })
    }

    fn next_stable_id(&mut self) -> StableId {
        let mut next = self.world.resource_mut::<NextStableId>();
        next.0 += 1;
        StableId(next.0)
    }

    /// Spawn a creature from its content definition.
    pub fn spawn_creature(&mut self, creature_id: &str, pos: GridPos, player_controlled: bool) -> Result<Entity, SimError> {
        let def: CreatureDef = self
            .content()
            .creatures
            .get(creature_id)
            .cloned()
            .ok_or_else(|| SimError::UnknownCreature(creature_id.to_string()))?;
        let id = self.next_stable_id();
        let start_energy = if player_controlled { ACTION_COST } else { 0 };
        let personal_name = def.name_pool.as_ref().and_then(|pool_id| {
            let pool = self.content().name_pools.get(pool_id)?.clone();
            Some(names::generate(&pool, &mut self.world.resource_mut::<NameRng>().0))
        });
        let body = Body {
            parts: def
                .body
                .as_ref()
                .and_then(|plan| self.content().body_plans.get(plan))
                .map(|plan| {
                    plan.parts
                        .iter()
                        .map(|p| BodyPart { id: p.id.clone(), name: p.name.clone(), kind: p.kind.clone(), equipped: None })
                        .collect()
                })
                .unwrap_or_default(),
        };
        let mut e = self.world.spawn((
            (
                id,
                CreatureKind(def.id.clone()),
                DisplayName(personal_name.clone().unwrap_or_else(|| def.name.clone())),
                Appearance { glyph: def.glyph, palette_index: def.palette_index.0, sprite: def.sprite.clone() },
                pos,
            ),
            (
                Energy { current: start_energy, speed: def.speed },
                Health { current: def.max_hp, max: def.max_hp },
                Combat { damage: def.damage, accuracy: def.accuracy, armor: def.armor },
                Faction(def.faction.clone()),
                Vision { radius: def.sight_radius },
            ),
            (BlocksMovement, Intent::default(), AutoTravel::default(), Viewshed::default()),
            (body, Inventory { items: Vec::new(), capacity: def.carry_capacity }),
        ));
        if player_controlled {
            e.insert(DirectPlayerControl);
        } else if def.ai == AiKind::Hostile {
            e.insert(HostileAi);
        }
        if personal_name.is_some() {
            e.insert(ProperName);
        }
        let creature = e.id();

        // Cultivation (only when the mods define a realm ladder).
        let realm = def
            .realm
            .as_ref()
            .and_then(|r| self.content().realms.get(r))
            .or_else(|| self.content().lowest_realm())
            .cloned();
        if let Some(realm) = realm {
            self.world.entity_mut(creature).insert((
                Cultivation { realm: realm.id.clone(), stage: 0, progress: 0, method: def.method.clone(), breakthrough_aid: 0 },
                Qi { current: realm.max_qi, max: realm.max_qi },
                Techniques(def.techniques.clone()),
                Mutations::default(),
            ));
        }

        // Starting gear. Rolls use the gameplay RNG only for chances below 100%.
        for start in &def.equipment {
            if self.roll_starting_item(start.chance) {
                let item = self.spawn_item_entity(&start.item, None)?;
                let kind = self.content().items[&start.item].equip.clone().unwrap_or_default();
                let mut body = self.world.get_mut::<Body>(creature).expect("creature has a body");
                let free = body.parts.iter().position(|p| p.kind == kind && p.equipped.is_none());
                match free {
                    Some(i) => body.parts[i].equipped = Some(item),
                    None => self.world.get_mut::<Inventory>(creature).expect("inventory").items.push(item),
                }
            }
        }
        for start in &def.inventory {
            if self.roll_starting_item(start.chance) {
                let item = self.spawn_item_entity(&start.item, None)?;
                self.world.get_mut::<Inventory>(creature).expect("inventory").items.push(item);
            }
        }
        cultivation::recompute_stats(&mut self.world, creature);
        Ok(creature)
    }

    fn roll_starting_item(&mut self, chance: u32) -> bool {
        chance >= 100 || self.world.resource_mut::<SimRng>().chance(chance)
    }

    /// Spawn an item entity with no position (to be carried or placed). With `roll`, quality and
    /// sub-grade are rolled (loot); otherwise the standard quality and lowest sub-grade are used.
    fn spawn_item_entity(&mut self, item_id: &str, roll: Option<&mut SimRng>) -> Result<Entity, SimError> {
        let def: ItemDef =
            self.content().items.get(item_id).cloned().ok_or_else(|| SimError::UnknownItem(item_id.to_string()))?;
        let instance = self.new_instance(&def, roll);
        let id = self.next_stable_id();
        let mut e = self.world.spawn((
            id,
            ItemKind(def.id.clone()),
            DisplayName(def.name.clone()),
            Appearance { glyph: def.glyph, palette_index: def.palette_index.0, sprite: def.sprite.clone() },
        ));
        if let Some(instance) = instance {
            e.insert(instance);
        }
        if let Some(charges) = def.charges {
            e.insert(Charges(charges));
        }
        Ok(e.id())
    }

    /// Spawn an item lying on the ground (standard quality).
    pub fn spawn_item(&mut self, item_id: &str, pos: GridPos) -> Result<Entity, SimError> {
        let item = self.spawn_item_entity(item_id, None)?;
        self.world.entity_mut(item).insert(pos);
        Ok(item)
    }

    /// Spawn loot with rolled quality and sub-grade.
    pub fn spawn_loot(&mut self, item_id: &str, pos: GridPos, rng: &mut SimRng) -> Result<Entity, SimError> {
        let item = self.spawn_item_entity(item_id, Some(rng))?;
        self.world.entity_mut(item).insert(pos);
        Ok(item)
    }

    /// Build per-instance item state (`None` if the mods define no grades or qualities).
    fn new_instance(&self, def: &ItemDef, roll: Option<&mut SimRng>) -> Option<ItemInstance> {
        let reg = self.content();
        let grade = reg.grade_of(def)?;
        let (quality, sub_grade) = match roll {
            Some(rng) => {
                let mut qualities: Vec<&crate::content::QualityDef> = reg.qualities.values().collect();
                qualities.sort_by_key(|q| q.order);
                let quality = rng.pick_weighted(&qualities, |q| q.spawn_weight).copied()?;
                // Lower sub-grades are more common: weights n, n-1, ..., 1.
                let n = grade.sub_grades.len() as u32;
                let steps: Vec<u32> = (0..n).collect();
                let sub = rng.pick_weighted(&steps, |i| n - i).copied().unwrap_or(0);
                (quality, sub as u8)
            }
            None => (reg.standard_quality()?, 0),
        };
        let durability = def.durability.map(|base| {
            let max = ((base as u64 * quality.durability_percent as u64) / 100).max(1) as u32;
            Durability { current: max, max }
        });
        Some(ItemInstance { grade: grade.id.clone(), sub_grade, quality: quality.id.clone(), durability, refinement: 0 })
    }

    fn find_free_cell(&mut self, room: &mapgen::Room, rng: &mut SimRng) -> Option<GridPos> {
        let occupied: Vec<GridPos> = self
            .world
            .query_filtered::<&GridPos, With<BlocksMovement>>()
            .iter(&self.world)
            .copied()
            .collect();
        (0..12).map(|_| room.random_cell(rng)).find(|p| !occupied.contains(p))
    }

    // -----------------------------------------------------------------------
    // Accessors
    // -----------------------------------------------------------------------

    pub fn world(&self) -> &World {
        &self.world
    }

    /// Mutable world access for advanced callers (debug tools, scenario setup).
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    pub fn content(&self) -> &ContentRegistry {
        self.world.resource::<ContentRegistry>()
    }

    pub fn tile_map(&self) -> &TileMap {
        self.world.resource::<TileMap>()
    }

    pub fn biome(&self) -> &BiomeDef {
        let id = &self.world.resource::<ActiveBiome>().0;
        &self.content().biomes[id]
    }

    /// Generated name of the active zone.
    pub fn zone_name(&self) -> &str {
        &self.world.resource::<ZoneName>().0
    }

    pub fn log(&self) -> &MessageLog {
        self.world.resource::<MessageLog>()
    }

    pub fn time(&self) -> GameTime {
        *self.world.resource::<GameTime>()
    }

    pub fn seed(&self) -> u64 {
        self.world.resource::<WorldSeed>().0
    }

    /// What the player's side currently sees and has explored.
    pub fn player_vision(&self) -> &PlayerVision {
        self.world.resource::<PlayerVision>()
    }

    pub fn is_visible(&self, pos: GridPos) -> bool {
        self.player_vision().is_visible(pos)
    }

    pub fn is_explored(&self, pos: GridPos) -> bool {
        self.player_vision().is_explored(pos)
    }

    /// Recompute viewsheds and player visibility now (normally done automatically by `advance`).
    pub fn refresh_vision(&mut self) {
        self.vision_schedule.run(&mut self.world);
    }

    /// The first (lowest stable id) player-controlled entity, alive or dead.
    pub fn player(&mut self) -> Option<Entity> {
        self.world
            .query_filtered::<(Entity, &StableId), With<DirectPlayerControl>>()
            .iter(&self.world)
            .min_by_key(|(_, id)| **id)
            .map(|(e, _)| e)
    }

    // -----------------------------------------------------------------------
    // Turn loop
    // -----------------------------------------------------------------------

    /// Queue a command for the next player-controlled turn.
    pub fn submit(&mut self, action: Action) {
        if self.replay.is_some() {
            let recorded = crate::save::RecordedAction::from_action(&self.world, action);
            if let Some(log) = self.replay.as_mut() {
                log.commands.push(recorded);
            }
        }
        self.world.resource_mut::<PlayerCommands>().0.push_back(action);
    }

    /// Run actor turns until player input is needed (or another stop condition, see [`AdvanceOutcome`]).
    pub fn advance(&mut self) -> AdvanceOutcome {
        for _ in 0..MAX_TURNS_PER_ADVANCE {
            self.vision_schedule.run(&mut self.world);
            if self.all_players_dead() {
                self.world.resource_mut::<PlayerCommands>().0.clear();
                return AdvanceOutcome::PlayerDead;
            }
            let Some(actor) = self.select_ready_actor() else {
                if !self.any_living_actor() {
                    return AdvanceOutcome::NoActors;
                }
                self.tick_schedule.run(&mut self.world);
                continue;
            };

            let is_player = self.world.get::<DirectPlayerControl>(actor).is_some();
            if is_player && self.world.get::<Intent>(actor).is_some_and(|i| i.0.is_none()) {
                let command = self.world.resource_mut::<PlayerCommands>().0.pop_front();
                match command {
                    Some(action) => {
                        if !matches!(action, Action::TravelTo(_))
                            && let Some(mut travel) = self.world.get_mut::<AutoTravel>(actor)
                        {
                            travel.0 = None;
                        }
                        if !matches!(action, Action::Meditate) {
                            self.world.entity_mut(actor).remove::<Meditating>();
                        }
                        if let Some(mut intent) = self.world.get_mut::<Intent>(actor) {
                            intent.0 = Some(action);
                        }
                    }
                    None => {
                        let travelling = self.world.get::<AutoTravel>(actor).is_some_and(|t| t.0.is_some());
                        let meditating = self.world.get::<Meditating>(actor).is_some();
                        if !travelling && !meditating {
                            return AdvanceOutcome::AwaitingInput;
                        }
                    }
                }
            }

            self.world.resource_mut::<CurrentActor>().0 = Some(actor);
            self.turn_schedule.run(&mut self.world);
            self.world.resource_mut::<CurrentActor>().0 = None;

            let spent = self.world.resource::<TurnOutcome>().spent;
            if (spent || !is_player)
                && let Some(mut energy) = self.world.get_mut::<Energy>(actor)
            {
                energy.current -= ACTION_COST;
            }
        }
        AdvanceOutcome::BudgetExhausted
    }

    /// Ready actor with the most energy; ties go to the lowest stable id.
    fn select_ready_actor(&mut self) -> Option<Entity> {
        self.world
            .query_filtered::<(Entity, &Energy, &StableId), Without<Dead>>()
            .iter(&self.world)
            .filter(|(_, energy, _)| energy.current >= ACTION_COST)
            .max_by(|a, b| a.1.current.cmp(&b.1.current).then(b.2.cmp(a.2)))
            .map(|(e, ..)| e)
    }

    fn any_living_actor(&mut self) -> bool {
        self.world.query_filtered::<(), (With<Energy>, Without<Dead>)>().iter(&self.world).next().is_some()
    }

    fn all_players_dead(&mut self) -> bool {
        let mut players = self.world.query_filtered::<Has<Dead>, With<DirectPlayerControl>>();
        let mut any = false;
        for dead in players.iter(&self.world) {
            if !dead {
                return false;
            }
            any = true;
        }
        any
    }

    // -----------------------------------------------------------------------
    // Views
    // -----------------------------------------------------------------------

    /// All positioned entities, items first then creatures, each ordered by stable id.
    pub fn entity_views(&mut self) -> Vec<EntityView> {
        let player_faction = self.player().and_then(|p| self.world.get::<Faction>(p).cloned());
        let vision = self.world.resource::<PlayerVision>().clone();
        let mut views: Vec<EntityView> = self
            .world
            .query::<(
                Entity,
                &StableId,
                &GridPos,
                &DisplayName,
                &Appearance,
                Option<&Health>,
                Option<&Faction>,
                Has<DirectPlayerControl>,
                Has<CreatureKind>,
                Has<Dead>,
                Option<&CreatureKind>,
                Option<&ItemKind>,
            )>()
            .iter(&self.world)
            .map(|(entity, id, pos, name, look, health, faction, is_player, is_creature, dead, ckind, ikind)| EntityView {
                entity,
                id: *id,
                pos: *pos,
                name: name.0.clone(),
                glyph: look.glyph,
                palette_index: look.palette_index,
                sprite: look.sprite.clone(),
                kind: ckind.map(|k| k.0.clone()).or_else(|| ikind.map(|k| k.0.clone())),
                health: health.map(|h| (h.current, h.max)),
                is_player,
                is_creature,
                hostile: match (faction, &player_faction) {
                    (Some(f), Some(pf)) => is_creature && !is_player && f != pf,
                    _ => false,
                },
                dead,
                visible: vision.is_visible(*pos),
            })
            .collect();
        views.sort_by_key(|v| (v.is_creature, v.id));
        views
    }

    /// Plain-text description of a cell, for inspect UIs.
    pub fn describe_tile(&mut self, pos: GridPos) -> Vec<String> {
        let map = self.tile_map();
        if !map.in_bounds(pos) {
            return vec!["Nothing but the edge of the world.".to_string()];
        }
        if !self.is_explored(pos) {
            return vec!["You haven't explored there.".to_string()];
        }
        let biome_name = self.biome().name.clone();
        let tile_label = capitalize_first(map.get(pos).label());
        if !self.is_visible(pos) {
            return vec![format!("{tile_label} ({biome_name}) — remembered; you can't see it right now.")];
        }
        let mut lines = vec![format!("{tile_label} ({biome_name})")];
        let content = self.content().clone();
        for view in self.entity_views().into_iter().filter(|v| v.pos == pos) {
            let mut line = view.name.clone();
            let entity = view.entity;
            if self.world.get::<ProperName>(entity).is_some()
                && let Some(kind) = self.world.get::<CreatureKind>(entity)
                && let Some(species) = content.creatures.get(&kind.0)
            {
                line.push_str(&format!(", {}", species.name));
            }
            if let Some((hp, max)) = view.health {
                line.push_str(&format!(" [{hp}/{max} HP]"));
            }
            if view.is_player {
                line.push_str(" (you)");
            } else if view.hostile {
                line.push_str(" (hostile)");
            }
            let entity = view.entity;
            let description = if let Some(kind) = self.world.get::<CreatureKind>(entity) {
                content.creatures.get(&kind.0).map(|d| d.description.clone())
            } else if let Some(kind) = self.world.get::<ItemKind>(entity) {
                content.items.get(&kind.0).map(|d| format!("{} — {}", d.category.label(), d.description))
            } else {
                None
            };
            if let Some(desc) = description.filter(|d| !d.is_empty()) {
                line.push_str(": ");
                line.push_str(&desc);
            }
            if !view.is_player
                && let Some(inv) = self.inventory(entity)
            {
                let worn: Vec<String> = inv.equipped.iter().filter_map(|s| s.item.as_ref().map(|i| i.name.clone())).collect();
                if !worn.is_empty() {
                    line.push_str(&format!(" Equipped: {}.", worn.join(", ")));
                }
            }
            lines.push(line);
        }
        lines
    }

    /// Order-independent fingerprint of the simulation state, for determinism checks.
    pub fn state_hash(&mut self) -> u64 {
        let mut h = Fnv64::default();
        h.write(self.time().ticks);
        for view in self.entity_views() {
            h.write(view.id.0);
            h.write(view.pos.x as u64);
            h.write(view.pos.y as u64);
            if let Some(inv) = self.inventory(view.entity) {
                for slot in &inv.equipped {
                    h.write(slot.item.as_ref().map_or(0, |i| i.id.0));
                }
                for item in &inv.carried {
                    h.write(item.id.0);
                    h.write(item.charges.map_or(u64::MAX, u64::from));
                }
            }
            if let Some((hp, max)) = view.health {
                h.write(hp as u64);
                h.write(max as u64);
            }
            h.write(view.dead as u64);
            if let Some(energy) = self.world.get::<Energy>(view.entity) {
                h.write(energy.current as u64);
            }
            if let Some(qi) = self.world.get::<Qi>(view.entity) {
                h.write(qi.current as u64);
            }
            if let Some(cult) = self.world.get::<Cultivation>(view.entity) {
                h.write(cult.progress as u64);
                h.write(cult.realm.len() as u64);
            }
        }
        for entry in self.log().entries() {
            h.write(entry.tick);
            for b in entry.text.bytes() {
                h.write(b as u64);
            }
        }
        splitmix64(h.0)
    }
}

fn capitalize_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Minimal FNV-1a (64-bit) over u64 words.
struct Fnv64(u64);

impl Default for Fnv64 {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv64 {
    fn write(&mut self, v: u64) {
        for b in v.to_le_bytes() {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
}
