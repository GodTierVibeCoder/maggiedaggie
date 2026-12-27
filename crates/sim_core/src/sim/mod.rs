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


pub mod spec;
pub mod views;

pub use spec::*;
pub use views::*;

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
                let tut_ch1 = config
                    .character
                    .as_ref()
                    .and_then(|s| s.tutorial_chapter)
                    == Some(1);
                if tut_ch1 && let Some(rv) = content.biomes.get("river_village") {
                    rv
                } else {
                    let settlements: Vec<&BiomeDef> =
                        content.biomes.values().filter(|b| b.kind == crate::content::BiomeKind::Settlement).collect();
                    let realms: Vec<&BiomeDef> =
                        content.biomes.values().filter(|b| b.kind == crate::content::BiomeKind::Realm).collect();
                    let pool = if settlements.is_empty() { realms } else { settlements };
                    *mapgen_rng.pick_weighted(&pool, |b| b.spawn_weight).ok_or(SimError::NoBiomes)?
                }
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
        let mut sim = Self::with_map_config_full(
            content,
            config.seed,
            &biome.id,
            layout.map.clone(),
            config.continent_size,
            config.history_years,
            config.density,
            &config.custom_sects,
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
        let is_tutorial_char = config
            .character
            .as_ref()
            .and_then(|s| s.tutorial_chapter)
            .is_some_and(|c| (1..=20).contains(&c));
        if !is_tutorial_char {
            match biome.id.as_str() {
                "azure_cloud_sect" => {
                    crate::sect_trials::ensure_sect_trial_courtyard(&mut sim, "azure_cloud_sect", "Azure Cloud Sect");
                }
                "black_wind_stronghold" => {
                    crate::sect_trials::ensure_sect_trial_courtyard(&mut sim, "black_wind_bandits", "Black Wind Stronghold");
                }
                "market_town" => {
                    crate::sect_trials::ensure_town_sect_recruiter(&mut sim, true);
                }
                "river_village" => {
                    crate::sect_trials::ensure_town_sect_recruiter(&mut sim, false);
                }
                _ => {}
            }
        }
        if let Some(spec) = &config.character {
            sim.apply_custom_family(spec);
            if let Some(ch) = spec.tutorial_chapter.filter(|c| (1..=20).contains(c)) {
                crate::tutorial::setup_tutorial_chapter(&mut sim, ch, spec.tutorial_safe_practice.unwrap_or(true));
            } else {
                if let Some(sp) = spec.tutorial_safe_practice {
                    sim.world_mut().resource_mut::<crate::tutorial::TutorialState>().safe_practice = sp;
                }
                if sim.tutorial_state().active && !sim.tutorial_state().academy_mode {
                    crate::tutorial::setup_live_guided_tutorial(&mut sim, spec);
                }
            }
        }
        if config.sect_mode {
            sim.setup_sect_frontier_start(config.sect_start_xy);
        }
        crate::main_saga::init_main_saga_state(sim.world_mut());
        if !is_tutorial_char && !config.sect_mode && biome.kind == crate::content::BiomeKind::Settlement {
            let _ = crate::main_saga::spawn_signature_companions_for_site(&mut sim, 0);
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
        Self::with_map_config_full(
            content,
            seed,
            biome_id,
            map,
            continent_size,
            history_years,
            crate::worldgen::WorldGenDensity::default(),
            &[],
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn with_map_config_full(
        content: ContentRegistry,
        seed: u64,
        biome_id: &str,
        map: TileMap,
        continent_size: crate::worldgen::ContinentSize,
        history_years: u32,
        density: crate::worldgen::WorldGenDensity,
        custom_sects: &[crate::world_history::CustomSectSpec],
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
        world.insert_resource(crate::tactical_realms::PendingTelegraphs::default());
        world.insert_resource(cultivation::PendingTribulationSpawn::default());
        world.insert_resource(crate::surfaces::SurfaceMap::default());
        world.insert_resource(crate::family::ClanState::default());
        world.insert_resource(crate::living_bonds::LivingBondsState::default());
        world.insert_resource(crate::sect_commander::SectCommanderState::default());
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
        world.insert_resource(crate::heaven_court_depth::HeavenCourtDepthState {
            mortal_continent_size: continent_size,
            ..Default::default()
        });
        let world_state = crate::world_sim::WorldState::seeded_full_configured(
            seed,
            biome_id,
            &world.resource::<ZoneName>().0,
            world.resource::<ContentRegistry>(),
            continent_size,
            history_years,
            density,
            custom_sects,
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
        world.insert_resource(crate::poi_directory::PoiDirectoryState::default());
        world.insert_resource(crate::biaoju_caravan::BiaojuState::default());
        world.insert_resource(crate::atlas_intel::AtlasIntelState::default());
        world.insert_resource(crate::continuity::DiyuContinuityState::default());
        world.insert_resource(crate::crime_justice::CrimeJusticeState::default());
        world.insert_resource(crate::dev_sandbox::DevArenaReturnState::default());
        world.insert_resource(crate::furniture::HomesteadState::default());
        world.insert_resource(crate::teahouse::TeahouseState::default());
        world.insert_resource(crate::cultivation::crucible::CultivationRitualState::default());
        world.insert_resource(crate::manuals::ManualFragmentState::default());
        world.insert_resource(crate::jianghu_code::JianghuCodeState::default());
        world.insert_resource(crate::wulin_assembly::WulinAssemblyState::default());
        world.insert_resource(crate::festivals::FestivalState::default());
        world.insert_resource(crate::legacy_arts::LegacyArtsState::default());
        world.insert_resource(crate::chaos::ChaosState::default());
        world.insert_resource(crate::world_depth::WorldDepthState::default());
        world.insert_resource(crate::companions::MenagerieState::default());
        world.insert_resource(crate::wacky_mini::WackyMiniState::default());
        world.insert_resource(crate::proc_events::ProcEventState::default());
        world.insert_resource(crate::lore_codex::LoreCodexState::default());
        world.insert_resource(crate::main_saga::MainSagaState::default());
        world.insert_resource(crate::possession::PossessionState::default());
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
                crate::sect_commander::tick_sect_commander,
                crate::world_sim::tick_world_sim,
                crate::living_bonds::tick_living_bonds,
                crate::immortal::tick_immortal,
                crate::furniture::tick_harvest_node_regrowth,
                crate::furniture::tick_wildlife_ai,
                crate::furniture::tick_homestead_and_chores,
                crate::chaos::tick_chaos,
                crate::world_depth::tick_artifact_avatar,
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
                crate::poi_directory::decide_active_pursuit,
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
    pub(crate) fn apply_character_spec(&mut self, player: Entity, world_seed: u64, spec: &CharacterSpec) {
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
            && let Some(root_id_owned) = self.content().spirit_roots.get(root_id).map(|r| r.id.clone())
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
            if bg.bonus_copper > 0
                && let Some(mut w) = self.world.get_mut::<Wallet>(player)
            {
                w.receive_copper_value(bg.bonus_copper);
            }
            if let Some((fac, rep)) = bg.bonus_rep {
                crate::social::add_reputation(&mut self.world, fac, rep);
            }
            for &(skill_id, min_lv) in bg.starting_skills {
                if self.world.get::<crate::skills::LearnedSkills>(player).is_none() {
                    self.world.entity_mut(player).insert(crate::skills::LearnedSkills::default());
                }
                if let Some(mut ls) = self.world.get_mut::<crate::skills::LearnedSkills>(player) {
                    let entry = ls.core.entry(skill_id).or_default();
                    if entry.level < min_lv {
                        entry.level = min_lv;
                    }
                }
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
        if rel == CustomFamilyRelation::Rival {
            let rname = self
                .world()
                .resource::<crate::social::SocialGraph>()
                .names
                .get(&rel_sid.0)
                .cloned()
                .unwrap_or_else(|| "Childhood Rival".to_string());
            crate::nemesis::mint_social_nemesis(
                &mut self.world,
                &rname,
                "sect_disciple",
                "azure_cloud_sect",
                45,
                "sworn starting childhood rival",
            );
        }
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
                            epithet: String::new(),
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
                    let mut p_ovr = m.portrait_override.clone();
                    let is_blood_kin = matches!(
                        m.relation,
                        CustomFamilyRelation::Parent | CustomFamilyRelation::Sibling | CustomFamilyRelation::Child
                    );
                    if is_blood_kin
                        && let Some(pp) = self.world().get::<Portrait>(player).cloned()
                    {
                        let ov = p_ovr.get_or_insert_with(Default::default);
                        ov.skin.get_or_insert(pp.skin);
                        ov.hair.get_or_insert(pp.hair);
                    }
                    let portrait = crate::portrait::build_custom_portrait(
                        self.content(),
                        seed ^ rel_sid.0,
                        m.portrait_seed.unwrap_or(rel_sid.0),
                        persona,
                        crate::species::PlayableSpecies::Human,
                        p_ovr.as_ref(),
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
                    let target_realm = match m.tier {
                        FamilyMemberTier::QiCondensation => Some("qi_condensation"),
                        FamilyMemberTier::Foundation => Some("foundation_establishment"),
                        FamilyMemberTier::GoldenCore => Some("core_formation"),
                        _ => None,
                    };
                    if let Some(rid) = target_realm
                        && self.content().realms.contains_key(rid)
                    {
                        if let Some(mut c) = self.world.get_mut::<Cultivation>(npc) {
                            c.realm = rid.to_string();
                            c.stage = 1;
                        } else {
                            self.world.entity_mut(npc).insert(Cultivation {
                                realm: rid.to_string(),
                                stage: 1,
                                progress: 0,
                                method: None,
                                breakthrough_aid: 0,
                                heart_demon: 0,
                                karma: 0,
                                golden_core_grade: None,
                                pill_repeats: std::collections::BTreeMap::new(),
                                last_spar_day: 0,
                                last_train_day: 0,
                            });
                        }
                        crate::skills::sync_npc_skills_to_realm(&mut self.world, npc);
                        cultivation::recompute_stats(&mut self.world, npc);
                    }
                    if m.tier == FamilyMemberTier::Poisoned {
                        let mer_kind = self.content().rules.meridian_kind.clone();
                        let mut clogged = 0usize;
                        if let Some(mut b) = self.world.get_mut::<Body>(npc) {
                            for p in &mut b.parts {
                                if clogged >= 2 {
                                    break;
                                }
                                if p.kind == mer_kind {
                                    p.condition = PartCondition::Blocked;
                                    clogged += 1;
                                }
                            }
                        }
                    }
                    cultivation::recompute_stats(&mut self.world, npc);
                    if m.tier == FamilyMemberTier::Poisoned
                        && let Some(mut h) = self.world.get_mut::<Health>(npc)
                    {
                        h.current = (h.max * 35 / 100).max(1);
                    } else if let Some(mut h) = self.world.get_mut::<Health>(npc) {
                        h.current = h.max;
                    }
                    if m.tier == FamilyMemberTier::BloodRival {
                        self.bond(player_sid, rel_sid, crate::social::Bond::Rival);
                        self.remember(player_sid, rel_sid, "bitter blood-feud claim", -65, false);
                        self.remember(rel_sid, player_sid, "bitter blood-feud claim", -65, false);
                    } else {
                        self.apply_custom_family_bond(player_sid, rel_sid, m.relation);
                    }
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
            let has_arrogant = traits.iter().any(|t| matches!(t.as_str(), "proud" | "cruel" | "vengeful"));
            e.insert((persona, PersonalityTraits(traits), RomancePref::default(), pstats));
            if has_arrogant && !player_controlled {
                e.insert(AuraStance::Unleashed);
            }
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
        let existing_stance = self.world.get::<AuraStance>(creature).copied();
        let default_stance = if player_controlled
            || def.ai == AiKind::Hostile
            || matches!(def.id.as_str(), "censorate_inquisitor" | "heavenly_enforcer")
        {
            AuraStance::Unleashed
        } else if matches!(
            def.id.as_str(),
            "masked_elder_assassin" | "masked_cutthroat" | "shadow_broker" | "sealed_ancient_cultivator"
        ) {
            AuraStance::Concealed
        } else {
            existing_stance.unwrap_or(AuraStance::Restrained)
        };
        self.world.entity_mut(creature).insert(default_stance);

        crate::skills::seed_npc_skills_and_signature(&mut self.world, creature, creature_id);
        cultivation::recompute_stats(&mut self.world, creature);
        if !player_controlled {
            crate::titles_epithets::seed_npc_titles_if_absent(&mut self.world, creature);
        }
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
            last_spirit_commune_tick: None,
            organ: None,
            inscribed_art: None,
            ring_soul: None,
            history: None,
            material_id: None,
            furniture_def: None,
            locked: false,
            container_sid: None,
            unappraised: false,
            stolen_from: None,
            counterfeit: false,
            counterfeit_exposed: false,
            cracked: false,
            nether_glazed: false,
            mirage_expires_day: None,
            curio: None,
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

    /// Stop recording per-command replay entries in live GUI sessions to bound RAM and save size.
    pub fn disable_replay_recording(&mut self) {
        self.replay = None;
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
            || w.get::<crate::poi_directory::ActivePursuit>(p).is_some()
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
                        self.world.entity_mut(actor).remove::<crate::poi_directory::ActivePursuit>();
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
                        let travelling = self.world.get::<AutoTravel>(actor).is_some_and(|t| t.0.is_some())
                            || self.world.get::<crate::poi_directory::ActivePursuit>(actor).is_some();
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
            let actor_waited = matches!(self.world.get::<Intent>(actor).and_then(|i| i.0), Some(Action::Wait));
            self.world.resource_mut::<CurrentActor>().0 = Some(actor);
            self.turn_schedule.run(&mut self.world);
            self.world.resource_mut::<CurrentActor>().0 = None;
            if let Some((traveller, delta)) = self.world.resource_mut::<dungeon::PendingFloorChange>().0.take() {
                if delta < 0 && self.world.resource::<crate::world_sim::WorldState>().basement_return.is_some() {
                    let _ = self.furniture_action_inner(0, crate::furniture::FurnitureAction::ExitBasement, false);
                } else if delta < 0 && self.in_auction_hall() {
                    let _ = self.furniture_action_inner(0, crate::furniture::FurnitureAction::ExitAuctionHall, false);
                } else if delta < 0 && self.in_jade_palace() {
                    let _ = self.exit_jade_palace_inner(false);
                } else if delta < 0 && self.world.resource::<crate::heaven_court_depth::HeavenCourtDepthState>().active_raid.is_some() {
                    let _ = self.exit_celestial_raid_map();
                } else if delta < 0 && self.world.get_resource::<crate::chaos::ChaosState>().is_some_and(|c| c.in_spirit_gourd) {
                    let _ = crate::chaos::exit_spirit_gourd(self);
                } else if delta < 0 && self.in_dev_arena() {
                    let tick = self.world.resource::<GameTime>().ticks;
                    self.world.resource_mut::<MessageLog>().push(
                        tick,
                        "Use Dev Sandbox (F12) -> Return to Previous Map to leave the Proving Grounds.",
                    );
                } else if delta > 0 && self.in_overworld_map() {
                    let _ = self.enter_local_tile();
                } else {
                    self.change_floor(traveller, delta);
                }
            }
            if self.world.get_resource::<crate::chaos::ChaosState>().is_some_and(|c| c.pending_gourd_toggle) {
                self.world.resource_mut::<crate::chaos::ChaosState>().pending_gourd_toggle = false;
                let _ = crate::chaos::enter_spirit_gourd(self);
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
            let mut earned_swift_turn = false;
            if (spent || !is_player)
                && let Some(mut energy) = self.world.get_mut::<Energy>(actor)
            {
                energy.current = energy.current.saturating_sub(ACTION_COST);
                if is_player && spent && energy.speed > ACTION_COST && energy.current >= ACTION_COST {
                    earned_swift_turn = true;
                }
            }
            if earned_swift_turn
                && !auto_turn
                && !self.in_overworld_map()
                && let Some(ppos) = prev_player_pos
                && self.world.get::<crate::sect::CommanderCursor>(actor).is_none()
                && let Some(mut pq) = self.world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>()
            {
                pq.push_floating(ppos, "Swift!", "qi");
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
                        crate::martial_arts::tick_choreography_turn(&mut self.world, actor, actor_waited);
                        process_events(&mut self.world);
                    }
                    crate::crime_justice::tick_crime_and_guards(self);
                    if let Some(gsid) = self
                        .world_mut()
                        .resource_mut::<crate::crime_justice::CrimeJusticeState>()
                        .pending_capture_guard
                        .take()
                    {
                        let fac = crate::crime_justice::current_settlement_faction(self.world());
                        let _ = self.imprison_player_in_settlement_brig(gsid, &fac, 3, 90);
                    }
                    let _ = crate::duels::maybe_trigger_sore_loser_ambush(self);
                }
            } else if spent && !self.in_overworld_map() {
                crate::swimming::on_actor_turn_spent(&mut self.world, actor);
                crate::martial_arts::tick_choreography_turn(&mut self.world, actor, actor_waited);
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
            e.remove::<crate::poi_directory::ActivePursuit>();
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

}
