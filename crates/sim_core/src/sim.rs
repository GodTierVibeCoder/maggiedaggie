//! [`Simulation`]: the headless facade that owns the ECS world and drives turns.

use crate::components::*;
use crate::content::{AiKind, BiomeDef, ContentRegistry, CreatureDef, ItemDef};
use crate::events::{EventQueue, MessageLog};
use crate::grid::{GridPos, TileMap};
use crate::dungeon;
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

/// Optional protagonist customisation applied deterministically right after spawn.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct CharacterSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sex: Option<Sex>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spirit_root: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traits: Vec<String>,
    /// `None` keeps default roll; `Some("")` or `Some("none")` forces no physique; `Some(id)` grants `id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physique: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_seed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub species: Option<crate::species::PlayableSpecies>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_override: Option<crate::portrait::PortraitOverride>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona_override: Option<crate::persona_stats::PersonaOverride>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub unbound_sandbox: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tutorial: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tutorial_chapter: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tutorial_safe_practice: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clan_name: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_family: Vec<CustomFamilyMemberSpec>,
}

/// Kinship or sect tie for a custom starting family member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum CustomFamilyRelation {
    Parent,
    Sibling,
    #[default]
    SwornSibling,
    Spouse,
    Child,
    Master,
    Disciple,
    Rival,
}

impl CustomFamilyRelation {
    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "parent" => Self::Parent,
            "sibling" => Self::Sibling,
            "sworn_sibling" | "sworn" => Self::SwornSibling,
            "spouse" => Self::Spouse,
            "child" => Self::Child,
            "master" => Self::Master,
            "disciple" => Self::Disciple,
            "rival" => Self::Rival,
            _ => Self::SwornSibling,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Parent => "Parent",
            Self::Sibling => "Sibling",
            Self::SwornSibling => "Sworn Sibling",
            Self::Spouse => "Spouse",
            Self::Child => "Child",
            Self::Master => "Master",
            Self::Disciple => "Disciple",
            Self::Rival => "Rival",
        }
    }
}

/// Where a custom starting family member starts in the generated world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum FamilyStartPlacement {
    #[default]
    TravelCompanion,
    HomeSettlement,
    DistantSect,
    AncestralTablet,
}

impl FamilyStartPlacement {
    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "travel_companion" | "companion" => Self::TravelCompanion,
            "home_settlement" | "home" => Self::HomeSettlement,
            "distant_sect" | "distant" => Self::DistantSect,
            "ancestral_tablet" | "tablet" => Self::AncestralTablet,
            _ => Self::TravelCompanion,
        }
    }
}

/// One player-designed starting relative, companion, rival, or ancestor tablet.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CustomFamilyMemberSpec {
    pub name: String,
    pub sex: Sex,
    pub age: u32,
    pub relation: CustomFamilyRelation,
    pub spirit_root: Option<String>,
    pub obsessive: bool,
    pub placement: FamilyStartPlacement,
}

impl Default for CustomFamilyMemberSpec {
    fn default() -> Self {
        Self {
            name: String::new(),
            sex: Sex::Female,
            age: 20,
            relation: CustomFamilyRelation::SwornSibling,
            spirit_root: None,
            obsessive: false,
            placement: FamilyStartPlacement::TravelCompanion,
        }
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Curated starting origin selectable during character creation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackgroundPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub replace_weapon: Option<&'static str>,
    pub equip_armor: &'static [&'static str],
    pub items: &'static [&'static str],
    pub method: Option<&'static str>,
}

const BACKGROUNDS: [BackgroundPreset; 10] = [
    BackgroundPreset {
        id: "river_wanderer",
        name: "River Wanderer",
        description: "A humble mortal setting out with a rusted jian, copper cash, and a warm meat bun.",
        replace_weapon: None,
        equip_armor: &[],
        items: &["copper_cash", "meat_bun"],
        method: None,
    },
    BackgroundPreset {
        id: "fallen_clan",
        name: "Fallen Clan Scion",
        description: "Carries a family spirit-iron jian, the Weeping Jade Sutra, and a treasured spirit stone.",
        replace_weapon: Some("spirit_iron_jian"),
        equip_armor: &[],
        items: &["weeping_jade_sutra", "spirit_stone"],
        method: None,
    },
    BackgroundPreset {
        id: "herbalist_disciple",
        name: "Valley Apothecary",
        description: "Wears a padded robe and packs healing pills, qi pills, meridian balm, and Breath of Renewal.",
        replace_weapon: None,
        equip_armor: &["padded_robe"],
        items: &["minor_healing_pill", "qi_gathering_pill", "meridian_mending_pill", "renewal_scroll"],
        method: None,
    },
    BackgroundPreset {
        id: "rogue_swordsman",
        name: "Sword-Sect Dropout",
        description: "Wears a bamboo hat and carries scrolls of Sword Qi and Cloud Step plus a whetstone.",
        replace_weapon: None,
        equip_armor: &["bamboo_hat"],
        items: &["sword_qi_scroll", "cloud_step_scroll", "whetstone"],
        method: None,
    },
    BackgroundPreset {
        id: "blood_cult_escapee",
        name: "Demonic Cult Escapee",
        description: "Trained in the forbidden Blood Furnace Art; carries flying needles and a heaven-opening pill.",
        replace_weapon: None,
        equip_armor: &[],
        items: &["blood_furnace_manual", "flying_needle", "heaven_opening_pill"],
        method: Some("blood_furnace_art"),
    },
    BackgroundPreset {
        id: "sect_founder_heir",
        name: "Wandering Banner-Bearer",
        description: "Prepares for sect building with a padded robe, spirit stones, copper cash, and healing pills.",
        replace_weapon: None,
        equip_armor: &["padded_robe"],
        items: &["spirit_stone", "spirit_stone", "copper_cash", "minor_healing_pill"],
        method: None,
    },
    BackgroundPreset {
        id: "master_artisan",
        name: "Feng Shui Joiner",
        description: "Seasoned town carpenter carrying seasoned planks, cut stone, forged ingots, and a workshop ticket.",
        replace_weapon: None,
        equip_armor: &["padded_robe"],
        items: &["timber_plank", "cut_stone_block", "metal_ingot", "town_furniture_ticket"],
        method: None,
    },
    BackgroundPreset {
        id: "court_scholar",
        name: "Disgraced Hanlin Scholar",
        description: "Carries a carved guqin, silk veil, ink slips, and soul-cleansing incense from capital courts.",
        replace_weapon: None,
        equip_armor: &["silk_face_veil"],
        items: &["jade_guqin_zither", "blank_jade_slip", "soul_cleansing_incense", "copper_cash"],
        method: None,
    },
    BackgroundPreset {
        id: "canal_smuggler",
        name: "Night-Ferry Smuggler",
        description: "Crosses guarded rivers by skiff with a notched dao, spirit wine, and throwing stones.",
        replace_weapon: Some("notched_dao"),
        equip_armor: &["bamboo_hat"],
        items: &["folding_spirit_skiff", "aged_spirit_wine", "throwing_stone", "copper_cash"],
        method: None,
    },
    BackgroundPreset {
        id: "tomb_delver",
        name: "Grave-Ward Seeker",
        description: "Dares trapped basements with defensive ward flags, whetstones, and bone-knitting salve.",
        replace_weapon: None,
        equip_armor: &[],
        items: &["ward_array_flag", "bone_knitting_salve", "whetstone", "minor_healing_pill"],
        method: None,
    },
];

/// Built-in protagonist backgrounds available in character creation.
pub fn character_backgrounds() -> &'static [BackgroundPreset] {
    &BACKGROUNDS
}

/// World-generation settings.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WorldConfig {
    pub seed: u64,
    /// Force a biome by id; `None` picks one using biome `spawn_weight`s.
    pub biome: Option<String>,
    /// Creature id of the protagonist body.
    pub protagonist: String,
    /// Start directly in Sect Mode (`CommanderCursor` + `SettlementJobBoard` + `ColonistAi`).
    #[serde(default)]
    pub sect_mode: bool,
    /// Optional protagonist customisation applied deterministically after spawning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character: Option<CharacterSpec>,
    /// Continental overworld dimensions preset (`Compact` 80x50, `Continental` 220x140 default, `Grand` 300x180).
    #[serde(default)]
    pub continent_size: crate::worldgen::ContinentSize,
    /// Pre-game historical years to simulate cleanly (`150` / `400` / `1000`, or Weaver pause year).
    #[serde(default = "default_history_years")]
    pub history_years: u32,
}

fn default_history_years() -> u32 {
    400
}

impl Default for WorldConfig {
    fn default() -> Self {
        Self {
            seed: 0,
            biome: None,
            protagonist: "wanderer".to_string(),
            sect_mode: false,
            character: None,
            continent_size: crate::worldgen::ContinentSize::Continental,
            history_years: 400,
        }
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
    /// Player took 1 step of an active auto-explore / auto-travel / meditation session; call `step_auto_once()`.
    AutoStepping,
    /// Every player-controlled entity is dead.
    PlayerDead,
    /// No living actors exist.
    NoActors,
    /// Hit [`MAX_TURNS_PER_ADVANCE`] while nobody is player-controlled (spectating): the world
    /// ran a full budget of turns and will never wait for input on its own.
    NoController,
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
    /// Optional sprite modifier tags (from active deviations / conditions) for overlay/tint hooks.
    pub sprite_tags: Vec<String>,
}

/// Overlay cue on the map: elemental surfaces, tribulation bolts, or Overworld landmarks/banners.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayCellView {
    pub pos: GridPos,
    pub glyph: char,
    pub palette_index: u8,
    pub label: String,
    pub sprite: Option<String>,
    pub banner: Option<String>,
}

