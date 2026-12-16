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
    pub has_portrait: bool,
    pub faction: String,
    pub health: Option<(i32, i32)>,
    /// Realm and stage, e.g. "Body Tempering (3rd Layer)".
    pub stage: Option<String>,
    /// Mutation badges: the guaranteed text fallback for deviation overlays.
    pub badges: Vec<String>,
    /// Meridians and dantian with their condition.
    pub internal_parts: Vec<(String, PartCondition)>,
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
        Some(ProfileView {
            entity: who,
            id,
            name: world.get::<DisplayName>(who).map(|n| n.0.clone()).unwrap_or_default(),
            species,
            description,
            persona: world.get::<Persona>(who).copied(),
            has_portrait: world.get::<Portrait>(who).is_some(),
            faction: world.get::<Faction>(who).map(|f| f.0.clone()).unwrap_or_default(),
            health: world.get::<Health>(who).map(|h| (h.current, h.max)),
            stage: cultivation.as_ref().map(|c| c.stage_label.clone()),
            badges: cultivation.map(|c| c.mutations.into_iter().map(|m| m.badge).collect()).unwrap_or_default(),
            internal_parts: crate::meridians::internal_parts(world, who),
            weapon: inventory.as_ref().and_then(|i| i.weapon.as_ref().map(|(n, d)| format!("{n} {}-{}", d.min, d.max))),
            armor: inventory.map_or(0, |i| i.armor),
            is_player,
            toward_player: player_id.filter(|_| !is_player).and_then(|p| self.relation(id, p)),
            from_player: player_id.filter(|_| !is_player).and_then(|p| self.relation(p, id)),
            relations,
        })
    }
}
