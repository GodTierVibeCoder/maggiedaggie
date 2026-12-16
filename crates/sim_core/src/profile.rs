//! Character profile: everything the profile screen shows about one creature, gathered in one
//! read-only view (identity, body, cultivation, gear, and relationships with reasons).

use crate::components::*;
use crate::social::RelationView;
use crate::sim::Simulation;
use bevy_ecs::prelude::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileView {
    pub entity: Entity,
    pub id: StableId,
    pub name: String,
    /// Species / kind name ("wanderer", "jackal-faced bandit").
    pub species: String,
    pub description: String,
    pub persona: Option<Persona>,
    pub lifespan: Option<u32>,
    pub romance_pref: Option<RomancePref>,
    pub has_portrait: bool,
    pub faction: String,
    pub health: Option<(i32, i32)>,
    /// Realm and stage, e.g. "Body Tempering (3rd Layer)".
    pub stage: Option<String>,
    /// Mutation badges: the guaranteed text fallback for deviation overlays.
    pub badges: Vec<String>,
    /// Meridians and dantian with their condition.
    pub internal_parts: Vec<(String, PartCondition)>,
    /// Personality traits: (name, description).
    pub traits: Vec<(String, String)>,
    /// Innate physiques and bloodlines: (name, description).
    pub physiques: Vec<(String, String)>,
    /// Body & Soul cultivation stages.
    pub three_paths: Option<(String, String)>,
    pub heart_demon: u32,
    pub karma: i32,
    pub daos: Vec<(String, u32)>,
    /// Spirit root name and its cultivation speed percent.
    pub spirit_root: Option<(String, u32)>,
    /// Travels with the player.
    pub companion: bool,
    /// Opinion of the player needed before they'd travel with you (people who could be asked).
    pub recruit_threshold: Option<i32>,
    /// Wielded weapon (name, damage) and total armor.
    pub weapon: Option<String>,
    pub armor: i32,
    pub is_player: bool,
    /// How this person feels about the player, if the player isn't them.
    pub toward_player: Option<RelationView>,
    /// How the player feels about them.
    pub from_player: Option<RelationView>,
    /// Other people this person has history with: (name, feelings), strongest first.
    pub relations: Vec<(String, RelationView)>,
    /// Faction reputations ("face"), for the protagonist's profile.
    pub reputation: Vec<(String, i32)>,
}

impl Simulation {
    /// Profile of any creature (people get persona, portrait and relationships).
    pub fn profile(&mut self, who: Entity) -> Option<ProfileView> {
        let id = *self.world().get::<StableId>(who)?;
        let kind = self.world().get::<CreatureKind>(who)?.0.clone();
        let (species, description) =
            self.content().creatures.get(&kind).map(|d| (d.name.clone(), d.description.clone())).unwrap_or_default();
        let player = self.player();
        let player_id = player.and_then(|p| self.world().get::<StableId>(p).copied());
        let is_player = player == Some(who);
        let cultivation = self.cultivation(who);
        let inventory = self.inventory(who);
        let world = self.world();
        let relations = self
            .relations_of(id)
            .into_iter()
            .filter(|(other, _)| Some(*other) != player_id || is_player)
            .take(8)
            .map(|(other, view)| (self.known_name(other).unwrap_or_else(|| "someone".to_string()), view))
            .collect();
        let reputation = if is_player {
            world.resource::<crate::social::Reputation>().0.iter().map(|(f, v)| (f.clone(), *v)).collect()
        } else {
            Vec::new()
        };
        let mut badges: Vec<String> = cultivation.as_ref().map(|c| c.mutations.iter().map(|m| m.badge.clone()).collect()).unwrap_or_default();
        if let Some(c) = &cultivation {
            badges.extend(c.physiques.iter().map(|p| p.badge.clone()));
            badges.extend(c.wounds.iter().cloned());
        }
        let physiques = world
            .get::<InnatePhysiques>(who)
            .map(|p| {
                p.0.iter()
                    .filter_map(|id| self.content().physiques.get(id))
                    .map(|d| (d.name.clone(), d.description.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let three_paths = cultivation.as_ref().map(|c| (c.body_stage_label.clone(), c.soul_stage_label.clone()));
        let heart_demon = cultivation.as_ref().map_or(0, |c| c.heart_demon);
        let karma = cultivation.as_ref().map_or(0, |c| c.karma);
        let daos = cultivation.as_ref().map(|c| c.daos.clone()).unwrap_or_default();
        Some(ProfileView {
            entity: who,
            id,
            name: world.get::<DisplayName>(who).map(|n| n.0.clone()).unwrap_or_default(),
            species,
            description,
            persona: world.get::<Persona>(who).copied(),
            lifespan: crate::family::lifespan_of(world, who),
            romance_pref: world.get::<RomancePref>(who).copied(),
            has_portrait: world.get::<Portrait>(who).is_some(),
            faction: world.get::<Faction>(who).map(|f| f.0.clone()).unwrap_or_default(),
            health: world.get::<Health>(who).map(|h| (h.current, h.max)),
            stage: cultivation.as_ref().map(|c| c.stage_label.clone()),
            badges,
            internal_parts: crate::meridians::internal_parts(world, who),
            traits: crate::interact::traits_of(world, who).into_iter().map(|t| (t.name, t.description)).collect(),
            physiques,
            three_paths,
            heart_demon,
            karma,
            daos,
            spirit_root: world
                .get::<SpiritRoot>(who)
                .and_then(|r| self.content().spirit_roots.get(&r.0))
                .map(|r| (r.name.clone(), r.progress_percent)),
            companion: world.get::<Companion>(who).is_some_and(|c| Some(c.leader) == player_id.map(|p| p.0)),
            recruit_threshold: (world.get::<NeutralAi>(who).is_some() && world.get::<Persona>(who).is_some())
                .then(|| crate::interact::recruit_threshold(world, who)),
            weapon: inventory.as_ref().and_then(|i| i.weapon.as_ref().map(|(n, d)| format!("{n} {}-{}", d.min, d.max))),
            armor: inventory.map_or(0, |i| i.armor),
            is_player,
            toward_player: player_id.filter(|_| !is_player).and_then(|p| self.relation(id, p)),
            from_player: player_id.filter(|_| !is_player).and_then(|p| self.relation(p, id)),
            relations,
            reputation,
        })
    }
}