pub struct Simulation {
    pub(crate) world: World,
    turn_schedule: Schedule,
    tick_schedule: Schedule,
    vision_schedule: Schedule,
    /// Seed + every submitted command, when the world was generated (enables replay).
    pub(crate) replay: Option<crate::save::ReplayLog>,
}

impl Simulation {
    /// Generate a new world: pick a biome, carve the active chunk, spawn protagonist, creatures and loot.
    /// Without a forced biome, runs begin in a settlement (if the mods define any) whose stairs
    /// lead down into one of its realms.
    pub fn new(content: ContentRegistry, config: WorldConfig) -> Result<Self, SimError> {
        let mut mapgen_rng = SimRng::derive(config.seed, streams::MAPGEN);
        let biome = match &config.biome {
            Some(id) => content.biomes.get(id).ok_or_else(|| SimError::UnknownBiome(id.clone()))?,
            None => {
                let settlements: Vec<&BiomeDef> =
                    content.biomes.values().filter(|b| b.kind == crate::content::BiomeKind::Settlement).collect();
                let realms: Vec<&BiomeDef> =
                    content.biomes.values().filter(|b| b.kind == crate::content::BiomeKind::Realm).collect();
                let pool = if settlements.is_empty() { realms } else { settlements };
                *mapgen_rng.pick_weighted(&pool, |b| b.spawn_weight).ok_or(SimError::NoBiomes)?
            }
        }
        .clone();
        let (chosen_species, template_cid) = crate::scenarios::resolve_species_and_template(&content, config.character.as_ref());
        let protagonist_id = if config.protagonist == "wanderer" {
            template_cid.to_string()
        } else {
            config.protagonist.clone()
        };
        if !content.creatures.contains_key(&protagonist_id) {
            return Err(SimError::UnknownCreature(protagonist_id));
        }

        // Floors: a settlement is floor 0 above its realm's floors; a realm is just its floors.
        let realm = match biome.kind {
            crate::content::BiomeKind::Settlement => {
                let options: Vec<&BiomeDef> = biome.leads_to.iter().filter_map(|id| content.biomes.get(id)).collect();
                Some((*mapgen_rng.pick_weighted(&options, |b| b.spawn_weight.max(1)).ok_or(SimError::NoBiomes)?).clone())
            }
            crate::content::BiomeKind::Realm => None,
        };
        let mut biomes = vec![biome.id.clone(); if realm.is_some() { 1 } else { biome.floors.max(1) as usize }];
        if let Some(realm) = &realm {
            biomes.extend(std::iter::repeat_n(realm.id.clone(), realm.floors.max(1) as usize));
        }
        let floors = biomes.len().min(u8::MAX as usize) as u8;

        let mut layout = dungeon::floor_layout(&biome, config.seed, 0, floors);
        if config.character.is_some() && biome.map.style == crate::content::MapStyle::RoomsAndCorridors {
            crate::mapgen::carve_surface_edge_trails(&mut layout.map);
        }
        let mut sim = Self::with_map_config(
            content,
            config.seed,
            &biome.id,
            layout.map.clone(),
            config.continent_size,
            config.history_years,
        )?;
        sim.world.resource_mut::<crate::world_sim::WorldState>().overland_active = true;
        crate::nemesis::seed_board(&mut sim.world);
        let mut zone_names = vec![sim.zone_name().to_string(); biomes.len()];
        if let Some(realm) = &realm {
            let realm_zone = sim.generate_zone_name(realm);
            for (name, id) in zone_names.iter_mut().zip(&biomes) {
                if *id == realm.id {
                    *name = realm_zone.clone();
                }
            }
        }
        {
            let mut dungeon = sim.world.resource_mut::<dungeon::Dungeon>();
            dungeon.total = floors;
            dungeon.biomes = biomes;
            dungeon.zone_names = zone_names;
        }
        let player = sim.spawn_creature(&protagonist_id, layout.rooms[0].center(), true)?;
        if chosen_species != crate::species::PlayableSpecies::Human {
            sim.world_mut()
                .entity_mut(player)
                .insert(crate::species::NonHumanState::new(chosen_species));
        }
        if let Some(spec) = &config.character {
            sim.apply_character_spec(player, config.seed, spec);
        }
        sim.populate_floor(&biome, &layout, 0, floors)?;
        crate::commerce::restock_settlement_merchants(sim.world_mut());
        crate::scenarios::apply_scenario_setup(&mut sim, config.character.as_ref());
        if let Some(spec) = &config.character {
            sim.apply_custom_family(spec);
            if let Some(ch) = spec.tutorial_chapter.filter(|c| (1..=6).contains(c)) {
                crate::tutorial::setup_tutorial_chapter(&mut sim, ch, spec.tutorial_safe_practice.unwrap_or(true));
            } else if let Some(sp) = spec.tutorial_safe_practice {
                sim.world_mut().resource_mut::<crate::tutorial::TutorialState>().safe_practice = sp;
            }
        }
        if config.sect_mode {
            let _ = sim.found_sect(None);
            let _ = sim.toggle_sect_control();
        }
        sim.replay = Some(crate::save::ReplayLog { config, commands: Vec::new() });
        Ok(sim)
    }

    /// A fresh zone name for `biome` from its place-name pool (or the biome's own name).
    fn generate_zone_name(&mut self, biome: &BiomeDef) -> String {
        let pool = biome.place_name_pool.as_ref().and_then(|p| self.content().name_pools.get(p)).cloned();
        match pool {
            Some(pool) => names::generate(&pool, &mut self.world.resource_mut::<NameRng>().0),
            None => biome.name.clone(),
        }
    }

    /// Build an empty simulation around a prepared map (for scenarios and tests).
    pub fn with_map(content: ContentRegistry, seed: u64, biome_id: &str, map: TileMap) -> Result<Self, SimError> {
        Self::with_map_config(content, seed, biome_id, map, crate::worldgen::ContinentSize::Continental, 400)
    }

    pub(crate) fn with_map_config(
        content: ContentRegistry,
        seed: u64,
        biome_id: &str,
        map: TileMap,
        continent_size: crate::worldgen::ContinentSize,
        history_years: u32,
    ) -> Result<Self, SimError> {
        if !content.biomes.contains_key(biome_id) {
            return Err(SimError::UnknownBiome(biome_id.to_string()));
        }
        let mut world = World::new();
        crate::social::install(&mut world);
        crate::nemesis::install(&mut world);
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
        world.insert_resource(dungeon::Dungeon::default());
        world.insert_resource(dungeon::RunStats::default());
        world.insert_resource(dungeon::PendingFloorChange::default());
        world.insert_resource(crate::world_sim::PendingOverlandStep::default());
        world.insert_resource(cultivation::TribulationState::default());
        world.insert_resource(cultivation::PendingTribulationSpawn::default());
        world.insert_resource(crate::surfaces::SurfaceMap::default());
        world.insert_resource(crate::family::ClanState::default());
        world.insert_resource(crate::sect::SettlementJobBoard::default());
        world.insert_resource(crate::sect::SectState::default());
        world.insert_resource(crate::sect_politics::SectPoliticsState::default());
        world.insert_resource(crate::quests::QuestLog::default());
        world.insert_resource(crate::mortal_empire::MortalEmpireState::default());
        world.insert_resource(crate::ascension_paths::AscensionPathsState::default());
        world.insert_resource(crate::tianji_scrolls::TianjiState::default());
        world.insert_resource(crate::faction_wars::FactionDiplomacyState::default());
        world.insert_resource(crate::natal_alchemy::NatalAlchemyState::default());
        world.insert_resource(crate::martial_medicine::MartialMedicineState::default());
        world.insert_resource(crate::ecology_phenomena::EcologyPhenomenaState::default());
        world.insert_resource(crate::diyu_celestial::CelestialDiyuState::default());
        world.insert_resource(crate::immortal::ImmortalState::default());
        let world_state = crate::world_sim::WorldState::seeded_full(
            seed,
            biome_id,
            &world.resource::<ZoneName>().0,
            world.resource::<ContentRegistry>(),
            continent_size,
            history_years,
        );
        world.insert_resource(world_state);
        world.insert_resource(crate::knowledge::NpcKnowledge::default());
        world.insert_resource(crate::oaths::OathLedger::default());
        world.insert_resource(crate::oaths::ObsessionLedger::default());
        world.insert_resource(crate::commerce::CommerceState::default());
        world.insert_resource(crate::skills::SkillRegistry::default());
        world.insert_resource(crate::dao_creation::CustomArtsRegistry::default());
        world.insert_resource(crate::tutorial::TutorialState::default());
        world.insert_resource(crate::scene_popups::ScenePopupQueue::default());
        let rules = world.resource::<ContentRegistry>().auto_collect.clone().unwrap_or_default();
        world.insert_resource(rules);

        let mut tick_schedule = Schedule::default();
        tick_schedule.add_systems(
            (
                grant_energy,
                tick_settlement_gossip,
                crate::surfaces::tick_surfaces_and_tribulation,
                crate::crafts::tick_crafts,
                crate::dongfu::tick_dongfu,
                crate::species::tick_species,
                crate::ascension_paths::tick_ascension_paths,
                crate::persona_stats::tick_persona_stats,
                crate::sect::tick_sect,
                crate::world_sim::tick_world_sim,
                crate::immortal::tick_immortal,
                process_events,
                despawn_dead,
            )
                .chain(),
        );

        let mut turn_schedule = Schedule::default();
        turn_schedule.add_systems(
            (
                begin_turn,
                decide_auto_travel,
                cultivation::decide_auto_meditation,
                crate::explore::decide_auto_explore,
                decide_ai_action,
                decide_neutral_action,
                decide_companion_action,
                crate::sect::decide_colonist_action,
                items::resolve_item_intent,
                cultivation::resolve_cultivation_intent,
                crate::interact::resolve_social_intent,
                crate::family::resolve_family_intent,
                crate::crafts::resolve_craft_intent,
                crate::knowledge::resolve_probe_intent,
                crate::explore::resolve_explore_intent,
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

    pub(crate) fn next_stable_id(&mut self) -> StableId {
        let mut next = self.world.resource_mut::<NextStableId>();
        next.0 += 1;
        StableId(next.0)
    }

    pub(crate) fn alloc_stable_id_pub(&mut self) -> StableId {
        self.next_stable_id()
    }

    /// Apply deterministic character-creation choices to the protagonist without touching `SimRng`.
    fn apply_character_spec(&mut self, player: Entity, world_seed: u64, spec: &CharacterSpec) {
        if let Some(raw_name) = &spec.name {
            let trimmed = raw_name.trim();
            if !trimmed.is_empty() {
                if let Some(mut dn) = self.world.get_mut::<DisplayName>(player) {
                    dn.0 = trimmed.to_string();
                }
                self.world.entity_mut(player).insert(ProperName);
            }
        }

        let mut persona = self.world.get::<Persona>(player).copied().unwrap_or(Persona { sex: Sex::Male, age: 18 });
        let species = crate::species::species_of(&self.world, player);
        let mut regen_portrait = spec.portrait_seed.is_some()
            || spec.portrait_override.is_some()
            || species != crate::species::PlayableSpecies::Human;
        if let Some(sex) = spec.sex {
            persona.sex = sex;
            regen_portrait = true;
        }
        if let Some(age) = spec.age {
            persona.age = age.max(1);
            regen_portrait = true;
        }
        if let Some(mut p) = self.world.get_mut::<Persona>(player) {
            *p = persona;
        }
        if regen_portrait
            && let Some(portrait) = crate::portrait::build_custom_portrait(
                self.content(),
                world_seed,
                spec.portrait_seed.unwrap_or(0),
                persona,
                species,
                spec.portrait_override.as_ref(),
            )
        {
            self.world.entity_mut(player).insert(portrait);
        }

        if let Some(root_id) = &spec.spirit_root
            && let Some(root_id_owned) = self.content().spirit_roots.get(root_id).filter(|r| r.progress_percent > 0).map(|r| r.id.clone())
        {
            self.world.entity_mut(player).insert(SpiritRoot(root_id_owned));
        }

        if !spec.traits.is_empty() {
            let mut chosen: Vec<String> = Vec::new();
            for tid in &spec.traits {
                let Some(tdef) = self.content().traits.get(tid) else { continue };
                if chosen.contains(&tdef.id) {
                    continue;
                }
                let conflict = chosen.iter().any(|existing| {
                    tdef.excludes.contains(existing)
                        || self.content().traits.get(existing).is_some_and(|o| o.excludes.contains(&tdef.id))
                });
                if !conflict {
                    chosen.push(tdef.id.clone());
                }
                if chosen.len() >= 2 {
                    break;
                }
            }
            if !chosen.is_empty() {
                self.world.entity_mut(player).insert(PersonalityTraits(chosen));
            }
        }

        if let Some(phys_id) = &spec.physique {
            if phys_id.is_empty() || phys_id == "none" {
                self.world.entity_mut(player).insert(InnatePhysiques::default());
            } else if let Some(pid) = self.content().physiques.get(phys_id).map(|p| p.id.clone()) {
                self.world.entity_mut(player).insert(InnatePhysiques(vec![pid]));
            }
        }

        // Apply deterministic PersonaStats from final traits/physique/species (Beauty locked early unless Unbound).
        {
            let sid = self.world.get::<StableId>(player).copied().unwrap_or(StableId(1));
            let trait_ids: Vec<String> = self
                .world
                .get::<PersonalityTraits>(player)
                .map(|t| t.0.clone())
                .unwrap_or_default();
            let phys_id = self
                .world
                .get::<InnatePhysiques>(player)
                .and_then(|p| p.0.first().cloned());
            let base = crate::persona_stats::generate_persona_stats(
                world_seed,
                sid,
                &trait_ids,
                phys_id.as_deref(),
                species,
            );
            let pstats = crate::persona_stats::apply_character_override(
                base,
                spec.persona_override.as_ref(),
                spec.unbound_sandbox,
            );
            self.world.entity_mut(player).insert(pstats);
        }

        if let Some(bg_id) = &spec.background
            && let Some(bg) = BACKGROUNDS.iter().find(|b| b.id == bg_id)
        {
            if let Some(weapon_id) = bg.replace_weapon
                && self.content().items.contains_key(weapon_id)
                && let Ok(new_w) = self.spawn_item_entity(weapon_id, None)
            {
                let old_item = self.world.get_mut::<Body>(player).and_then(|mut body| {
                    let slot = body.parts.iter_mut().find(|p| p.kind == "hand" && !p.internal)?;
                    slot.equipped.replace(new_w)
                });
                if let Some(old) = old_item {
                    if let Ok(ent) = self.world.get_entity_mut(old) {
                        ent.despawn();
                    }
                } else if let Some(mut inv) = self.world.get_mut::<Inventory>(player) {
                    inv.items.push(new_w);
                }
            }
            for armor_id in bg.equip_armor {
                if let Some(kind) = self.content().items.get(*armor_id).and_then(|d| d.equip.clone())
                    && let Ok(item) = self.spawn_item_entity(armor_id, None)
                {
                    let equipped = self.world.get_mut::<Body>(player).is_some_and(|mut body| {
                        if let Some(part) = body.parts.iter_mut().find(|p| p.kind == kind && !p.internal && p.equipped.is_none()) {
                            part.equipped = Some(item);
                            true
                        } else {
                            false
                        }
                    });
                    if !equipped && let Some(mut inv) = self.world.get_mut::<Inventory>(player) {
                        inv.items.push(item);
                    }
                }
            }
            for item_id in bg.items {
                if let Some(ck) = CurrencyKind::from_item_id(item_id) {
                    if let Some(mut w) = self.world.get_mut::<Wallet>(player) {
                        w.add(ck, 1);
                    }
                } else if self.content().items.contains_key(*item_id)
                    && let Ok(item) = self.spawn_item_entity(item_id, None)
                    && let Some(mut inv) = self.world.get_mut::<Inventory>(player)
                {
                    inv.items.push(item);
                }
            }
            if let Some(method_id) = bg.method
                && self.content().methods.contains_key(method_id)
                && let Some(mut cult) = self.world.get_mut::<Cultivation>(player)
            {
                cult.method = Some(method_id.to_string());
            }
        }

        cultivation::recompute_stats(&mut self.world, player);
        if let Some(mut h) = self.world.get_mut::<Health>(player) {
            h.current = h.max;
        }
        if let Some(mut q) = self.world.get_mut::<Qi>(player) {
            q.current = q.max;
        }
    }

    fn apply_custom_family_bond(&mut self, player_sid: StableId, rel_sid: StableId, rel: CustomFamilyRelation) {
        use crate::social::Bond;
        match rel {
            CustomFamilyRelation::Parent => self.bond(player_sid, rel_sid, Bond::Parent),
            CustomFamilyRelation::Child => self.bond(rel_sid, player_sid, Bond::Parent),
            CustomFamilyRelation::Sibling => self.bond(player_sid, rel_sid, Bond::Sibling),
            CustomFamilyRelation::SwornSibling => self.bond(player_sid, rel_sid, Bond::SwornSibling),
            CustomFamilyRelation::Spouse => self.bond(player_sid, rel_sid, Bond::Spouse),
            CustomFamilyRelation::Master => self.bond(player_sid, rel_sid, Bond::Master),
            CustomFamilyRelation::Disciple => self.bond(rel_sid, player_sid, Bond::Master),
            CustomFamilyRelation::Rival => self.bond(player_sid, rel_sid, Bond::Rival),
        }
        let opinion = if rel == CustomFamilyRelation::Rival { -55 } else { 65 };
        let reason = format!("starting {}", rel.label().to_ascii_lowercase());
        self.remember(player_sid, rel_sid, &reason, opinion, false);
        self.remember(rel_sid, player_sid, &reason, opinion, false);
    }

    /// Apply player-designed clan name and starting family/bonds from character creation.
    pub fn apply_custom_family(&mut self, spec: &CharacterSpec) {
        if let Some(clan) = spec.clan_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            self.world_mut().resource_mut::<crate::family::ClanState>().name = clan.to_string();
        }
        if spec.custom_family.is_empty() {
            return;
        }
        let Some(player) = self.player() else { return };
        let Some(player_sid) = self.world().get::<StableId>(player).copied() else { return };
        let player_pos = self.world().get::<GridPos>(player).copied().unwrap_or(GridPos::new(1, 1));
        let seed = self.seed();

        for m in spec.custom_family.iter().take(6) {
            let trimmed = m.name.trim();
            let resolved_name = if trimmed.is_empty() {
                let pool_opt = self.content().name_pools.get("jianghu_people").cloned();
                match pool_opt {
                    Some(pool) => names::generate(&pool, &mut self.world.resource_mut::<NameRng>().0),
                    None => format!("{} Kin", m.relation.label()),
                }
            } else {
                trimmed.to_string()
            };

            match m.placement {
                FamilyStartPlacement::AncestralTablet => {
                    let aid = self.next_stable_id();
                    self.world_mut().resource_mut::<crate::family::ClanState>().ancestors.push(
                        crate::family::AncestorEntry {
                            id: aid.0,
                            name: resolved_name,
                            realm: "Foundation".to_string(),
                            age: m.age.max(40),
                            cause: format!("Venerated {} Tablet", m.relation.label()),
                        },
                    );
                    if self.content().items.contains_key("ancestral_spirit_tablet")
                        && let Ok(item) = self.spawn_item_entity("ancestral_spirit_tablet", None)
                        && let Some(mut inv) = self.world.get_mut::<Inventory>(player)
                    {
                        inv.items.push(item);
                    }
                }
                FamilyStartPlacement::DistantSect => {
                    let rel_sid = self.next_stable_id();
                    let (site_id, faction) = {
                        let ws = self.world().resource::<crate::world_sim::WorldState>();
                        let site = ws
                            .sites
                            .iter()
                            .find(|s| {
                                s.id != ws.current_site
                                    && matches!(
                                        s.kind,
                                        crate::world_sim::SiteKind::Sect
                                            | crate::world_sim::SiteKind::MarketTown
                                    )
                            })
                            .or_else(|| ws.sites.iter().find(|s| s.id != ws.current_site))
                            .or_else(|| ws.sites.first());
                        site.map_or((0, "jianghu".to_string()), |s| (s.id, s.faction.clone()))
                    };
                    self.world_mut().resource_mut::<crate::world_sim::WorldState>().npcs.push(
                        crate::world_sim::BackgroundNpc {
                            id: rel_sid.0,
                            name: resolved_name.clone(),
                            faction,
                            site_id,
                            realm_idx: if matches!(m.relation, CustomFamilyRelation::Master) { 2 } else { 1 },
                            age: m.age.max(14),
                            lifespan: 140,
                            spouse: matches!(m.relation, CustomFamilyRelation::Spouse).then_some(player_sid.0),
                            children: Vec::new(),
                            rival: matches!(m.relation, CustomFamilyRelation::Rival).then_some(player_sid.0),
                            alive: true,
                            titles: vec![m.relation.label().to_string()],
                        },
                    );
                    self.world_mut()
                        .resource_mut::<crate::social::SocialGraph>()
                        .names
                        .insert(rel_sid.0, resolved_name);
                    self.apply_custom_family_bond(player_sid, rel_sid, m.relation);
                }
                FamilyStartPlacement::TravelCompanion | FamilyStartPlacement::HomeSettlement => {
                    let template = match m.relation {
                        CustomFamilyRelation::Master | CustomFamilyRelation::Rival => "sect_disciple",
                        _ => "villager",
                    };
                    let kind = if self.content().creatures.contains_key(template) {
                        template
                    } else {
                        "villager"
                    };
                    let anchor = if m.placement == FamilyStartPlacement::HomeSettlement {
                        self.tile_map()
                            .find(crate::grid::Tile::StairsDown)
                            .unwrap_or(GridPos::new(player_pos.x + 2, player_pos.y + 1))
                    } else {
                        player_pos
                    };
                    let Some(spawn_pos) = self.nearest_free_cell(anchor) else { continue };
                    let Ok(npc) = self.spawn_creature(kind, spawn_pos, false) else { continue };
                    let Some(rel_sid) = self.world().get::<StableId>(npc).copied() else { continue };
                    let persona = Persona { sex: m.sex, age: m.age.max(12) };
                    let portrait = crate::portrait::build_custom_portrait(
                        self.content(),
                        seed ^ rel_sid.0,
                        rel_sid.0,
                        persona,
                        crate::species::PlayableSpecies::Human,
                        None,
                    );
                    let valid_root = m
                        .spirit_root
                        .as_deref()
                        .filter(|id| !id.is_empty() && id != &"random" && self.content().spirit_roots.contains_key(*id))
                        .map(str::to_string);
                    {
                        let mut em = self.world.entity_mut(npc);
                        em.insert((DisplayName(resolved_name), ProperName, persona));
                        if let Some(p) = portrait {
                            em.insert(p);
                        }
                        if let Some(r_id) = valid_root {
                            em.insert(SpiritRoot(r_id));
                        }
                        if m.placement == FamilyStartPlacement::TravelCompanion
                            && m.relation != CustomFamilyRelation::Rival
                        {
                            em.insert(Companion { leader: player_sid.0 });
                        }
                        if m.obsessive {
                            if let Some(mut tr) = em.get_mut::<PersonalityTraits>() {
                                if !tr.0.iter().any(|t| t == "obsessive") {
                                    tr.0.push("obsessive".to_string());
                                }
                            } else {
                                em.insert(PersonalityTraits(vec!["obsessive".to_string()]));
                            }
                        }
                    }
                    if m.obsessive {
                        self.world_mut().resource_mut::<crate::oaths::ObsessionLedger>().0.insert(
                            rel_sid.0,
                            crate::oaths::ObsessionEntry {
                                holder: rel_sid.0,
                                target: player_sid.0,
                                obsession: 55,
                                concealment: 70,
                                mask_slipped: false,
                                stolen_keepsakes: Vec::new(),
                                last_event_day: 0,
                                resolution: None,
                            },
                        );
                    }
                    cultivation::recompute_stats(&mut self.world, npc);
                    self.apply_custom_family_bond(player_sid, rel_sid, m.relation);
                }
            }
        }
    }

    /// Spawn a creature from its content definition. Starting-gear rolls use the gameplay RNG.
    pub fn spawn_creature(&mut self, creature_id: &str, pos: GridPos, player_controlled: bool) -> Result<Entity, SimError> {
        self.spawn_creature_with_rng(creature_id, pos, player_controlled, None)
    }

    /// Spawn a creature, rolling starting gear with `rng` when given (floor generation passes the
    /// floor's own spawn stream so populating a floor never consumes gameplay randomness).
    pub(crate) fn spawn_creature_with_rng(
        &mut self,
        creature_id: &str,
        pos: GridPos,
        player_controlled: bool,
        mut rng: Option<&mut SimRng>,
    ) -> Result<Entity, SimError> {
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
                        .map(BodyPart::from_def)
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
            (body, Inventory { items: Vec::new(), capacity: def.carry_capacity }, Wallet::default(), crate::skills::LearnedSkills::default()),
        ));
        if player_controlled {
            e.insert(DirectPlayerControl);
        } else if def.ai == AiKind::Hostile {
            e.insert(HostileAi);
        } else if def.ai == AiKind::Neutral {
            e.insert((NeutralAi, Home(pos)));
        }
        if personal_name.is_some() {
            e.insert(ProperName);
        }
        let creature = e.id();

        // People get a persona, traits, spirit root, and layered portrait from their own RNG stream.
        if def.name_pool.is_some() {
            let mut rng = crate::portrait::persona_rng(self.seed(), id);
            let age = def.age.unwrap_or(crate::content::IntRange { min: 16, max: 60 });
            let persona = crate::portrait::roll_persona(&mut rng, age);
            let traits = crate::portrait::roll_traits(self.content(), &mut rng, 2);
            let root = crate::portrait::roll_spirit_root(self.content(), &mut rng, player_controlled);
            let portrait = crate::portrait::generate(self.content(), persona, &mut rng);
            let physique = if !player_controlled && def.ai == AiKind::Neutral && rng.chance(18) {
                crate::portrait::roll_physique(self.content(), &mut rng)
            } else {
                None
            };
            let is_npc_cultivator = !player_controlled && def.realm.as_deref().is_some_and(|r| r != "mortal");
            let final_root = if is_npc_cultivator && root.as_deref() == Some("no_root") {
                let mut organ_rng = crate::portrait::persona_rng(self.seed() ^ 0x096A_0001, id);
                crate::portrait::roll_spirit_root(self.content(), &mut organ_rng, true).or(root)
            } else {
                root
            };
            let final_physique = if physique.is_none() && !player_controlled && def.ai == AiKind::Hostile {
                let mut organ_rng = crate::portrait::persona_rng(self.seed() ^ 0x096A_0002, id);
                if organ_rng.chance(12) {
                    crate::portrait::roll_physique(self.content(), &mut organ_rng)
                } else {
                    None
                }
            } else {
                physique
            };
            let seed_val = self.seed();
            let mut e = self.world.entity_mut(creature);
            let pstats = crate::persona_stats::generate_persona_stats(
                seed_val,
                id,
                &traits,
                final_physique.as_deref(),
                crate::species::PlayableSpecies::Human,
            );
            e.insert((persona, PersonalityTraits(traits), RomancePref::default(), pstats));
            if !player_controlled && def.ai == AiKind::Neutral {
                let mut purse = Wallet::default();
                match def.id.as_str() {
                    "merchant" => {
                        purse.copper = rng.range_inclusive(100, 180) as u64;
                        purse.low_stones = rng.range_inclusive(6, 12) as u32;
                        purse.mid_stones = rng.range_inclusive(1, 2) as u32;
                    }
                    "shadow_broker" => {
                        purse.copper = rng.range_inclusive(150, 250) as u64;
                        purse.low_stones = rng.range_inclusive(10, 18) as u32;
                        purse.mid_stones = rng.range_inclusive(2, 4) as u32;
                    }
                    "herbalist" | "blacksmith" => {
                        purse.copper = rng.range_inclusive(45, 95) as u64;
                        purse.low_stones = rng.range_inclusive(3, 6) as u32;
                    }
                    "sect_elder" => {
                        purse.copper = rng.range_inclusive(60, 110) as u64;
                        purse.low_stones = rng.range_inclusive(5, 8) as u32;
                        purse.mid_stones = 1;
                    }
                    "village_elder" | "sect_disciple" => {
                        purse.copper = rng.range_inclusive(25, 55) as u64;
                        purse.low_stones = rng.range_inclusive(1, 2) as u32;
                    }
                    _ => {
                        purse.copper = rng.range_inclusive(12, 30) as u64;
                    }
                }
                e.insert(purse);
            }
            if let Some(root) = final_root {
                e.insert(SpiritRoot(root));
            }
            if let Some(phys) = final_physique {
                e.insert(InnatePhysiques(vec![phys]));
            } else {
                e.insert(InnatePhysiques::default());
            }
            if let Some(portrait) = portrait {
                e.insert(portrait);
            }
        }

        // Cultivation (only when the mods define a realm ladder).
        let realm = def
            .realm
            .as_ref()
            .and_then(|r| self.content().realms.get(r))
            .or_else(|| self.content().lowest_realm())
            .cloned();
        if let Some(realm) = realm {
            let core_grade = (realm.order >= 4).then(|| {
                let mut core_rng = crate::portrait::persona_rng(self.seed() ^ 0xC04E_0003, id);
                core_rng.range_inclusive(2, 6) as u8
            });
            self.world.entity_mut(creature).insert((
                Cultivation {
                    realm: realm.id.clone(),
                    stage: 0,
                    progress: 0,
                    method: def.method.clone(),
                    breakthrough_aid: 0,
                    heart_demon: 0,
                    karma: 0,
                    golden_core_grade: core_grade,
                    pill_repeats: Default::default(),
                    last_spar_day: 0,
                    last_train_day: 0,
                },
                Qi { current: realm.max_qi, max: realm.max_qi },
                Techniques(def.techniques.clone()),
                Mutations::default(),
                ThreePaths::default(),
                DaoMastery::default(),
            ));
        }

        // Starting gear. Rolls use the gameplay RNG only for chances below 100%.
        for start in &def.equipment {
            if self.roll_starting_item(start.chance, rng.as_deref_mut()) {
                let item = self.spawn_item_entity(&start.item, None)?;
                let kind = self.content().items[&start.item].equip.clone().unwrap_or_default();
                let mut body = self.world.get_mut::<Body>(creature).expect("creature has a body");
                let free = body.parts.iter().position(|p| p.kind == kind && !p.internal && p.equipped.is_none());
                match free {
                    Some(i) => body.parts[i].equipped = Some(item),
                    None => self.world.get_mut::<Inventory>(creature).expect("inventory").items.push(item),
                }
            }
        }
        for start in &def.inventory {
            if self.roll_starting_item(start.chance, rng.as_deref_mut()) {
                if let Some(ck) = CurrencyKind::from_item_id(&start.item) {
                    if let Some(mut w) = self.world.get_mut::<Wallet>(creature) {
                        w.add(ck, 1);
                    }
                } else {
                    let item = self.spawn_item_entity(&start.item, None)?;
                    self.world.get_mut::<Inventory>(creature).expect("inventory").items.push(item);
                }
            }
        }
        cultivation::recompute_stats(&mut self.world, creature);
        crate::skills::seed_npc_skills_and_signature(&mut self.world, creature, creature_id);
        Ok(creature)
    }

    fn roll_starting_item(&mut self, chance: u32, rng: Option<&mut SimRng>) -> bool {
        if chance >= 100 {
            return true;
        }
        match rng {
            Some(rng) => rng.chance(chance),
            None => self.world.resource_mut::<SimRng>().chance(chance),
        }
    }

    /// Spawn an item entity with no position (to be carried or placed). With `roll`, quality and
    /// sub-grade are rolled (loot); otherwise the standard quality and lowest sub-grade are used.
    pub(crate) fn spawn_item_entity(&mut self, item_id: &str, roll: Option<&mut SimRng>) -> Result<Entity, SimError> {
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
        let item_entity = e.id();
        if def.id == "ancient_soul_ring" {
            crate::possession::init_ring_soul_on_spawn(&mut self.world, item_entity);
        }
        Ok(item_entity)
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
        Some(ItemInstance {
            grade: grade.id.clone(),
            sub_grade,
            quality: quality.id.clone(),
            durability,
            refinement: 0,
            enchantments: Vec::new(),
            sockets: Vec::new(),
            bound_to: None,
            spirit_id: None,
            organ: None,
            inscribed_art: None,
            ring_soul: None,
            history: None,
            material_id: None,
            furniture_def: None,
            locked: false,
            container_sid: None,
            unappraised: false,
        })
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

    pub(crate) fn push_replay(&mut self, cmd: crate::save::ReplayCommand) {
        if let Some(log) = self.replay.as_mut() {
            log.commands.push(cmd);
        }
    }

    pub(crate) fn take_replay_log(&mut self) -> Option<crate::save::ReplayLog> {
        self.replay.take()
    }

    pub(crate) fn restore_replay_log(&mut self, log: Option<crate::save::ReplayLog>) {
        self.replay = log;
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

    pub fn weather_label(&self) -> &'static str {
        cultivation::current_weather(&self.world).label()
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

    /// The first (lowest stable id) player-controlled entity (or active `CommanderCursor`).
    pub fn player(&mut self) -> Option<Entity> {
        let direct = self
            .world
            .query_filtered::<(Entity, &StableId), With<DirectPlayerControl>>()
            .iter(&self.world)
            .min_by_key(|(_, id)| **id)
            .map(|(e, _)| e);
        direct.or_else(|| self.commander_cursor())
    }

    /// Position of [`Simulation::player`], if it has one.
    pub fn player_pos(&mut self) -> Option<GridPos> {
        let player = self.player()?;
        self.world.get::<GridPos>(player).copied()
    }

    pub fn wallet(&self, who: Entity) -> Option<&Wallet> {
        self.world.get::<Wallet>(who)
    }

    pub fn can_trade_with(&self, buyer: Entity, merchant: Entity) -> bool {
        crate::interact::can_trade_entities(&self.world, buyer, merchant)
    }

    pub fn trade_view(&self, buyer: Entity, merchant: Entity) -> Option<crate::interact::TradeView> {
        crate::interact::trade_view_for(&self.world, buyer, merchant)
    }

    // -----------------------------------------------------------------------
    // Turn loop
    // -----------------------------------------------------------------------

    /// Queue a command for the next player-controlled turn.
    pub fn submit(&mut self, action: Action) {
        if self.replay.is_some() {
            let recorded = crate::save::RecordedAction::from_action(&self.world, action);
            if let Some(log) = self.replay.as_mut() {
                log.commands.push(crate::save::ReplayCommand::Action(recorded));
            }
        }
        self.world.resource_mut::<PlayerCommands>().0.push_back(action);
    }

    /// Whether the active player/commander currently has an auto-mode running.
    pub fn is_auto_running(&mut self) -> bool {
        if self.all_players_dead() {
            return false;
        }
        let Some(p) = self.player() else { return false };
        let w = self.world();
        w.get::<AutoTravel>(p).is_some_and(|t| t.0.is_some())
            || w.get::<Meditating>(p).is_some()
            || w.get::<crate::explore::AutoExplore>(p).is_some()
    }

    /// Submit a player action using animated single-step playback for `Explore`/`TravelTo`/`Meditate`.
    pub fn start_interactive_action(&mut self, action: Action) -> AdvanceOutcome {
        if matches!(action, Action::Explore | Action::TravelTo(_) | Action::Meditate) {
            let recorded = crate::save::RecordedAction::from_action(&self.world, action);
            self.push_replay(crate::save::ReplayCommand::StartAuto(recorded));
            self.world.resource_mut::<PlayerCommands>().0.push_back(action);
            self.advance_interactive_cycle()
        } else {
            self.submit(action);
            self.advance_until_input()
        }
    }

    /// Advance one single step of an active auto-explore / auto-travel / meditation session.
    pub fn step_auto_once(&mut self) -> AdvanceOutcome {
        if !self.is_auto_running() {
            return if self.all_players_dead() { AdvanceOutcome::PlayerDead } else { AdvanceOutcome::AwaitingInput };
        }
        if let Some(log) = self.replay.as_mut() {
            if let Some(crate::save::ReplayCommand::AutoSteps(n)) = log.commands.last_mut() {
                *n += 1;
            } else {
                log.commands.push(crate::save::ReplayCommand::AutoSteps(1));
            }
        }
        self.advance_interactive_cycle()
    }

    /// Cancel an active animated auto-mode cleanly and record the interruption.
    pub fn cancel_auto(&mut self) {
        if let Some(p) = self.player()
            && self.is_auto_running()
        {
            self.push_replay(crate::save::ReplayCommand::CancelAuto);
            self.clear_auto_modes(p);
        }
    }

    pub(crate) fn replay_start_auto(&mut self, action: Action) {
        self.world.resource_mut::<PlayerCommands>().0.push_back(action);
        self.advance_interactive_cycle();
    }

    pub(crate) fn replay_step_auto(&mut self) {
        if self.is_auto_running() {
            self.advance_interactive_cycle();
        }
    }

    pub(crate) fn replay_cancel_auto(&mut self) {
        if let Some(p) = self.player() {
            self.clear_auto_modes(p);
        }
    }

    pub(crate) fn advance_interactive_cycle(&mut self) -> AdvanceOutcome {
        let mut taken_step = false;
        for _ in 0..100 {
            let outcome = self.advance_internal(true, &mut taken_step);
            if outcome != AdvanceOutcome::BudgetExhausted {
                return outcome;
            }
        }
        AdvanceOutcome::BudgetExhausted
    }

    /// Run actor turns until player input is needed (or another stop condition, see [`AdvanceOutcome`]).
    pub fn advance(&mut self) -> AdvanceOutcome {
        let mut ignored = false;
        self.advance_internal(false, &mut ignored)
    }

    fn advance_internal(&mut self, stop_after_player_step: bool, taken_step: &mut bool) -> AdvanceOutcome {
        let has_controller = self
            .world
            .query_filtered::<(), Or<(With<DirectPlayerControl>, With<crate::sect::CommanderCursor>)>>()
            .iter(&self.world)
            .next()
            .is_some();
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
                self.resolve_nemesis_events();
                continue;
            };

            let is_player = self.world.get::<DirectPlayerControl>(actor).is_some()
                || self.world.get::<crate::sect::CommanderCursor>(actor).is_some();
            // True when the player's turn is being driven by an auto-mode rather than a command.
            let mut auto_turn = false;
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
                        if !matches!(action, Action::Explore) {
                            self.world.entity_mut(actor).remove::<crate::explore::AutoExplore>();
                        }
                        if let Some(mut intent) = self.world.get_mut::<Intent>(actor) {
                            intent.0 = Some(action);
                        }
                    }
                    None => {
                        let travelling = self.world.get::<AutoTravel>(actor).is_some_and(|t| t.0.is_some());
                        let meditating = self.world.get::<Meditating>(actor).is_some();
                        let exploring = self.world.get::<crate::explore::AutoExplore>(actor).is_some();
                        if !travelling && !meditating && !exploring {
                            return AdvanceOutcome::AwaitingInput;
                        }
                        if stop_after_player_step && *taken_step {
                            return AdvanceOutcome::AutoStepping;
                        }
                        auto_turn = true;
                    }
                }
            }

            let prev_player_pos = is_player.then(|| self.world.get::<GridPos>(actor).copied()).flatten();
            self.world.resource_mut::<CurrentActor>().0 = Some(actor);
            self.turn_schedule.run(&mut self.world);
            self.world.resource_mut::<CurrentActor>().0 = None;
            if let Some((traveller, delta)) = self.world.resource_mut::<dungeon::PendingFloorChange>().0.take() {
                if delta < 0 && self.world.resource::<crate::world_sim::WorldState>().basement_return.is_some() {
                    let _ = self.furniture_action_inner(0, crate::furniture::FurnitureAction::ExitBasement, false);
                } else if delta > 0 && self.in_overworld_map() {
                    let _ = self.enter_local_tile();
                } else {
                    self.change_floor(traveller, delta);
                }
            }
            if let Some((dx, dy, from_pos)) = self.world.resource_mut::<crate::world_sim::PendingOverlandStep>().0.take() {
                match self.step_overland(dx, dy, Some(from_pos), false) {
                    Ok(_) => self.world.resource_mut::<TurnOutcome>().spent = true,
                    Err(msg) => {
                        let tick = self.world.resource::<GameTime>().ticks;
                        self.world.resource_mut::<MessageLog>().push(tick, msg);
                        self.world.resource_mut::<TurnOutcome>().spent = false;
                    }
                }
            }
            if let Some((spot, creature_id)) = self.world.resource_mut::<cultivation::PendingTribulationSpawn>().0.take()
                && self.content().creatures.contains_key(&creature_id)
                && let Ok(avatar) = self.spawn_creature(&creature_id, spot, false)
            {
                let (aname, _) = label(&self.world, avatar);
                push_log_seen(&mut self.world, &[avatar], format!("{} materialises from the dying storm!", capitalize_first(&aname)));
            }
            self.resolve_nemesis_events();

            let spent = self.world.resource::<TurnOutcome>().spent;
            if (spent || !is_player)
                && let Some(mut energy) = self.world.get_mut::<Energy>(actor)
            {
                energy.current = energy.current.saturating_sub(ACTION_COST);
            }
            if is_player {
                if let Some(ppos) = prev_player_pos {
                    crate::species::on_actor_acted(&mut self.world, actor, ppos);
                }
                crate::tutorial::tick_tutorial(&mut self.world);
                if self.in_overworld_map() {
                    if let Some(ppos) = prev_player_pos {
                        crate::overworld_map::on_overworld_player_turn(self, ppos, spent);
                    }
                } else if spent {
                    if self.world.get::<crate::sect::CommanderCursor>(actor).is_none() {
                        crate::swimming::on_actor_turn_spent(&mut self.world, actor);
                        process_events(&mut self.world);
                    }
                    let _ = crate::duels::maybe_trigger_sore_loser_ambush(self);
                }
            } else if spent && !self.in_overworld_map() {
                crate::swimming::on_actor_turn_spent(&mut self.world, actor);
                process_events(&mut self.world);
            }
            // An auto-mode turn that spent no time would repeat forever: end every auto-mode
            // and hand control back.
            if auto_turn && !spent {
                self.clear_auto_modes(actor);
                return AdvanceOutcome::AwaitingInput;
            }
            if stop_after_player_step && is_player && spent {
                *taken_step = true;
            }
        }
        if has_controller { AdvanceOutcome::BudgetExhausted } else { AdvanceOutcome::NoController }
    }

    /// Stop auto-travel, meditation and auto-explore for `actor`.
    pub(crate) fn clear_auto_modes(&mut self, actor: Entity) {
        if let Ok(mut e) = self.world.get_entity_mut(actor) {
            if let Some(mut travel) = e.get_mut::<AutoTravel>() {
                travel.0 = None;
            }
            e.remove::<Meditating>();
            e.remove::<crate::explore::AutoExplore>();
        }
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

    pub fn all_players_dead(&mut self) -> bool {
        if self.is_sect_mode() {
            return self
                .world
                .query_filtered::<(), (With<crate::sect::ColonistAi>, Without<Dead>)>()
                .iter(&self.world)
                .next()
                .is_none();
        }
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
        let cursor_e = self.commander_cursor();
        let player_faction = self.player().and_then(|p| self.world.get::<Faction>(p).cloned());
        let mut query = self.world.query::<(
            Entity,
            &StableId,
            &GridPos,
            &DisplayName,
            &Appearance,
            Option<&Health>,
            Option<&Faction>,
            (Has<DirectPlayerControl>, Has<CreatureKind>, Has<Dead>, Has<HostileAi>),
            (Option<&CreatureKind>, Option<&ItemKind>),
            (Option<&Mutations>, Option<&InnatePhysiques>, Has<CorpsePuppet>),
            (Option<&Portrait>, Option<&Body>, Option<&crate::persona_stats::PersonaStats>, Option<&Cultivation>),
            (Option<&PlacedFurniture>, Option<&HarvestableNode>, Option<&ItemInstance>),
        )>();
        let reg = self.world.resource::<ContentRegistry>();
        let vision = self.world.resource::<PlayerVision>();
        let mut views: Vec<EntityView> = query
            .iter(&self.world)
            .filter(|(.., (pf_opt, _, _))| !pf_opt.is_some_and(|pf| pf.concealed))
            .map(
                |(entity, id, pos, name, look, health, faction, (is_player, is_creature, dead, hostile_ai), (ckind, ikind), (mutations, physiques, is_puppet), (portrait_opt, body_opt, pstats_opt, cult_opt), (pf_opt, hn_opt, inst_opt))| {
                    let mut sprite_tags: Vec<String> = mutations
                        .map(|m| {
                            m.0.iter()
                                .filter_map(|id| reg.mutations.get(id).and_then(|d| d.sprite_tag.clone()))
                                .collect()
                        })
                        .unwrap_or_default();
                    if let Some(pf) = pf_opt {
                        sprite_tags.extend(crate::furniture::sprite_tags_for_furniture(reg, pf));
                    }
                    if let Some(hn) = hn_opt {
                        sprite_tags.extend(crate::furniture::sprite_tags_for_harvest_node(reg, hn));
                    }
                    if let Some(k) = ikind {
                        sprite_tags.extend(crate::furniture::sprite_tags_for_material_item(reg, inst_opt, &k.0));
                    }
                    if let Some(phys) = physiques {
                        sprite_tags.extend(
                            phys.0.iter().filter_map(|id| reg.physiques.get(id).and_then(|d| d.sprite_tag.clone())),
                        );
                    }
                    if is_puppet {
                        sprite_tags.push("withered_tint".to_string());
                        sprite_tags.push("eye_tint".to_string());
                    }
                    if is_creature && !dead {
                        let ck = ckind.map(|k| k.0.as_str());
                        let is_humanoid = matches!(
                            ck,
                            Some(
                                "wanderer"
                                    | "bandit"
                                    | "jackal_bandit"
                                    | "merchant"
                                    | "village_elder"
                                    | "jade_scholar"
                                    | "pill_peddler"
                                    | "shadow_broker"
                                    | "sect_elder"
                                    | "sect_disciple"
                                    | "palace_guard"
                                    | "corrupt_censor"
                                    | "villager"
                                    | "herbalist"
                                    | "blacksmith"
                                    | "imperial_guard"
                                    | "jianghu_impostor"
                            )
                        ) || is_player;
                        let nonhuman_skin = matches!(
                            ck,
                            Some(
                                "player_jiangshi"
                                    | "moss_jiangshi"
                                    | "player_plant_spirit"
                                    | "player_automaton"
                                    | "bronze_puppet"
                                    | "player_sword_spirit"
                                    | "player_heart_demon"
                                    | "natal_soul_avatar"
                            )
                        );
                        if let Some(p) = portrait_opt {
                            sprite_tags.push(format!("cloth_ramp_{}", p.cloth % 7));
                            if is_humanoid && !nonhuman_skin {
                                sprite_tags.push(format!("skin_ramp_{}", p.skin % 7));
                            }
                        }
                        if is_humanoid
                            && let Some(body) = body_opt
                        {
                                for part in &body.parts {
                                    if part.condition == PartCondition::Severed {
                                        if part.kind == "hand" {
                                            sprite_tags.push("severed_arm".to_string());
                                        }
                                        continue;
                                    }
                                    if let Some(eq) = part.equipped
                                        && let Ok(ik) = self.world.get::<ItemKind>(eq).ok_or(())
                                    {
                                        match ik.0.as_str() {
                                            "silk_face_veil" => sprite_tags.push("mask_veil".to_string()),
                                            "porcelain_fox_mask" => sprite_tags.push("mask_fox".to_string()),
                                            "bamboo_hat" => sprite_tags.push("hat_bamboo".to_string()),
                                            k if k.contains("jian") || k.contains("sword") => {
                                                sprite_tags.push("wep_sword".to_string());
                                            }
                                            k if k.contains("dao") || k.contains("sabre") => {
                                                sprite_tags.push("wep_sabre".to_string());
                                            }
                                            k if k.contains("spear") || k.contains("halberd") || k.contains("staff") => {
                                                sprite_tags.push("wep_spear".to_string());
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                            }
                        if let Some(c) = cult_opt {
                            let ord = reg.realms.get(&c.realm).map_or(0, |r| r.order);
                            if ord >= 11 {
                                sprite_tags.push("aura_immortal".to_string());
                            } else if ord >= 4 {
                                sprite_tags.push("aura_golden".to_string());
                            }
                            if c.heart_demon >= 40 {
                                sprite_tags.push("aura_demonic".to_string());
                            }
                        }
                        if pstats_opt.is_some_and(|s| s.sanity <= 35) {
                            sprite_tags.push("aura_mad".to_string());
                        }
                    }
                    EntityView {
                        entity,
                        id: *id,
                        pos: *pos,
                        name: name.0.clone(),
                        glyph: look.glyph,
                        palette_index: look.palette_index,
                        sprite: look.sprite.clone(),
                        kind: ckind.map(|k| k.0.clone()).or_else(|| ikind.map(|k| k.0.clone())),
                        health: health.map(|h| (h.current, h.max)),
                        is_player: is_player || cursor_e == Some(entity),
                        is_creature,
                        hostile: match (faction, &player_faction) {
                            (Some(f), Some(pf)) => is_creature && !dead && !is_player && hostile_ai && f != pf,
                            _ => false,
                        },
                        dead,
                        visible: vision.is_visible(*pos),
                        sprite_tags,
                    }
                },
            )
            .collect();
        views.sort_by_key(|v| (if v.dead { 0u8 } else if v.is_creature { 2 } else { 1 }, v.id));
        views
    }

    /// Map overlays for visible/explored surfaces and telegraphed Heavenly Tribulation bolts.
    pub fn overlay_views(&self) -> Vec<OverlayCellView> {
        let vision = self.player_vision();
        let mut out = Vec::new();
        for (&pos, cell) in &self.world.resource::<crate::surfaces::SurfaceMap>().0 {
            if vision.is_visible(pos)
                || (vision.is_explored(pos)
                    && matches!(cell.kind, crate::surfaces::SurfaceKind::SpiritSpring | crate::surfaces::SurfaceKind::SpiritVein))
            {
                out.push(OverlayCellView {
                    pos,
                    glyph: cell.kind.glyph(),
                    palette_index: cell.kind.palette_index(),
                    label: cell.kind.label().to_string(),
                    sprite: None,
                    banner: None,
                });
            }
        }
        if let Some(active) = &self.world.resource::<cultivation::TribulationState>().active {
            for &pos in &active.strikes {
                if vision.is_visible(pos) {
                    out.push(OverlayCellView {
                        pos,
                        glyph: '!',
                        palette_index: 29,
                        label: "impending tribulation lightning".to_string(),
                        sprite: None,
                        banner: None,
                    });
                }
            }
        }
        for (&pos, kind) in &self.world.resource::<crate::sect::SettlementJobBoard>().facilities {
            if vision.is_explored(pos) {
                out.push(OverlayCellView {
                    pos,
                    glyph: kind.glyph(),
                    palette_index: kind.palette_index(),
                    label: kind.label().to_string(),
                    sprite: None,
                    banner: None,
                });
            }
        }
        if self.in_overworld_map() {
            let is_imm = self.immortal_state().current_world != "mortal_jianghu";
            let mut site_coords = std::collections::BTreeSet::new();
            for s in &self.world_state().sites {
                if s.discovered {
                    let pos = GridPos::new(s.x, s.y);
                    site_coords.insert((s.x, s.y));
                    if vision.is_explored(pos) {
                        let sprite_key = match s.procedural_tag.as_deref() {
                            Some("herb_valley") => "ow_herb_valley",
                            Some("dragon_vein") => "ow_dragon_vein",
                            Some("ancient_tomb") => "ow_ancient_tomb",
                            Some("qiyu_stele") => "ow_qiyu_stele",
                            Some("sealed_ruin") => "ow_sealed_ruin",
                            _ => match s.kind {
                                crate::world_sim::SiteKind::Sect if is_imm => "ow_immortal_palace",
                                crate::world_sim::SiteKind::Village => "ow_village",
                                crate::world_sim::SiteKind::MarketTown => "ow_market_town",
                                crate::world_sim::SiteKind::ImperialCapital => "ow_immortal_palace",
                                crate::world_sim::SiteKind::Sect => "ow_sect_gate",
                                crate::world_sim::SiteKind::BanditFortress => "ow_bandit_stronghold",
                                crate::world_sim::SiteKind::SecretRealm | crate::world_sim::SiteKind::Wilds => {
                                    "ow_secret_realm"
                                }
                            },
                        };
                        out.push(OverlayCellView {
                            pos,
                            glyph: s.kind.symbol(),
                            palette_index: 29,
                            label: s.name.clone(),
                            sprite: Some(sprite_key.to_string()),
                            banner: Some(s.name.clone()),
                        });
                    }
                }
            }
            for &(ox, oy, cnt) in &self.world_state().dongfu_parcels {
                if cnt > 0 && !site_coords.contains(&(ox, oy)) {
                    let pos = GridPos::new(ox, oy);
                    if vision.is_explored(pos) {
                        out.push(OverlayCellView {
                            pos,
                            glyph: 'D',
                            palette_index: 30,
                            label: "Cultivator Dongfu Estate".to_string(),
                            sprite: Some("ow_dongfu_estate".to_string()),
                            banner: Some("Dongfu Abode".to_string()),
                        });
                    }
                }
            }
        } else if self.current_floor() == 0 && self.world_state().overland_active && !self.world_state().sites.is_empty() {
            let (w, h) = (self.tile_map().width(), self.tile_map().height());
            for (x, y, glyph) in [(w / 2, 0, '^'), (w / 2, h - 1, 'v'), (0, h / 2, '<'), (w - 1, h / 2, '>')] {
                let pos = GridPos::new(x, y);
                if vision.is_explored(pos)
                    && let Some((_, _, dir_word, dest)) = self.border_overland_exit(pos)
                {
                    out.push(OverlayCellView {
                        pos,
                        glyph,
                        palette_index: 29,
                        label: format!("overland road {dir_word} to {dest}"),
                        sprite: None,
                        banner: None,
                    });
                }
            }
        }
        out
    }

    /// Concise one-line hover summary for a map tile (O(tile) without cloning the whole world).
    pub fn hover_tile_summary(&mut self, pos: GridPos) -> String {
        if !self.tile_map().in_bounds(pos) || !self.is_explored(pos) {
            return String::new();
        }
        let mut parts: Vec<String> = Vec::new();
        if self.in_overworld_map() {
            let ws = self.world_state();
            if !ws.grid.is_empty() {
                parts.push(ws.grid.get(pos.x, pos.y).label().to_string());
            }
            if let Some(s) = ws.site_at(pos.x, pos.y).filter(|s| s.discovered) {
                parts.push(format!("{} ({}) — press > to enter", s.name, s.kind.label()));
            }
        }
        if self.is_visible(pos) {
            let cursor_e = self.commander_cursor();
            let player_faction = self.player().and_then(|p| self.world.get::<Faction>(p).cloned());
            let mut q = self.world.query::<(
                Entity,
                &StableId,
                &GridPos,
                &DisplayName,
                Option<&Health>,
                Option<&Faction>,
                Has<DirectPlayerControl>,
                Has<CreatureKind>,
                Has<Dead>,
                Has<HostileAi>,
            )>();
            let mut rows: Vec<(bool, StableId, String)> = q
                .iter(&self.world)
                .filter(|(_, _, p, ..)| **p == pos)
                .map(|(e, sid, _, dn, hp, fac, is_p, is_creature, dead, hostile_ai)| {
                    let is_player = is_p || cursor_e == Some(e);
                    let summary = if is_creature {
                        if dead {
                            format!("{} (corpse)", dn.0)
                        } else if let Some(h) = hp {
                            let hostile = match (fac, &player_faction) {
                                (Some(f), Some(pf)) => !is_p && hostile_ai && f != pf,
                                _ => false,
                            };
                            let tag = if is_player {
                                " [You]"
                            } else if self.world.get::<CagedCaptive>(e).is_some() {
                                " [Captive]"
                            } else if self.world.get::<CorpsePuppet>(e).is_some() {
                                " [Corpse Puppet]"
                            } else if hostile {
                                " [Hostile]"
                            } else {
                                ""
                            };
                            let shown = self
                                .world
                                .get::<crate::nemesis::NemesisMark>(e)
                                .and_then(|m| self.world.resource::<crate::nemesis::NemesisBoard>().get(m.0))
                                .map_or_else(|| dn.0.clone(), |r| format!("{} [Nemesis Lv {}]", r.title(), r.level));
                            format!("{shown}{tag} HP {}/{}", h.current, h.max)
                        } else {
                            dn.0.clone()
                        }
                    } else {
                        dn.0.clone()
                    };
                    (is_creature, *sid, summary)
                })
                .collect();
            rows.sort_by_key(|(is_creature, sid, _)| (*is_creature, *sid));
            let mut item_names: Vec<String> = Vec::new();
            for (is_creature, _, summary) in rows {
                if is_creature {
                    parts.push(summary);
                } else {
                    item_names.push(summary);
                }
            }
            if let Some(first) = item_names.first() {
                if item_names.len() == 1 {
                    parts.push(format!("Item: {first}"));
                } else {
                    parts.push(format!("Items: {first} (+{} more)", item_names.len() - 1));
                }
            }
        }
        if let Some(cell) = self.world.resource::<crate::surfaces::SurfaceMap>().get(pos)
            && (self.is_visible(pos)
                || matches!(cell.kind, crate::surfaces::SurfaceKind::SpiritSpring | crate::surfaces::SurfaceKind::SpiritVein))
        {
            parts.push(cell.kind.label().to_string());
        }
        if self.is_visible(pos)
            && self
                .world
                .resource::<cultivation::TribulationState>()
                .active
                .as_ref()
                .is_some_and(|a| a.strikes.contains(&pos))
        {
            parts.push("impending tribulation lightning".to_string());
        }
        if let Some(kind) = self.world.resource::<crate::sect::SettlementJobBoard>().facilities.get(&pos) {
            parts.push(kind.label().to_string());
        }
        match self.tile_map().get(pos) {
            crate::grid::Tile::StairsDown => parts.push("Stairs down (>)".to_string()),
            crate::grid::Tile::StairsUp => parts.push("Stairs up (<)".to_string()),
            _ => {}
        }
        if let Some((_, _, dir_word, dest)) = self.border_overland_exit(pos) {
            parts.push(format!("Overland road {dir_word} -> {dest}"));
        }
        if parts.is_empty() {
            String::new()
        } else {
        format!("Hover ({},{}): {}", pos.x, pos.y, parts.join(" · "))
        }
    }

    /// Ancestral Spirit Tablet located at or adjacent to `pos` (`entity, name, realm, incense_turns`).
    pub fn nearby_spirit_tablet(&mut self, pos: GridPos) -> Option<(Entity, String, String, u32)> {
        let mut q = self.world.query::<(Entity, &GridPos, &SpiritTablet)>();
        q.iter(&self.world)
            .filter(|(_, tpos, _)| tpos.chebyshev(pos) <= 1)
            .min_by_key(|(_, tpos, _)| tpos.chebyshev(pos))
            .map(|(e, _, t)| (e, t.ancestor_name.clone(), t.ancestor_realm.clone(), t.incense_turns))
    }

    pub fn is_personal_disciple_of(&self, master: Entity, other: Entity) -> bool {
        crate::oaths::is_personal_disciple(&self.world, master, other)
    }

    /// Known unresolved obsession level (`Some(obsession)`) when unmasked or `KNOW_INNER_HEART` pierced.
    pub fn known_obsession(&self, viewer: Entity, target: Entity) -> Option<u8> {
        let entry = crate::oaths::obsession_toward(&self.world, target, viewer)?;
        if entry.resolution.is_some() {
            return None;
        }
        let bits = crate::knowledge::effective_knowledge(&self.world, Some(viewer), target);
        (entry.mask_slipped || (bits & crate::knowledge::KNOW_INNER_HEART) != 0).then_some(entry.obsession)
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
        if self.in_overworld_map() {
            let ws = self.world_state();
            if !ws.grid.is_empty() {
                lines.push(format!("Overworld terrain: {}", ws.grid.get(pos.x, pos.y).label()));
            }
            if let Some(s) = ws.site_at(pos.x, pos.y).filter(|s| s.discovered) {
                lines.push(format!("Site: {} ({}) — press > to enter", s.name, s.kind.label()));
            }
        }
        if let Some((_, _, dir_word, dest)) = self.border_overland_exit(pos) {
            lines.push(format!("Overland border {dir_word}: leads to {dest} (walk into border edge to cross)"));
        }
        if let Some(surf) = self.world.resource::<crate::surfaces::SurfaceMap>().get(pos) {
            lines.push(format!("Surface: {}", surf.kind.label()));
        }
        if self
            .world
            .resource::<cultivation::TribulationState>()
            .active
            .as_ref()
            .is_some_and(|a| a.strikes.contains(&pos))
        {
            lines.push("Danger: Heavenly lightning is gathering on this tile!".to_string());
        }
        let here: Vec<EntityView> = self.entity_views().into_iter().filter(|v| v.pos == pos).collect();
        for view in here {
            let content = self.world.resource::<ContentRegistry>();
            let mut line = view.name.clone();
            let entity = view.entity;
            if self.world.get::<ProperName>(entity).is_some()
                && let Some(kind) = self.world.get::<CreatureKind>(entity)
                && let Some(species) = content.creatures.get(&kind.0)
            {
                line.push_str(&format!(", {}", species.name));
            }
            if view.dead {
                line.push_str(" (corpse)");
            } else if let Some((hp, max)) = view.health {
                line.push_str(&format!(" [{hp}/{max} HP]"));
            }
            if view.is_player {
                line.push_str(" (you)");
            } else if self.world.get::<CagedCaptive>(entity).is_some() {
                line.push_str(" (shackled captive)");
            } else if self.world.get::<CorpsePuppet>(entity).is_some() {
                line.push_str(" (corpse puppet)");
            } else if view.hostile {
                line.push_str(" (hostile)");
            } else if let Some(door) = self.world.get::<PrisonDoor>(entity) {
                line.push_str(&format!(" [Locked bars, HP {}]", door.hp));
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

    /// Fingerprint of the complete simulation state (everything a save captures, including RNG
    /// positions, stored floors and the explored map, but not the replay log), for determinism
    /// checks.
    pub fn state_hash(&mut self) -> u64 {
        let mut save = self.save();
        save.replay = None;
        let mut h = Fnv64::default();
        for b in save.to_json().bytes() {
            h.write_byte(b);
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
    fn write_byte(&mut self, b: u8) {
        self.0 ^= b as u64;
        self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
    }
}
