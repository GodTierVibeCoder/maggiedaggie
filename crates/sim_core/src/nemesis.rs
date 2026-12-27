//! V2.5 Nemesis System, *Shadow of War*-style rivals for the Jianghu.
//!
//! Hostile *people* who survive the player (escape talismans, being left for dead), defeat them
//! (capture, ransom, trophies), or slay their companions are promoted onto a ranked,
//! faction-sorted [`NemesisBoard`]. Off-screen they train, duel each other for rank, return
//! scarred from "death", and occasionally ambush the player, more often the deeper their grudge.
//!
//! Every roll uses a per-event `streams::NEMESIS` RNG derived from the world seed, an event salt
//! and the current tick, so the gameplay RNG stream is never consumed by nemesis bookkeeping.

use crate::components::*;
use crate::content::{ContentRegistry, IntRange};
use crate::grid::{GridPos, Tile};
use crate::names;
use crate::rng::{SimRng, WorldSeed, streams};
use crate::save::{EntitySave, ReplayCommand, save_entity, spawn_entities};
use crate::sim::{Simulation, ZoneName};
use crate::systems::{GameTime, TICKS_PER_DAY, capitalize, label, push_log, push_log_seen};
use crate::world_sim::{ChronicleEntry, SiteKind, WorldState};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const RANK_LABELS: [&str; 5] = ["Roaming Blade", "Enforcer Captain", "Hall Master", "Warlord Elder", "Sovereign"];
pub const MAX_RANK: u8 = 4;
const MAX_LEVEL: u8 = 30;
const MAX_HISTORY: usize = 16;
/// One reprieve from death per this many days; otherwise defeat is permanent.
pub const CAPTURE_COOLDOWN_DAYS: u32 = 30;
/// Minimum days between uninvited ambushes.
pub const AMBUSH_GAP_DAYS: u32 = 7;

const SEED_EPITHETS: [&str; 10] = [
    "Iron-Fang",
    "the Grinning Blade",
    "Nine-Fingers",
    "Black Lotus",
    "the Silent",
    "Bonecrusher",
    "Red Sash",
    "Wolf-Eye",
    "Thousand Cuts",
    "the Smiling Viper",
];
const SCARS: [&str; 6] = [
    "jagged sword scar across the face",
    "burn-scarred sword arm",
    "milky, ruined eye",
    "chest stitched shut with copper wire",
    "limp from a shattered knee",
    "throat ringed with a noose scar",
];

/// Marks a creature on the active map as a [`NemesisRecord`] by board id.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NemesisMark(pub u64);

/// Strengths and weaknesses that change how a nemesis fights (hidden until learned).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NemesisTrait {
    IronSkin,
    Ferocious,
    Swift,
    EscapeArtist,
    Unyielding,
    Hawkeyed,
    ScarHardened,
    Cowardly,
    Brittle,
    Sluggish,
    Reckless,
    GlassJaw,
}

const STRENGTHS: [NemesisTrait; 6] = [
    NemesisTrait::IronSkin,
    NemesisTrait::Ferocious,
    NemesisTrait::Swift,
    NemesisTrait::EscapeArtist,
    NemesisTrait::Unyielding,
    NemesisTrait::Hawkeyed,
];
const WEAKNESSES: [NemesisTrait; 5] =
    [NemesisTrait::Cowardly, NemesisTrait::Brittle, NemesisTrait::Sluggish, NemesisTrait::Reckless, NemesisTrait::GlassJaw];

impl NemesisTrait {
    pub fn label(self) -> &'static str {
        match self {
            Self::IronSkin => "Iron Skin",
            Self::Ferocious => "Ferocious",
            Self::Swift => "Swift",
            Self::EscapeArtist => "Escape Artist",
            Self::Unyielding => "Unyielding",
            Self::Hawkeyed => "Hawk-Eyed",
            Self::ScarHardened => "Scar-Hardened",
            Self::Cowardly => "Cowardly",
            Self::Brittle => "Brittle Bones",
            Self::Sluggish => "Sluggish",
            Self::Reckless => "Reckless",
            Self::GlassJaw => "Glass Jaw",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::IronSkin => "+3 armor",
            Self::Ferocious => "hits harder",
            Self::Swift => "acts faster",
            Self::EscapeArtist => "almost always escapes at low health",
            Self::Unyielding => "+12 health",
            Self::Hawkeyed => "+12% accuracy",
            Self::ScarHardened => "survived death: +2 armor, +6 health",
            Self::Cowardly => "flees at half health",
            Self::Brittle => "-2 armor",
            Self::Sluggish => "acts slower",
            Self::Reckless => "-10% accuracy",
            Self::GlassJaw => "-8 health",
        }
    }

    pub fn is_strength(self) -> bool {
        !WEAKNESSES.contains(&self)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NemesisStatus {
    #[default]
    Active,
    /// Believed dead; secretly recovering until `return_day`.
    Missing { return_day: u32 },
    Slain,
    /// Held captive in the player's shackles or cage.
    Captured,
    /// Refined into the player's corpse puppet.
    Puppeted,
    /// Soul-branded into the player's service.
    Turned,
    /// Spared enough times that the feud is over.
    Reconciled,
}

/// How a defeated player is dealt with by a captor (from the captor's personality).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureFate {
    Ransomed,
    Crippled,
    Drained,
    Spared,
}

/// Player verdicts over a beaten nemesis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NemesisVerdict {
    Subjugate,
    Humiliate,
    Mercy,
}

/// Why a hostile person climbs (or re-enters) the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Promotion {
    Fled,
    LeftForDead,
    CapturedPlayer,
    KilledPlayer,
    SlewCompanion(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NemesisRecord {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub epithet: String,
    pub creature: String,
    pub faction: String,
    pub rank: u8,
    pub level: u8,
    /// How badly they want the player dead (`0..=100`).
    pub grudge: i32,
    #[serde(default)]
    pub personality: Vec<String>,
    #[serde(default)]
    pub persona: Option<Persona>,
    #[serde(default)]
    pub portrait: Option<Portrait>,
    #[serde(default)]
    pub traits: Vec<NemesisTrait>,
    /// How many of `traits` the player has learned (first-come order).
    #[serde(default)]
    pub revealed: u8,
    #[serde(default)]
    pub scars: Vec<String>,
    #[serde(default)]
    pub history: Vec<ChronicleEntry>,
    #[serde(default)]
    pub status: NemesisStatus,
    /// Items taken from the player; carried whenever they appear and dropped when they die.
    #[serde(default)]
    pub trophies: Vec<EntitySave>,
    #[serde(default)]
    pub knows_player: bool,
    #[serde(default)]
    pub times_beat_player: u32,
    #[serde(default)]
    pub times_fled: u32,
    #[serde(default)]
    pub cheated_death: u32,
    #[serde(default)]
    pub encounters: u32,
    /// Element this rival adapted to resist (-50% damage taken) after surviving it.
    #[serde(default)]
    pub adapted_element: Option<String>,
    /// Sworn blood-brother id on this board (avenges death immediately, never duels).
    #[serde(default)]
    pub blood_brother: Option<u64>,
}

impl NemesisRecord {
    pub fn rank_label(&self) -> &'static str {
        RANK_LABELS[self.rank.min(MAX_RANK) as usize]
    }

    /// "Hall Master Gao Feng 'the Scarred'".
    pub fn title(&self) -> String {
        if self.epithet.is_empty() {
            format!("{} {}", self.rank_label(), self.name)
        } else {
            format!("{} {} '{}'", self.rank_label(), self.name, self.epithet)
        }
    }

    pub fn known_traits(&self) -> impl Iterator<Item = NemesisTrait> + '_ {
        self.traits.iter().copied().take(self.revealed as usize)
    }

    pub fn hidden_traits(&self) -> usize {
        self.traits.len().saturating_sub(self.revealed as usize)
    }

    pub fn is_active(&self) -> bool {
        self.status == NemesisStatus::Active
    }

    pub fn status_label(&self) -> &'static str {
        match self.status {
            NemesisStatus::Active if self.knows_player && self.grudge >= 20 => "Hunting you",
            NemesisStatus::Active if self.knows_player => "Wary of you",
            NemesisStatus::Active => "Unaware of you",
            NemesisStatus::Missing { .. } => "Slain? (body never found)",
            NemesisStatus::Slain => "Slain",
            NemesisStatus::Captured => "Shackled captive",
            NemesisStatus::Puppeted => "Corpse puppet",
            NemesisStatus::Turned => "Soul-branded follower",
            NemesisStatus::Reconciled => "Feud ended",
        }
    }

    pub(crate) fn remember(&mut self, day: u32, category: &str, text: impl Into<String>) {
        self.history.push(ChronicleEntry { day, category: category.to_string(), text: text.into() });
        if self.history.len() > MAX_HISTORY {
            let overflow = self.history.len() - MAX_HISTORY;
            self.history.drain(0..overflow);
        }
    }

    fn add_trait(&mut self, t: NemesisTrait, reveal: bool) {
        if !self.traits.contains(&t) {
            if reveal {
                let at = (self.revealed as usize).min(self.traits.len());
                self.traits.insert(at, t);
                self.revealed = self.revealed.saturating_add(1);
            } else {
                self.traits.push(t);
            }
        }
    }

    fn clamp(&mut self) {
        self.rank = self.rank.min(MAX_RANK);
        self.level = self.level.clamp(1, MAX_LEVEL);
        self.grudge = self.grudge.clamp(0, 100);
        self.revealed = self.revealed.min(self.traits.len() as u8);
    }
}

/// The faction Hierarchy Board: every nemesis, living or not.
#[derive(Resource, Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NemesisBoard {
    /// Off in hand-built sandboxes; on for generated worlds and their saves.
    pub enabled: bool,
    pub records: Vec<NemesisRecord>,
    pub next_id: u64,
    pub last_day: u32,
    pub last_ambush_day: u32,
    pub last_capture_day: Option<u32>,
    pub pending_ambush: Option<u64>,
    pub tribulation_armed: bool,
}

impl NemesisBoard {
    pub fn get(&self, id: u64) -> Option<&NemesisRecord> {
        self.records.iter().find(|r| r.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut NemesisRecord> {
        self.records.iter_mut().find(|r| r.id == id)
    }

    /// Sorted for display: faction, then rank (high first), then level, then id.
    pub fn ranked(&self) -> Vec<&NemesisRecord> {
        let mut out: Vec<&NemesisRecord> = self.records.iter().collect();
        out.sort_by(|a, b| {
            a.faction
                .cmp(&b.faction)
                .then(b.rank.cmp(&a.rank))
                .then(b.level.cmp(&a.level))
                .then(a.id.cmp(&b.id))
        });
        out
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        id
    }
}

/// A defeated player awaiting their captor's judgement (resolved within the same advance).
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct PendingCapture(pub Option<Entity>);

pub(crate) fn install(world: &mut World) {
    world.insert_resource(NemesisBoard::default());
    world.insert_resource(PendingCapture::default());
}

fn event_rng(world: &World, salt: u64) -> SimRng {
    let seed = world.resource::<WorldSeed>().0;
    let tick = world.resource::<GameTime>().ticks;
    SimRng::derive(
        seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ tick.wrapping_mul(0xC2B2_AE3D_27D4_EB4F),
        streams::NEMESIS,
    )
}

fn current_day(world: &World) -> u32 {
    (world.resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1
}

pub fn is_enabled(world: &World) -> bool {
    world.get_resource::<NemesisBoard>().is_some_and(|b| b.enabled)
}

fn is_alive(world: &World, e: Entity) -> bool {
    world.get_entity(e).is_ok() && world.get::<Dead>(e).is_none()
}

/// A hostile named person who could climb the board.
pub fn is_candidate(world: &World, e: Entity) -> bool {
    is_alive(world, e)
        && world.get::<HostileAi>(e).is_some()
        && world.get::<Persona>(e).is_some()
        && world.get::<DirectPlayerControl>(e).is_none()
        && world.get::<Companion>(e).is_none()
        && world.get::<crate::dungeon::RealmGuardian>(e).is_none()
}

fn player_info(world: &mut World) -> Option<(Entity, u64, String)> {
    let mut q = world.query_filtered::<(Entity, &StableId, Option<&DisplayName>), With<DirectPlayerControl>>();
    q.iter(world)
        .min_by_key(|(_, id, _)| **id)
        .map(|(e, id, n)| (e, id.0, n.map_or_else(|| "the wanderer".to_string(), |n| n.0.clone())))
}

fn is_player_side(world: &World, e: Entity, player_id: Option<u64>) -> bool {
    world.get::<DirectPlayerControl>(e).is_some() || world.get::<Companion>(e).is_some_and(|c| Some(c.leader) == player_id)
}

fn zone(world: &World) -> String {
    world.get_resource::<ZoneName>().map_or_else(|| "the wilds".to_string(), |z| z.0.clone())
}

fn roll_traits(rng: &mut SimRng, strengths: usize, weaknesses: usize) -> Vec<NemesisTrait> {
    let mut out = Vec::new();
    let mut pool = STRENGTHS.to_vec();
    for _ in 0..strengths.min(pool.len()) {
        out.push(pool.remove(rng.below(pool.len() as u32) as usize));
    }
    let mut pool = WEAKNESSES.to_vec();
    for _ in 0..weaknesses.min(pool.len()) {
        out.push(pool.remove(rng.below(pool.len() as u32) as usize));
    }
    // Shuffle so intel is learned in no fixed strength/weakness order.
    for i in (1..out.len()).rev() {
        let j = rng.below(i as u32 + 1) as usize;
        out.swap(i, j);
    }
    out
}

fn push_world_chronicle(world: &mut World, day: u32, text: String) {
    if let Some(mut ws) = world.get_resource_mut::<WorldState>() {
        ws.push_chronicle(day, "Nemesis", text);
    }
}

/// Seed the opening Hierarchy Board with 7 diverse multi-faction and non-human rivals
/// (all starting `grudge = 0`, `knows_player = false`, `revealed = 0`).
pub fn seed_board(world: &mut World) {
    let seed = world.resource::<WorldSeed>().0;
    let reg = world.resource::<ContentRegistry>().clone();
    let mut rng = SimRng::derive(seed ^ 0x5EED_B0A2_D000_0001, streams::NEMESIS);
    let pool = reg.name_pools.get("jianghu_person").cloned();
    let specs: [(&str, &str, u8); 7] = [
        ("bandit_chief", "black_wind_bandits", 3),
        ("jackal_bandit", "black_wind_bandits", 2),
        ("sect_disciple", "azure_cloud_sect", 2),
        ("imperial_guard", "mortal_imperial_court", 2),
        ("playable_spirit_beast", "enclave_yao_court", 2),
        ("playable_jiangshi", "enclave_ghost_town", 1),
        ("playable_automaton", "enclave_mohist_vault", 1),
    ];
    let mut board = NemesisBoard { enabled: true, next_id: 1, ..Default::default() };
    for (idx, (creature, fac_override, rank)) in specs.iter().enumerate() {
        let Some(def) = reg.creatures.get(*creature) else { continue };
        let name = pool.as_ref().map_or_else(|| "Nameless Blade".to_string(), |p| names::generate(p, &mut rng));
        let epithet = SEED_EPITHETS[rng.below(SEED_EPITHETS.len() as u32) as usize].to_string();
        let traits = roll_traits(&mut rng, if *rank >= 3 { 2 } else { 1 }, 1);
        let persona = crate::portrait::roll_persona(&mut rng, IntRange { min: 24, max: 56 });
        let sp = match *creature {
            "playable_spirit_beast" => crate::species::PlayableSpecies::SpiritBeast,
            "playable_jiangshi" => crate::species::PlayableSpecies::YinGhost,
            "playable_automaton" => crate::species::PlayableSpecies::BronzeAutomaton,
            "playable_sword_spirit" => crate::species::PlayableSpecies::SwordSpirit,
            "playable_plant_spirit" => crate::species::PlayableSpecies::PlantSpirit,
            _ => crate::species::PlayableSpecies::Human,
        };
        let portrait = if sp != crate::species::PlayableSpecies::Human {
            crate::portrait::build_custom_portrait(&reg, seed, seed ^ ((idx as u64 + 7) * 0x91E1), persona, sp, None)
        } else {
            crate::portrait::generate(&reg, persona, &mut rng)
        };
        let personality = crate::portrait::roll_traits(&reg, &mut rng, 2);
        let level = 2 + *rank * 2 + rng.below(3) as u8;
        let id = board.alloc_id();
        let fac_str = if reg.factions.contains_key(*fac_override) || fac_override.starts_with("enclave_") {
            (*fac_override).to_string()
        } else {
            def.faction.clone()
        };
        let mut rec = NemesisRecord {
            id,
            name,
            epithet,
            creature: (*creature).to_string(),
            faction: fac_str.clone(),
            rank: *rank,
            level,
            grudge: 0,
            personality,
            persona: Some(persona),
            portrait,
            traits,
            revealed: 0,
            scars: Vec::new(),
            history: Vec::new(),
            status: NemesisStatus::Active,
            trophies: Vec::new(),
            knows_player: false,
            times_beat_player: 0,
            times_fled: 0,
            cheated_death: 0,
            encounters: 0,
            adapted_element: None,
            blood_brother: None,
        };
        let fname = reg
            .factions
            .get(&fac_str)
            .map(|f| f.name.clone())
            .or_else(|| crate::non_human_world::enclave_template(&fac_str).map(|e| e.name.to_string()))
            .unwrap_or_else(|| fac_str.replace('_', " "));
        rec.remember(1, "Rank", format!("Holds the rank of {} in the {fname}.", rec.rank_label()));
        board.records.push(rec);
    }
    if board.records.len() >= 2 {
        let a_id = board.records[0].id;
        let a_name = board.records[0].name.clone();
        let b_id = board.records[1].id;
        let b_name = board.records[1].name.clone();
        board.records[0].blood_brother = Some(b_id);
        board.records[1].blood_brother = Some(a_id);
        board.records[0].remember(1, "Blood Brother", format!("Swore blood-brotherhood with {b_name}."));
        board.records[1].remember(1, "Blood Brother", format!("Swore blood-brotherhood with {a_name}."));
    }
    world.insert_resource(board);
}

/// Phase 20C: Mint or escalate a Nemesis directly from non-combat social drama
/// (broken engagement, childhood rival, exposed non-human, high crime bounty).
pub fn mint_social_nemesis(
    world: &mut World,
    name: &str,
    creature: &str,
    faction: &str,
    grudge_add: i32,
    reason: &str,
) -> Option<u64> {
    if !is_enabled(world) || name.trim().is_empty() {
        return None;
    }
    let day = current_day(world);
    let clean_name = name.trim();
    if let Some(existing_id) = world
        .resource::<NemesisBoard>()
        .records
        .iter()
        .find(|r| r.is_active() && r.name.eq_ignore_ascii_case(clean_name))
        .map(|r| r.id)
    {
        let mut board = world.resource_mut::<NemesisBoard>();
        if let Some(r) = board.get_mut(existing_id) {
            r.knows_player = true;
            r.grudge = (r.grudge + grudge_add).min(100);
            r.remember(day, "Feud", reason.to_string());
        }
        return Some(existing_id);
    }

    let seed = world.resource::<WorldSeed>().0;
    let reg = world.resource::<ContentRegistry>().clone();
    let mut rng = event_rng(world, seed ^ (clean_name.len() as u64 * 0x0050_C1A1));
    let traits = roll_traits(&mut rng, 1, 1);
    let persona = crate::portrait::roll_persona(&mut rng, IntRange { min: 18, max: 52 });
    let sp = match creature {
        "playable_spirit_beast" => crate::species::PlayableSpecies::SpiritBeast,
        "playable_jiangshi" => crate::species::PlayableSpecies::YinGhost,
        "playable_automaton" => crate::species::PlayableSpecies::BronzeAutomaton,
        "playable_sword_spirit" => crate::species::PlayableSpecies::SwordSpirit,
        "playable_plant_spirit" => crate::species::PlayableSpecies::PlantSpirit,
        _ => crate::species::PlayableSpecies::Human,
    };
    let portrait = if sp != crate::species::PlayableSpecies::Human {
        crate::portrait::build_custom_portrait(&reg, seed, seed ^ (clean_name.len() as u64 * 919), persona, sp, None)
    } else {
        crate::portrait::generate(&reg, persona, &mut rng)
    };
    let id = world.resource_mut::<NemesisBoard>().alloc_id();
    let mut rec = NemesisRecord {
        id,
        name: clean_name.to_string(),
        epithet: "the Slighted".to_string(),
        creature: if reg.creatures.contains_key(creature) {
            creature.to_string()
        } else {
            "jackal_bandit".to_string()
        },
        faction: faction.to_string(),
        rank: 1,
        level: 4,
        grudge: grudge_add.clamp(25, 100),
        personality: crate::portrait::roll_traits(&reg, &mut rng, 2),
        persona: Some(persona),
        portrait,
        traits,
        revealed: 0,
        scars: Vec::new(),
        history: Vec::new(),
        status: NemesisStatus::Active,
        trophies: Vec::new(),
        knows_player: true,
        times_beat_player: 0,
        times_fled: 0,
        cheated_death: 0,
        encounters: 1,
        adapted_element: None,
        blood_brother: None,
    };
    rec.remember(day, "Feud", format!("Swore blood-feud: {reason}."));
    world.resource_mut::<NemesisBoard>().records.push(rec);
    push_world_chronicle(world, day, format!("{clean_name} enters the Nemesis Hierarchy ({reason})!"));
    push_log(world, format!("[Nemesis Feud] {clean_name} now hunts you ({reason})!"));
    Some(id)
}

/// Ensure `e` has a board record (creating one from its live components). Returns its id.
fn ensure_record(world: &mut World, e: Entity) -> Option<u64> {
    if let Some(mark) = world.get::<NemesisMark>(e)
        && world.resource::<NemesisBoard>().get(mark.0).is_some()
    {
        return Some(mark.0);
    }
    let sid = world.get::<StableId>(e)?.0;
    let name = world.get::<DisplayName>(e).map_or_else(|| "Nameless Blade".to_string(), |n| n.0.clone());
    let creature = world.get::<CreatureKind>(e)?.0.clone();
    let faction = world.get::<Faction>(e).map_or_else(|| "jianghu".to_string(), |f| f.0.clone());
    let personality = world.get::<PersonalityTraits>(e).map(|t| t.0.clone()).unwrap_or_default();
    let persona = world.get::<Persona>(e).copied();
    let portrait = world.get::<Portrait>(e).cloned();
    let mut rng = event_rng(world, sid ^ 0x51EC_0DE5);
    let traits = roll_traits(&mut rng, 1, 1);
    let level = 1 + rng.below(3) as u8;
    let id = world.resource_mut::<NemesisBoard>().alloc_id();
    world.resource_mut::<NemesisBoard>().records.push(NemesisRecord {
        id,
        name,
        epithet: String::new(),
        creature,
        faction,
        rank: 0,
        level,
        grudge: 0,
        personality,
        persona,
        portrait,
        traits,
        revealed: 0,
        scars: Vec::new(),
        history: Vec::new(),
        status: NemesisStatus::Active,
        trophies: Vec::new(),
        knows_player: false,
        times_beat_player: 0,
        times_fled: 0,
        cheated_death: 0,
        encounters: 1,
        adapted_element: None,
        blood_brother: None,
    });
    world.entity_mut(e).insert(NemesisMark(id));
    Some(id)
}

fn dominant_element_damage(world: &World, e: Entity) -> Option<String> {
    let dmg = world.get::<ElementalDamageTaken>(e)?;
    dmg.0
        .iter()
        .filter(|(_, amt)| **amt >= 4)
        .max_by(|(ka, va), (kb, vb)| va.cmp(vb).then(kb.cmp(ka)))
        .map(|(k, _)| k.clone())
}

/// Promote (or create) the board record for hostile person `e` because of `reason`.
pub fn promote(world: &mut World, e: Entity, reason: Promotion) -> Option<u64> {
    if !is_enabled(world) {
        return None;
    }
    let id = ensure_record(world, e)?;
    let day = current_day(world);
    let place = zone(world);
    let pname = player_info(world).map_or_else(|| "the wanderer".to_string(), |p| p.2);
    let mut rng = event_rng(world, id ^ 0xABCD_1234);
    let adapted = dominant_element_damage(world, e);
    let old_rank;
    let (new_rank, title) = {
        let mut board = world.resource_mut::<NemesisBoard>();
        let r = board.get_mut(id)?;
        old_rank = r.rank;
        r.knows_player = true;
        match &reason {
            Promotion::Fled => {
                r.status = NemesisStatus::Active;
                r.times_fled += 1;
                r.grudge += 25;
                r.level += 1;
                if r.epithet.is_empty() {
                    r.epithet = "the Slippery".to_string();
                }
                if r.times_fled >= 2 {
                    r.add_trait(NemesisTrait::EscapeArtist, true);
                }
                r.remember(day, "Escape", format!("Fled from {pname} at {place} on an escape talisman."));
                if let Some(el) = &adapted
                    && r.adapted_element.as_ref() != Some(el)
                {
                    r.adapted_element = Some(el.clone());
                    r.remember(day, "Adaptation", format!("Tempered body and guard against {el} arts."));
                }
            }
            Promotion::LeftForDead => {
                r.cheated_death += 1;
                r.grudge += 40;
                r.status = NemesisStatus::Missing { return_day: day + 4 + rng.below(7) };
                r.remember(day, "Defeat", format!("Left for dead by {pname} at {place}."));
                if let Some(el) = &adapted
                    && r.adapted_element.as_ref() != Some(el)
                {
                    r.adapted_element = Some(el.clone());
                    r.remember(day, "Adaptation", format!("Survived {el} wounds and forged resistance to {el} qi."));
                }
            }
            Promotion::CapturedPlayer => {
                r.status = NemesisStatus::Active;
                r.times_beat_player += 1;
                r.rank += 1;
                r.level += 2;
                r.grudge = r.grudge.max(30);
                r.epithet = format!("Breaker of {pname}");
                r.remember(day, "Victory", format!("Defeated and captured {pname} at {place}."));
                if let Some(el) = &adapted
                    && r.adapted_element.as_ref() != Some(el)
                {
                    r.adapted_element = Some(el.clone());
                }
            }
            Promotion::KilledPlayer => {
                r.status = NemesisStatus::Active;
                r.times_beat_player += 1;
                r.rank += 2;
                r.level += 3;
                r.grudge = r.grudge.max(40);
                r.epithet = format!("Slayer of {pname}");
                r.remember(day, "Victory", format!("Slew {pname} at {place}."));
            }
            Promotion::SlewCompanion(name) => {
                r.status = NemesisStatus::Active;
                r.rank += 1;
                r.level += 1;
                r.grudge += 10;
                r.epithet = format!("Bane of {name}");
                r.remember(day, "Victory", format!("Slew {name}, companion of {pname}, at {place}."));
            }
        }
        r.clamp();
        (r.rank, r.title())
    };
    if new_rank > old_rank {
        push_world_chronicle(world, day, format!("{title} rises in rank after crossing blades with {pname}."));
    }
    Some(id)
}

/// Despawn `e` and everything it carries (it leaves the map but lives on in the board).
pub fn withdraw_entity(world: &mut World, e: Entity) {
    if world.get_entity(e).is_err() {
        return;
    }
    let mut carried: Vec<Entity> = world.get::<Inventory>(e).map(|i| i.items.clone()).unwrap_or_default();
    if let Some(body) = world.get::<Body>(e) {
        carried.extend(body.equipped());
    }
    for item in carried {
        if world.get_entity(item).is_ok() {
            world.despawn(item);
        }
    }
    world.despawn(e);
}

/// Before freezing a map (floor change, travel), every hostile nemesis on it slips away.
pub fn withdraw_all(world: &mut World) {
    if !is_enabled(world) {
        return;
    }
    let leaving: Vec<Entity> = {
        let mut q = world.query_filtered::<Entity, (With<NemesisMark>, With<HostileAi>, Without<Dead>)>();
        q.iter(world).collect()
    };
    for e in leaving {
        withdraw_entity(world, e);
    }
}

/// Damage hook: a hostile person crossing their flee threshold may crush an escape talisman.
pub(crate) fn try_flee(world: &mut World, target: Entity, source: Option<Entity>, hp_before: i32, hp_after: i32, max: i32) -> bool {
    if !is_enabled(world) || hp_after <= 0 || !is_candidate(world, target) {
        return false;
    }
    if crate::sealing::is_suppressed_by_sealing_array(world, target) {
        push_log_seen(
            world,
            &[target],
            "Sealing Array chains lock space, the foe's escape talisman shatters uselessly!",
        );
        return false;
    }
    let pid = player_info(world).map(|p| p.1);
    if !source.is_some_and(|s| is_player_side(world, s, pid)) {
        return false;
    }
    let rec = world
        .get::<NemesisMark>(target)
        .and_then(|m| world.resource::<NemesisBoard>().get(m.0))
        .cloned();
    let threshold = if rec.as_ref().is_some_and(|r| r.traits.contains(&NemesisTrait::Cowardly)) { 50 } else { 25 };
    let crossed = hp_before * 100 > max * threshold && hp_after * 100 <= max * threshold;
    if !crossed {
        return false;
    }
    let chance = match &rec {
        Some(r) if r.traits.contains(&NemesisTrait::EscapeArtist) => 85,
        Some(_) => 45,
        None => 30,
    };
    let sid = world.get::<StableId>(target).map_or(0, |s| s.0);
    if !event_rng(world, sid ^ 0xF1EE_F1EE).chance(chance) {
        return false;
    }
    let (name, _) = label(world, target);
    push_log_seen(
        world,
        &[target],
        format!("{} crushes an escape talisman and vanishes in a flash of jade light! \"I will remember your face!\"", capitalize(&name)),
    );
    promote(world, target, Promotion::Fled);
    withdraw_entity(world, target);
    true
}

/// Defeat hook for the player: some captors stay the killing blow (once per
/// [`CAPTURE_COOLDOWN_DAYS`]). Returns `true` if the player is captured instead of slain.
pub(crate) fn try_capture_player(world: &mut World, victim: Entity, killer: Option<Entity>) -> bool {
    if !is_enabled(world) || world.get::<DirectPlayerControl>(victim).is_none() {
        return false;
    }
    let Some(killer) = killer.filter(|k| is_candidate(world, *k)) else { return false };
    let day = current_day(world);
    if world
        .resource::<NemesisBoard>()
        .last_capture_day
        .is_some_and(|d| day < d + CAPTURE_COOLDOWN_DAYS)
    {
        return false;
    }
    let traits = world.get::<PersonalityTraits>(killer).map(|t| t.0.clone()).unwrap_or_default();
    let has = |t: &str| traits.iter().any(|x| x == t);
    let mut chance: i32 = 40;
    if has("greedy") || has("cruel") || has("proud") || has("scheming") {
        chance += 20;
    }
    if has("kind") || has("honest") || has("magnanimous") {
        chance += 15;
    }
    if has("impulsive") || has("hot_tempered") || has("vengeful") {
        chance -= 20;
    }
    let sid = world.get::<StableId>(victim).map_or(0, |s| s.0);
    if !event_rng(world, sid ^ 0xCA97_0BED).chance(chance.clamp(5, 85) as u32) {
        return false;
    }
    if let Some(mut hp) = world.get_mut::<Health>(victim) {
        hp.current = (hp.max / 5).max(1);
    }
    if let Ok(mut e) = world.get_entity_mut(victim) {
        e.insert((Intent(None), AutoTravel(None)));
        e.remove::<Meditating>();
        e.remove::<crate::explore::AutoExplore>();
    }
    world.resource_mut::<NemesisBoard>().last_capture_day = Some(day);
    world.resource_mut::<PendingCapture>().0 = Some(killer);
    let (kname, _) = label(world, killer);
    push_log(world, format!("{} strikes you down, but stays the killing blow. Darkness takes you...", capitalize(&kname)));
    true
}

/// Is the player currently awaiting a captor's judgement (damage to them is ignored)?
pub(crate) fn player_is_captive(world: &World, e: Entity) -> bool {
    world.get_resource::<PendingCapture>().is_some_and(|p| p.0.is_some()) && world.get::<DirectPlayerControl>(e).is_some()
}

/// Death hook: promotions for killers of the player or their companions, cheating death, and
/// vengeance when a nemesis truly falls.
pub(crate) fn on_death(world: &mut World, victim: Entity, killer: Option<Entity>) {
    if !is_enabled(world) {
        return;
    }
    // Corpse puppet companion dying shatters instead of spawning another nemesis feud.
    if world.get::<CorpsePuppet>(victim).is_some() {
        if let Some(id) = world.get::<NemesisMark>(victim).map(|m| m.0)
            && let Some(r) = world.resource_mut::<NemesisBoard>().get_mut(id)
        {
            r.status = NemesisStatus::Slain;
        }
        let (vname, _) = label(world, victim);
        push_log_seen(world, &[victim], format!("{vname} shatters into silent ash!"));
        return;
    }
    let player = player_info(world);
    let pid = player.as_ref().map(|p| p.1);
    let killer_candidate = killer.filter(|k| is_candidate(world, *k));
    if world.get::<DirectPlayerControl>(victim).is_some() {
        if let Some(k) = killer_candidate {
            promote(world, k, Promotion::KilledPlayer);
        }
        return;
    }
    if let Some(k) = killer_candidate
        && world.get::<Companion>(victim).is_some_and(|c| Some(c.leader) == pid)
    {
        let (vname, _) = label(world, victim);
        promote(world, k, Promotion::SlewCompanion(capitalize(&vname)));
        return;
    }
    if !is_candidate(world, victim) || !killer.is_some_and(|k| is_player_side(world, k, pid)) {
        return;
    }
    let mark = world.get::<NemesisMark>(victim).map(|m| m.0);
    let rec = mark.and_then(|id| world.resource::<NemesisBoard>().get(id).cloned());
    let (vname, _) = label(world, victim);
    let day = current_day(world);
    let place = zone(world);
    let pname = player.as_ref().map_or_else(|| "the wanderer".to_string(), |p| p.2.clone());

    // Anything they carried (including the player's trophies) drops with the body.
    if let Some(id) = mark {
        let names: Vec<String> = rec
            .as_ref()
            .map(|r| r.trophies.iter().filter_map(|t| t.name.clone()).collect())
            .unwrap_or_default();
        if let Some(r) = world.resource_mut::<NemesisBoard>().get_mut(id) {
            r.trophies.clear();
        }
        for n in names {
            push_log_seen(world, &[victim], format!("Your {n} clatters free from {}'s grip!", vname));
        }
    }

    let chance = rec.as_ref().map_or(10, |r| (35 - 10 * r.cheated_death as i32).max(10));
    let sid = world.get::<StableId>(victim).map_or(0, |s| s.0);
    if event_rng(world, sid ^ 0xDEAD_C0DE).chance(chance as u32) {
        promote(world, victim, Promotion::LeftForDead);
        return;
    }
    let Some(id) = mark else { return };
    let title = rec.as_ref().map_or_else(|| vname.clone(), |r| r.title());
    let faction = rec.as_ref().map(|r| r.faction.clone()).unwrap_or_default();
    {
        let mut board = world.resource_mut::<NemesisBoard>();
        if let Some(r) = board.get_mut(id) {
            r.status = NemesisStatus::Slain;
            r.remember(day, "Death", format!("Slain by {pname} at {place}."));
        }
        // Sworn brothers of the same faction take up the feud.
        let mut avenger: Option<u64> = None;
        let mut kin: Vec<&mut NemesisRecord> =
            board.records.iter_mut().filter(|r| r.id != id && r.is_active() && r.faction == faction).collect();
        kin.sort_by(|a, b| b.rank.cmp(&a.rank).then(a.id.cmp(&b.id)));
        for r in kin {
            r.grudge = (r.grudge + 15).min(100);
            r.knows_player = true;
            if avenger.is_none() {
                avenger = Some(r.id);
                r.remember(day, "Vengeance", format!("Swore vengeance for {title}."));
            }
        }
    }
    trigger_blood_brother_vengeance(world, id);
    push_world_chronicle(world, day, format!("{pname} slew {title} at {place}."));
}

/// Immediately rouse a fallen nemesis's sworn blood brother for vengeance ambush.
pub(crate) fn trigger_blood_brother_vengeance(world: &mut World, id: u64) {
    let day = current_day(world);
    let bro_name = {
        let mut board = world.resource_mut::<NemesisBoard>();
        let Some((bro_id, fallen_name)) = board.get(id).and_then(|r| Some((r.blood_brother?, r.name.clone()))) else {
            return;
        };
        let Some(bro) = board.get_mut(bro_id) else { return };
        if !bro.is_active() {
            return;
        }
        bro.grudge = 100;
        bro.knows_player = true;
        bro.level = (bro.level + 1).min(MAX_LEVEL);
        bro.epithet = format!("Avenger of {fallen_name}");
        bro.remember(day, "Blood Oath", format!("Swore immediate blood-brother vengeance for {fallen_name}!"));
        let bro_name = bro.name.clone();
        if board.pending_ambush.is_none() {
            board.pending_ambush = Some(bro_id);
        }
        (bro_name, fallen_name)
    };
    push_world_chronicle(world, day, format!("{} rides out to avenge blood-brother {}!", bro_name.0, bro_name.1));
}

/// Turned followers remember every blow, insult, or threat from their master.
pub(crate) fn record_mistreatment(world: &mut World, attacker: Entity, victim: Entity) {
    if !is_enabled(world) || world.get::<DirectPlayerControl>(attacker).is_none() {
        return;
    }
    let Some(id) = world.get::<NemesisMark>(victim).map(|m| m.0) else { return };
    let day = current_day(world);
    let mut board = world.resource_mut::<NemesisBoard>();
    if let Some(r) = board.get_mut(id)
        && r.status == NemesisStatus::Turned
    {
        r.grudge = (r.grudge + 35).min(100);
        r.remember(day, "Betrayed?", "Fumed under mistreatment by their soul-brand master.");
    }
}

/// Daily off-screen life of the board (called from `step_background_days`).
pub fn step_days(world: &mut World, days: u32) {
    if !is_enabled(world) || days == 0 {
        return;
    }
    let present: BTreeSet<u64> = {
        let mut q = world.query_filtered::<&NemesisMark, Without<Dead>>();
        q.iter(world).map(|m| m.0).collect()
    };
    let end_day = current_day(world);
    let span = days.min(60);
    for i in 0..span {
        let day = end_day.saturating_sub(span) + 1 + i;
        step_one_day(world, day, &present);
    }
    world.resource_mut::<NemesisBoard>().last_day = end_day;
    let due_fakes: Vec<crate::commerce::CounterfeitBoomerang> = world
        .get_resource_mut::<crate::commerce::CommerceState>()
        .map(|mut cs| {
            let mut due = Vec::new();
            let mut keep = Vec::new();
            for b in cs.pending_counterfeit_boomerangs.drain(..) {
                if end_day >= b.trigger_day {
                    due.push(b);
                } else {
                    keep.push(b);
                }
            }
            cs.pending_counterfeit_boomerangs = keep;
            due
        })
        .unwrap_or_default();
    for fake in due_fakes {
        let mut toast = format!(
            "Lampblack smeared across {}'s palms! Fake '{}' snapped apart in public!",
            fake.buyer_name, fake.lot_title
        );
        if let Some(nid) = fake.nemesis_id {
            let mut demoted_rank = None;
            if let Some(rec) = world.resource_mut::<NemesisBoard>().get_mut(nid) {
                rec.rank = rec.rank.saturating_sub(1).max(1);
                rec.grudge = (rec.grudge + 35).min(100);
                rec.knows_player = true;
                let r = rec.rank;
                rec.remember(
                    end_day,
                    "Counterfeit",
                    format!(
                        "Paid {}c for fake '{}', which snapped in a rank duel (demoted to Rank {r}).",
                        fake.price_paid, fake.lot_title
                    ),
                );
                demoted_rank = Some(r);
            }
            if let Some(r) = demoted_rank {
                toast = format!(
                    "Lampblack smeared across {}'s palms! Fake '{}' snapped in a rank duel - demoted to Rank {r}!",
                    fake.buyer_name, fake.lot_title
                );
            }
        }
        world
            .resource_mut::<crate::world_sim::WorldState>()
            .push_chronicle(end_day, "Counterfeit", toast.clone());
        world
            .resource_mut::<crate::scene_popups::ScenePopupQueue>()
            .push_toast(toast, "warn");
        crate::titles_epithets::award_player_epithet(world, "lampblack_swindler");
    }
}

fn step_one_day(world: &mut World, day: u32, present: &BTreeSet<u64>) {
    let seed = world.resource::<WorldSeed>().0;
    let mut rng = SimRng::derive(seed ^ (day as u64).wrapping_mul(0xA24B_AED4_963E_E407), streams::NEMESIS);
    let pool = world.resource::<ContentRegistry>().name_pools.get("jianghu_person").cloned();
    let recruit_creature = world.resource::<ContentRegistry>().creatures.get("jackal_bandit").map(|d| d.faction.clone());
    let mut chronicle: Vec<String> = Vec::new();
    {
        let mut board = world.resource_mut::<NemesisBoard>();
        let off_map = |r: &NemesisRecord| r.is_active() && !present.contains(&r.id);

        // Return from "death", scarred and hardened.
        for r in board.records.iter_mut() {
            if let NemesisStatus::Missing { return_day } = r.status
                && day >= return_day
            {
                let scar = SCARS[rng.below(SCARS.len() as u32) as usize];
                r.status = NemesisStatus::Active;
                r.scars.push(scar.to_string());
                r.add_trait(NemesisTrait::ScarHardened, false);
                r.epithet = if r.cheated_death >= 2 { "the Unkillable".to_string() } else { "the Scarred".to_string() };
                r.level += 1;
                r.rank += 1;
                r.remember(day, "Return", format!("Crawled back from the brink of death, bearing a {scar}."));
                r.clamp();
                chronicle.push(format!("Rumours spread: {} survived and returns bearing a {scar}!", r.name));
            }
        }

        // Seclusion training.
        for r in board.records.iter_mut() {
            if off_map(r) && r.level < MAX_LEVEL && rng.chance(8) {
                r.level += 1;
            }
        }

        // Power struggles: an ambitious subordinate challenges the officer above them.
        if rng.chance(6) {
            let mut pair: Option<(usize, usize)> = None;
            'outer: for (ai, a) in board.records.iter().enumerate() {
                if !off_map(a) {
                    continue;
                }
                for (bi, b) in board.records.iter().enumerate() {
                    if off_map(b)
                        && b.faction == a.faction
                        && b.rank == a.rank + 1
                        && a.blood_brother != Some(b.id)
                        && a.level + 3 >= b.level
                    {
                        pair = Some((ai, bi));
                        break 'outer;
                    }
                }
            }
            if let Some((ai, bi)) = pair {
                let a_score = board.records[ai].level as u32 + rng.below(7);
                let b_score = board.records[bi].level as u32 + rng.below(7);
                let (win, lose) = if a_score > b_score { (ai, bi) } else { (bi, ai) };
                let (hi_rank, lo_rank) = (board.records[bi].rank, board.records[ai].rank);
                let lethal = rng.chance(30);
                let win_name = board.records[win].name.clone();
                let lose_name = board.records[lose].name.clone();
                board.records[win].rank = hi_rank;
                board.records[win].remember(day, "Duel", format!("Defeated {lose_name} in a duel for rank."));
                if lethal {
                    board.records[lose].status = NemesisStatus::Slain;
                    board.records[lose].remember(day, "Death", format!("Slain by {win_name} in a duel for rank."));
                    chronicle.push(format!("{win_name} slew {lose_name} in a duel and claimed the rank of {}.", RANK_LABELS[hi_rank as usize]));
                } else {
                    board.records[lose].rank = lo_rank;
                    board.records[lose].remember(day, "Duel", format!("Lost a duel for rank to {win_name}."));
                    if win == ai {
                        chronicle.push(format!("{win_name} overthrew {lose_name} to become {}.", RANK_LABELS[hi_rank as usize]));
                    }
                }
            }
        }

        // Vacancies: the strongest officer below steps up.
        let factions: BTreeSet<String> = board.records.iter().filter(|r| r.is_active()).map(|r| r.faction.clone()).collect();
        for faction in factions {
            for rank in (2..=MAX_RANK).rev() {
                let filled = board.records.iter().any(|r| r.is_active() && r.faction == faction && r.rank == rank);
                if filled {
                    continue;
                }
                let best = board
                    .records
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| off_map(r) && r.faction == faction && r.rank + 1 == rank)
                    .max_by_key(|(_, r)| (r.level, std::cmp::Reverse(r.id)))
                    .map(|(i, _)| i);
                if let Some(i) = best
                    && rng.chance(10)
                {
                    board.records[i].rank = rank;
                    let label = RANK_LABELS[rank as usize];
                    board.records[i].remember(day, "Rank", format!("Promoted to {label} to fill a vacancy."));
                    chronicle.push(format!("{} is promoted to {label}.", board.records[i].name));
                }
            }
        }

        // Uninvited visits, scaled by grudge.
        if board.pending_ambush.is_none() && day >= board.last_ambush_day + AMBUSH_GAP_DAYS {
            let mut chosen = None;
            for r in board.records.iter() {
                if off_map(r) && r.knows_player && r.grudge >= 20 && rng.chance((r.grudge / 25).max(1) as u32) {
                    chosen = Some(r.id);
                    break;
                }
            }
            board.pending_ambush = chosen;
        }

        // New blood: bandit officers who die are eventually replaced.
        if let (Some(pool), Some(faction)) = (&pool, &recruit_creature) {
            let living = board.records.iter().filter(|r| r.is_active() && &r.faction == faction).count();
            if living < 3 && rng.chance(4) {
                let name = names::generate(pool, &mut rng);
                let traits = roll_traits(&mut rng, 1, 1);
                let id = board.alloc_id();
                let mut rec = NemesisRecord {
                    id,
                    name: name.clone(),
                    epithet: SEED_EPITHETS[rng.below(SEED_EPITHETS.len() as u32) as usize].to_string(),
                    creature: "jackal_bandit".to_string(),
                    faction: faction.clone(),
                    rank: 1,
                    level: 2 + rng.below(3) as u8,
                    grudge: 0,
                    personality: Vec::new(),
                    persona: None,
                    portrait: None,
                    traits,
                    revealed: 0,
                    scars: Vec::new(),
                    history: Vec::new(),
                    status: NemesisStatus::Active,
                    trophies: Vec::new(),
                    knows_player: false,
                    times_beat_player: 0,
                    times_fled: 0,
                    cheated_death: 0,
                    encounters: 0,
                    adapted_element: None,
                    blood_brother: None,
                };
                rec.remember(day, "Rank", "Rose from the rank and file to Enforcer Captain.");
                board.records.push(rec);
                chronicle.push(format!("A new Enforcer Captain rises among the bandits: {name}."));
            }
        }

        // Occasionally two unbonded officers of the same faction swear blood-brotherhood.
        if rng.chance(3) {
            let mut found = None;
            'pairs: for (ai, a) in board.records.iter().enumerate() {
                if !a.is_active() || a.blood_brother.is_some() {
                    continue;
                }
                for (bi, b) in board.records.iter().enumerate().skip(ai + 1) {
                    if b.is_active() && b.blood_brother.is_none() && b.faction == a.faction {
                        found = Some((ai, bi));
                        break 'pairs;
                    }
                }
            }
            if let Some((ai, bi)) = found {
                let (aid, aname) = (board.records[ai].id, board.records[ai].name.clone());
                let (bid, bname) = (board.records[bi].id, board.records[bi].name.clone());
                board.records[ai].blood_brother = Some(bid);
                board.records[bi].blood_brother = Some(aid);
                board.records[ai].remember(day, "Blood Brother", format!("Swore blood-brotherhood with {bname}."));
                board.records[bi].remember(day, "Blood Brother", format!("Swore blood-brotherhood with {aname}."));
                chronicle.push(format!("{aname} and {bname} swore sworn blood-brotherhood."));
            }
        }

        // Turned followers chafe if rank outstrips master's respect (+grudge drift).
        for r in board.records.iter_mut() {
            if r.status == NemesisStatus::Turned && (r.personality.iter().any(|t| matches!(t.as_str(), "treacherous" | "ambitious" | "proud" | "scheming"))) && rng.chance(15) {
                r.grudge = (r.grudge + 3).min(100);
            }
        }
    }
    for text in chronicle {
        push_world_chronicle(world, day, text);
    }
}

/// Reveal every trait of a probed nemesis (Divine Sense hook).
pub(crate) fn reveal_all(world: &mut World, target: Entity) {
    let Some(id) = world.get::<NemesisMark>(target).map(|m| m.0) else { return };
    if let Some(r) = world.resource_mut::<NemesisBoard>().get_mut(id) {
        r.revealed = r.traits.len() as u8;
    }
}

fn capture_fate(personality: &[String], rng: &mut SimRng) -> CaptureFate {
    let has = |t: &str| personality.iter().any(|x| x == t);
    if has("cruel") {
        CaptureFate::Crippled
    } else if has("greedy") {
        CaptureFate::Ransomed
    } else if has("scheming") || has("proud") || has("ascetic") {
        CaptureFate::Drained
    } else if has("kind") || has("honest") || has("magnanimous") {
        CaptureFate::Spared
    } else {
        [CaptureFate::Ransomed, CaptureFate::Drained, CaptureFate::Crippled][rng.below(3) as usize]
    }
}

fn apply_record_stats(world: &mut World, e: Entity, rec: &NemesisRecord) {
    let mut hp_bonus = rec.level as i32 * 3 + rec.rank as i32 * 6;
    let mut armor = rec.rank as i32 / 2;
    let mut dmg_min = (rec.rank as i32 + 1) / 2;
    let mut dmg_max = rec.level as i32 / 3 + rec.rank as i32;
    let mut accuracy = rec.rank as i32 * 2;
    let mut speed = 0;
    for t in &rec.traits {
        match t {
            NemesisTrait::IronSkin => armor += 3,
            NemesisTrait::Ferocious => {
                dmg_min += 1;
                dmg_max += 3;
            }
            NemesisTrait::Swift => speed += 3,
            NemesisTrait::Unyielding => hp_bonus += 12,
            NemesisTrait::Hawkeyed => accuracy += 12,
            NemesisTrait::ScarHardened => {
                armor += 2;
                hp_bonus += 6;
            }
            NemesisTrait::Brittle => armor -= 2,
            NemesisTrait::Sluggish => speed -= 2,
            NemesisTrait::Reckless => accuracy -= 10,
            NemesisTrait::GlassJaw => hp_bonus -= 8,
            NemesisTrait::EscapeArtist | NemesisTrait::Cowardly => {}
        }
    }
    if let Some(mut hp) = world.get_mut::<Health>(e) {
        hp.max = (hp.max + hp_bonus).max(4);
        hp.current = hp.max;
    }
    if let Some(mut c) = world.get_mut::<Combat>(e) {
        c.armor = (c.armor + armor).max(0);
        c.damage.min = (c.damage.min + dmg_min).max(1);
        c.damage.max = (c.damage.max + dmg_max).max(c.damage.min);
        c.accuracy = (c.accuracy as i32 + accuracy).clamp(5, 99) as u32;
    }
    if let Some(mut en) = world.get_mut::<Energy>(e) {
        en.speed = (en.speed + speed).max(1);
    }
    let upgrade_realm = match rec.rank {
        0 | 1 => None,
        2 => Some(("foundation_establishment", None)),
        3 => Some(("core_formation", Some(((5 - rec.rank as i32).clamp(2, 5)) as u8))),
        _ => Some(("nascent_soul", Some(2))),
    };
    if let Some((target_realm, core_grade)) = upgrade_realm {
        let cur_order = {
            let reg = world.resource::<ContentRegistry>();
            world
                .get::<Cultivation>(e)
                .and_then(|c| reg.realms.get(&c.realm))
                .map_or(0, |r| r.order)
        };
        let dst = world.resource::<ContentRegistry>().realms.get(target_realm).cloned();
        if let Some(dst) = dst
            && dst.order > cur_order
        {
            if let Some(mut cult) = world.get_mut::<Cultivation>(e) {
                cult.realm = dst.id.clone();
                if cult.golden_core_grade.is_none() {
                    cult.golden_core_grade = core_grade;
                }
            }
            crate::skills::sync_npc_skills_to_realm(world, e);
            if let Some(mut q) = world.get_mut::<Qi>(e) {
                q.max = q.max.max(dst.max_qi);
                q.current = q.max;
            }
        }
    }
}

fn taunt(rec: &NemesisRecord, pname: &str) -> String {
    if rec.cheated_death > 0 && rec.encounters % 2 == 1 {
        format!("\"You left me for dead, {pname}. This {} remembers, and so do I!\"", rec.scars.last().map_or("scar", String::as_str))
    } else if let Some(t) = rec.trophies.first().and_then(|t| t.name.clone()) {
        format!("\"Still mourning your {t}, {pname}? It drinks blood well in my hands.\"")
    } else if rec.times_beat_player > 0 {
        format!("\"Back for another beating, {pname}?\"")
    } else if rec.times_fled > 0 {
        "\"I ran from you once. Never again!\"".to_string()
    } else if rec.epithet.starts_with("Bane of") {
        "\"Shall I send you to join your fallen friend?\"".to_string()
    } else if rec.grudge >= 40 {
        format!("\"Blood for blood, {pname}!\"")
    } else {
        format!("\"So you are the {pname} the Jianghu whispers about. Your head will raise my rank!\"")
    }
}

impl Simulation {
    /// Turn the nemesis system on (generated worlds do this automatically; sandboxes opt in).
    pub fn enable_nemesis_system(&mut self) {
        self.world_mut().resource_mut::<NemesisBoard>().enabled = true;
    }

    pub fn nemesis_board(&self) -> &NemesisBoard {
        self.world().resource::<NemesisBoard>()
    }

    /// The board record behind a creature on the map, if it is a nemesis.
    pub fn nemesis_of(&self, e: Entity) -> Option<&NemesisRecord> {
        let id = self.world().get::<NemesisMark>(e)?.0;
        self.nemesis_board().get(id)
    }

    /// Resolve captures, tribulation-strikes and pending ambushes (called by `advance`).
    pub(crate) fn resolve_nemesis_events(&mut self) {
        if !is_enabled(self.world()) {
            return;
        }
        if let Some(captor) = self.world_mut().resource_mut::<PendingCapture>().0.take() {
            self.resolve_capture(captor);
        }
        self.check_turned_betrayals();
        self.arm_tribulation_ambush();
        self.resolve_pending_ambush();
    }

    fn check_turned_betrayals(&mut self) {
        if self.is_sect_mode() {
            return;
        }
        let Some((player, pid, pname)) = player_info(self.world_mut()) else { return };
        let Some(ppos) = self.world().get::<GridPos>(player).copied() else { return };
        let player_low = self.world().get::<Health>(player).is_some_and(|h| h.current * 4 <= h.max);
        let player_order = {
            let reg = self.content();
            self.world()
                .get::<Cultivation>(player)
                .and_then(|c| reg.realms.get(&c.realm).map(|r| r.order))
                .unwrap_or(0)
        };
        let day = current_day(self.world());
        let candidates: Vec<(Entity, u64, GridPos, u32)> = {
            let reg = self.content().clone();
            let world = self.world_mut();
            let mut q = world.query_filtered::<(Entity, &NemesisMark, &Companion, &GridPos, Option<&Cultivation>), Without<Dead>>();
            q.iter(world)
                .filter(|(_, _, comp, _, _)| comp.leader == pid)
                .map(|(e, mark, _, pos, cult)| {
                    let ord = cult.and_then(|c| reg.realms.get(&c.realm).map(|r| r.order)).unwrap_or(0);
                    (e, mark.0, *pos, ord)
                })
                .collect()
        };
        for (e, id, pos, comp_order) in candidates {
            let should_betray = {
                let Some(rec) = self.world().resource::<NemesisBoard>().get(id) else { continue };
                if rec.status != NemesisStatus::Turned {
                    continue;
                }
                let shifty = rec.personality.iter().any(|t| matches!(t.as_str(), "scheming" | "treacherous" | "cruel"));
                let out_realms = comp_order > player_order + 1 && rec.grudge >= 35;
                rec.grudge >= 65
                    || out_realms
                    || (player_low && pos.chebyshev(ppos) <= 5 && (rec.grudge >= 20 || shifty))
            };
            if !should_betray {
                continue;
            }
            let (orig_faction, title, orig_sid) = {
                let orig_sid = self.world().get::<StableId>(e).map_or(0, |s| s.0);
                let world = self.world_mut();
                let mut board = world.resource_mut::<NemesisBoard>();
                let Some(rec) = board.get_mut(id) else { continue };
                rec.status = NemesisStatus::Active;
                rec.rank = (rec.rank + 1).min(MAX_RANK);
                rec.grudge = rec.grudge.max(70);
                rec.epithet = "the Oathbreaker".to_string();
                rec.remember(day, "Betrayal", format!("Shattered the soul-brand and betrayed {pname}!"));
                (rec.faction.clone(), rec.title(), orig_sid)
            };
            {
                let world = self.world_mut();
                world
                    .entity_mut(e)
                    .remove::<Companion>()
                    .remove::<crate::sect::ColonistAi>()
                    .insert((HostileAi, Faction(orig_faction)));
                let mut graph = world.resource_mut::<crate::social::SocialGraph>();
                graph.bond(StableId(orig_sid), StableId(pid), crate::social::Bond::Nemesis);
                graph.bond(StableId(pid), StableId(orig_sid), crate::social::Bond::Nemesis);
            }
            push_log(
                self.world_mut(),
                format!("BETRAYAL! {title} shatters your soul-brand! \"Did you think chains hold a cultivator forever, {pname}?!\""),
            );
            push_world_chronicle(self.world_mut(), day, format!("{title} broke free and betrayed {pname}!"));
        }
    }

    fn arm_tribulation_ambush(&mut self) {
        let active = self.world().resource::<crate::cultivation::TribulationState>().active.is_some();
        if !active {
            if !self.world().resource::<NemesisBoard>().tribulation_armed {
                self.world_mut().resource_mut::<NemesisBoard>().tribulation_armed = true;
            }
            return;
        }
        if !self.world().resource::<NemesisBoard>().tribulation_armed {
            return;
        }
        let present: BTreeSet<u64> = {
            let world = self.world_mut();
            let mut q = world.query_filtered::<&NemesisMark, Without<Dead>>();
            q.iter(world).map(|m| m.0).collect()
        };
        let hit = event_rng(self.world(), 0x7B1B_0001).chance(40);
        let picked = {
            let mut board = self.world_mut().resource_mut::<NemesisBoard>();
            board.tribulation_armed = false;
            if board.pending_ambush.is_some() || !hit {
                return;
            }
            let pick = board
                .records
                .iter()
                .filter(|r| r.is_active() && r.knows_player && r.grudge >= 40 && !present.contains(&r.id))
                .max_by_key(|r| (r.grudge, std::cmp::Reverse(r.id)))
                .map(|r| (r.id, r.name.clone()));
            if let Some((id, _)) = &pick {
                board.pending_ambush = Some(*id);
            }
            pick
        };
        if let Some((_, name)) = picked {
            push_log(self.world_mut(), format!("Sensing your tribulation from afar, {name} comes to strike while you are weakest!"));
        }
    }

    fn resolve_pending_ambush(&mut self) {
        let Some(id) = self.world().resource::<NemesisBoard>().pending_ambush else { return };
        if self.is_sect_mode() || self.world().resource::<PendingCapture>().0.is_some() {
            return;
        }
        let Some((player, _, pname)) = player_info(self.world_mut()) else { return };
        let Some(ppos) = self.world().get::<GridPos>(player).copied() else { return };
        let valid = self.world().resource::<NemesisBoard>().get(id).is_some_and(|r| r.is_active());
        let on_map: Option<Entity> = {
            let world = self.world_mut();
            let mut q = world.query_filtered::<(Entity, &NemesisMark), Without<Dead>>();
            q.iter(world).find(|(_, m)| m.0 == id).map(|(e, _)| e)
        };
        if !valid {
            self.world_mut().resource_mut::<NemesisBoard>().pending_ambush = None;
            return;
        }
        if let Some(existing) = on_map {
            let title = {
                let mut board = self.world_mut().resource_mut::<NemesisBoard>();
                board.pending_ambush = None;
                board.get(id).map_or_else(|| "Your nemesis".to_string(), NemesisRecord::title)
            };
            if let Ok(mut em) = self.world_mut().get_entity_mut(existing) {
                em.insert((HostileAi, AutoTravel(Some(ppos))));
            }
            push_log(
                self.world_mut(),
                format!("{title} lets out a blood-curdling roar across the map and charges straight at you!"),
            );
            return;
        }
        let cells: Vec<GridPos> = self
            .tile_map()
            .iter()
            .filter(|(p, t)| t.is_walkable() && (4..=8).contains(&p.chebyshev(ppos)))
            .map(|(p, _)| p)
            .collect();
        if cells.is_empty() {
            return;
        }
        let mut rng = event_rng(self.world(), id ^ 0xA4B1_0000);
        let pick = cells[rng.below(cells.len() as u32) as usize];
        let Some(pos) = self.nearest_free_cell_except(pick, &[]) else { return };
        let Some(e) = self.spawn_nemesis(id, pos) else {
            self.world_mut().resource_mut::<NemesisBoard>().pending_ambush = None;
            return;
        };
        let day = current_day(self.world());
        let place = zone(self.world());
        let (title, line) = {
            let mut board = self.world_mut().resource_mut::<NemesisBoard>();
            board.pending_ambush = None;
            board.last_ambush_day = day;
            let r = board.get_mut(id).expect("record exists");
            r.remember(day, "Ambush", format!("Ambushed {pname} at {place}."));
            (r.title(), taunt(r, &pname))
        };
        push_log(self.world_mut(), format!("AMBUSH! {title} bursts from hiding! {line}"));
        let _ = e;
        self.refresh_vision();
    }

    /// Place nemesis `id` on the active map at `pos`, wearing its history: name, face, rank and
    /// level bonuses, traits, and any trophies taken from the player.
    pub fn spawn_nemesis(&mut self, id: u64, pos: GridPos) -> Option<Entity> {
        let rec = self.world().resource::<NemesisBoard>().get(id)?.clone();
        if !self.content().creatures.contains_key(&rec.creature) {
            return None;
        }
        let e = self.spawn_creature(&rec.creature, pos, false).ok()?;
        {
            let world = self.world_mut();
            let mut em = world.entity_mut(e);
            em.insert((
                DisplayName(rec.name.clone()),
                ProperName,
                Faction(rec.faction.clone()),
                NemesisMark(id),
                HostileAi,
            ));
            em.remove::<NeutralAi>();
            em.remove::<Home>();
            if !rec.personality.is_empty() {
                em.insert(PersonalityTraits(rec.personality.clone()));
            }
            if let Some(p) = rec.persona {
                em.insert(p);
            }
            if let Some(p) = rec.portrait.clone() {
                em.insert(p);
            }
            apply_record_stats(world, e, &rec);
        }
        if !rec.trophies.is_empty() {
            let reg = self.content().clone();
            let world = self.world_mut();
            let ids = spawn_entities(world, &rec.trophies);
            for save in &rec.trophies {
                let Some(&item) = ids.get(&save.id) else { continue };
                world.entity_mut(item).remove::<GridPos>();
                let slot = save.item.as_ref().and_then(|k| reg.items.get(k)).and_then(|d| d.equip.clone());
                // Wield it if a matching limb is free (or swap out what was there); else carry it.
                let swapped: Option<Option<Entity>> = slot.and_then(|kind| {
                    let mut body = world.get_mut::<Body>(e)?;
                    let part = body
                        .parts
                        .iter_mut()
                        .find(|p| p.kind == kind && !p.internal && p.condition != PartCondition::Severed)?;
                    Some(part.equipped.replace(item))
                });
                let to_bag = match swapped {
                    Some(old) => old,
                    None => Some(item),
                };
                if let Some(bagged) = to_bag
                    && let Some(mut inv) = world.get_mut::<Inventory>(e)
                {
                    inv.items.push(bagged);
                }
            }
        }
        if let Some(r) = self.world_mut().resource_mut::<NemesisBoard>().get_mut(id) {
            r.encounters += 1;
            r.knows_player = true;
            r.revealed = (r.revealed + 1).min(r.traits.len() as u8);
        }
        Some(e)
    }

    /// Officers of the faction holding the current settlement wait for you there.
    pub(crate) fn garrison_site_nemeses(&mut self) {
        if !is_enabled(self.world()) {
            return;
        }
        let faction = {
            let ws = self.world_state();
            if ws.overworld_pos.is_some() {
                return;
            }
            match ws.sites.get(ws.current_site as usize) {
                Some(s) if s.kind == SiteKind::BanditFortress => s.faction.clone(),
                _ => return,
            }
        };
        let present: BTreeSet<u64> = {
            let world = self.world_mut();
            let mut q = world.query_filtered::<&NemesisMark, Without<Dead>>();
            q.iter(world).map(|m| m.0).collect()
        };
        let mut officers: Vec<(u8, u8, u64)> = self
            .nemesis_board()
            .records
            .iter()
            .filter(|r| r.is_active() && r.faction == faction && !present.contains(&r.id))
            .map(|r| (r.rank, r.level, r.id))
            .collect();
        officers.sort_by(|a, b| b.cmp(a));
        let Some(ppos) = self.player_pos() else { return };
        let cells: Vec<GridPos> = self
            .tile_map()
            .iter()
            .filter(|(p, t)| t.is_walkable() && p.chebyshev(ppos) >= 10)
            .map(|(p, _)| p)
            .collect();
        if cells.is_empty() {
            return;
        }
        for (_, _, id) in officers.into_iter().take(2) {
            let mut rng = event_rng(self.world(), id ^ 0x6A22_150E);
            let pick = cells[rng.below(cells.len() as u32) as usize];
            if let Some(pos) = self.nearest_free_cell_except(pick, &[]) {
                self.spawn_nemesis(id, pos);
            }
        }
    }

    fn resolve_capture(&mut self, captor: Entity) {
        let Some((player, _, pname)) = player_info(self.world_mut()) else { return };
        let captor_alive = self.world().get_entity(captor).is_ok();
        let captor_pos = self.world().get::<GridPos>(captor).copied();
        let captor_name = if captor_alive { capitalize(&label(self.world(), captor).0) } else { "Your captor".to_string() };
        let personality: Vec<String> = self.world().get::<PersonalityTraits>(captor).map(|t| t.0.clone()).unwrap_or_default();
        let pre_rank = if captor_alive {
            self.world()
                .get::<NemesisMark>(captor)
                .and_then(|m| self.nemesis_board().get(m.0))
                .map_or(0, |r| r.rank)
        } else {
            0
        };
        let is_chief = captor_alive && self.world().get::<CreatureKind>(captor).is_some_and(|k| k.0 == "bandit_chief");
        let at_fortress = {
            let ws = self.world_state();
            ws.overworld_pos.is_none()
                && ws
                    .sites
                    .get(ws.current_site as usize)
                    .is_some_and(|s| s.kind == SiteKind::BanditFortress)
        };
        let stronghold_prison = pre_rank >= 1 || is_chief || at_fortress;
        let id = if captor_alive { promote(self.world_mut(), captor, Promotion::CapturedPlayer) } else { None };
        let day = current_day(self.world());
        let mut lines: Vec<String> = Vec::new();

        // Trophy: their best weapon.
        let weapon = {
            let world = self.world();
            let reg = world.resource::<ContentRegistry>();
            world.get::<Body>(player).and_then(|b| {
                b.equipped().find(|item| {
                    world
                        .get::<ItemKind>(*item)
                        .and_then(|k| reg.items.get(&k.0))
                        .is_some_and(|d| d.damage.is_some())
                })
            })
        };
        if let (Some(item), Some(id)) = (weapon, id) {
            let world = self.world_mut();
            let item_name = crate::items::display_name(world, item);
            if let Some(mut body) = world.get_mut::<Body>(player) {
                for p in body.parts.iter_mut() {
                    if p.equipped == Some(item) {
                        p.equipped = None;
                    }
                }
            }
            let sid = world.get::<StableId>(item).map_or(0, |s| s.0);
            let mut save = save_entity(world, sid, item);
            save.pos = None;
            save.name = Some(item_name.clone());
            world.despawn(item);
            if let Some(r) = world.resource_mut::<NemesisBoard>().get_mut(id) {
                r.trophies.push(save);
                r.remember(day, "Trophy", format!("Took {pname}'s {item_name} as a trophy."));
            }
            lines.push(format!("{captor_name} took your {item_name} as a trophy."));
        }

        if stronghold_prison {
            self.imprison_player_in_stronghold(captor, id);
            for l in lines {
                push_log(self.world_mut(), l);
            }
            return;
        }

        // Fate by personality (minor Rank-0 road bandit dump flow).
        let mut rng = event_rng(self.world(), id.unwrap_or(0) ^ 0xFA7E_0000);
        let fate = capture_fate(&personality, &mut rng);
        match fate {
            CaptureFate::Ransomed => {
                let world = self.world_mut();
                let taken = world.get_mut::<Wallet>(player).map_or(0, |mut w| {
                    let take = w.total_copper_value() * 6 / 10;
                    w.pay_copper_value(take);
                    take
                });
                if taken > 0 {
                    lines.push(format!("{captor_name} sold you back to the roads for {taken} copper worth of your own coin."));
                } else {
                    lines.push(format!("{captor_name} found your purse empty and beat you bloody for wasting their time."));
                }
            }
            CaptureFate::Crippled => {
                let hurt = crate::meridians::injure_specific_part_kind(self.world_mut(), player, &["arm", "hand", "legs", "feet"]);
                match hurt {
                    Some((part, cond)) => lines.push(format!("{captor_name} cruelly broke your {part} ({}) before casting you out.", cond.label())),
                    None => lines.push(format!("{captor_name} beat you within an inch of your life.")),
                }
            }
            CaptureFate::Drained => {
                let world = self.world_mut();
                if let Some(mut c) = world.get_mut::<Cultivation>(player) {
                    c.progress = 0;
                }
                if let Some(mut q) = world.get_mut::<Qi>(player) {
                    q.current = 0;
                }
                if let Some(id) = id
                    && let Some(r) = world.resource_mut::<NemesisBoard>().get_mut(id)
                {
                    r.level = (r.level + 1).min(MAX_LEVEL);
                }
                lines.push(format!("{captor_name} drained your meridians dry to feed their own cultivation."));
            }
            CaptureFate::Spared => {
                lines.push(format!("{captor_name} let you go with a warning: \"Grow stronger, or don't come back.\""));
            }
        }

        // The captor leaves the map with their prize.
        if captor_alive {
            withdraw_entity(self.world_mut(), captor);
        }

        // Days pass in captivity; no ambush right after waking.
        let days = 1 + rng.below(3) + if fate == CaptureFate::Drained { 2 } else { 0 };
        {
            let world = self.world_mut();
            world.resource_mut::<GameTime>().ticks += days as u64 * TICKS_PER_DAY;
            world.resource_mut::<NemesisBoard>().last_ambush_day = day + days;
            crate::world_sim::step_background_days(world, days);
            let mut board = world.resource_mut::<NemesisBoard>();
            board.pending_ambush = None;
        }
        let place = self.relocate_after_capture(player, captor_pos);
        if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
            hp.current = hp.current.max(hp.max / 4).max(1);
        }
        push_log(self.world_mut(), format!("You wake {days} day(s) later {place}, battered but breathing."));
        for l in lines {
            push_log(self.world_mut(), l);
        }
        self.refresh_vision();
    }

    fn relocate_after_capture(&mut self, player: Entity, captor_pos: Option<GridPos>) -> String {
        let target_site = {
            let ws = self.world_state();
            if ws.overland_active && !ws.sites.is_empty() {
                let (cx, cy) = ws.player_overworld_pos();
                ws.sites
                    .iter()
                    .filter(|s| matches!(s.kind, SiteKind::Village | SiteKind::MarketTown | SiteKind::ImperialCapital))
                    .min_by_key(|s| ((s.x - cx).abs().max((s.y - cy).abs()), s.id))
                    .map(|s| (s.id, s.name.clone()))
            } else {
                None
            }
        };
        if let Some((site, name)) = target_site {
            let here = {
                let ws = self.world_state();
                ws.overworld_pos.is_none() && ws.current_site == site
            };
            if !(here && self.current_floor() == 0) {
                if !here && self.travel_to_site_with(site, false, false).is_ok() {
                    return format!("dumped at the gates of {name}");
                }
                if here {
                    // Deeper in this site's realm: hauled back up to the surface.
                    while self.current_floor() > 0 {
                        let before = self.current_floor();
                        self.change_floor(player, -1);
                        if self.current_floor() == before {
                            break;
                        }
                    }
                    return format!("dumped outside {name}");
                }
            }
        }
        let map = self.tile_map().clone();
        let target = map.find(Tile::StairsUp).unwrap_or_else(|| {
            let from = captor_pos.unwrap_or_default();
            map.iter()
                .filter(|(_, t)| t.is_walkable())
                .max_by_key(|(p, _)| (p.chebyshev(from), std::cmp::Reverse((p.y, p.x))))
                .map(|(p, _)| p)
                .unwrap_or_default()
        });
        let spot = self.nearest_free_cell_except(target, &[player]).unwrap_or(target);
        if let Ok(mut e) = self.world_mut().get_entity_mut(player) {
            e.insert((spot, AutoTravel(None), Intent(None)));
        }
        format!("in a ditch near {}", zone(self.world()))
    }

    /// Can `verdict`s be passed on `target` (a beaten, adjacent nemesis)?
    pub fn nemesis_verdict_available(&mut self, target: Entity) -> bool {
        let Some(player) = self.player() else { return false };
        let world = self.world();
        if world.get::<NemesisMark>(target).is_none() || !is_candidate(world, target) {
            return false;
        }
        let low = world.get::<Health>(target).is_some_and(|h| h.current * 4 <= h.max);
        let adjacent = match (world.get::<GridPos>(player), world.get::<GridPos>(target)) {
            (Some(a), Some(b)) => a.chebyshev(*b) <= 1,
            _ => false,
        };
        low && adjacent
    }

    /// Judge a beaten nemesis: soul-brand them into service, humiliate them, or show mercy.
    pub fn nemesis_verdict(&mut self, target: Entity, verdict: NemesisVerdict) -> Result<String, String> {
        if !self.nemesis_verdict_available(target) {
            return Err("Beat a nemesis below a quarter of their health and stand beside them first.".to_string());
        }
        let (player, pid, pname) = player_info(self.world_mut()).ok_or("No embodied cultivator.")?;
        let id = self.world().get::<NemesisMark>(target).map(|m| m.0).ok_or("Not a nemesis.")?;
        let sid = self.world().get::<StableId>(target).map_or(0, |s| s.0);
        let name = capitalize(&label(self.world(), target).0);
        let day = current_day(self.world());
        let realm_order = |sim: &Simulation, e: Entity| {
            sim.world()
                .get::<Cultivation>(e)
                .and_then(|c| sim.content().realms.get(&c.realm).map(|r| r.order as i32))
                .unwrap_or(0)
        };
        let msg = match verdict {
            NemesisVerdict::Subjugate => {
                let diff = realm_order(self, player) - realm_order(self, target);
                let cowardly = self.nemesis_board().get(id).is_some_and(|r| r.traits.contains(&NemesisTrait::Cowardly));
                let chance = (55 + diff * 12 + if cowardly { 15 } else { 0 }).clamp(10, 90) as u32;
                if event_rng(self.world(), id ^ 0x5B5B_0000).chance(chance) {
                    let player_fac = self
                        .world()
                        .get::<Faction>(player)
                        .map_or_else(|| "jianghu".to_string(), |f| f.0.clone());
                    let world = self.world_mut();
                    world
                        .entity_mut(target)
                        .remove::<HostileAi>()
                        .insert((Companion { leader: pid }, Faction(player_fac)));
                    if let Some(mut c) = world.get_mut::<Cultivation>(player) {
                        c.karma -= 5;
                    }
                    if let Some(r) = world.resource_mut::<NemesisBoard>().get_mut(id) {
                        r.status = NemesisStatus::Turned;
                        r.grudge = 0;
                        r.remember(day, "Turned", format!("Soul-branded into the service of {pname}."));
                    }
                    format!("You sear a soul-brand into {name}'s sea of consciousness. They kneel, your follower now. (-5 karma)")
                } else {
                    let world = self.world_mut();
                    if let Some(mut hp) = world.get_mut::<Health>(target) {
                        hp.current = (hp.current + hp.max / 4).min(hp.max);
                    }
                    if let Some(r) = world.resource_mut::<NemesisBoard>().get_mut(id) {
                        r.grudge = (r.grudge + 20).min(100);
                        r.remember(day, "Defiance", format!("Tore free of {pname}'s soul-brand."));
                    }
                    format!("{name} spits blood and tears free of your will! \"Never!\"")
                }
            }
            NemesisVerdict::Humiliate => {
                let adapted = dominant_element_damage(self.world(), target);
                let world = self.world_mut();
                if let Some(r) = world.resource_mut::<NemesisBoard>().get_mut(id) {
                    r.rank = r.rank.saturating_sub(1);
                    r.grudge = (r.grudge + 25).min(100);
                    r.add_trait(NemesisTrait::Cowardly, true);
                    if let Some(el) = adapted {
                        r.adapted_element = Some(el);
                    }
                    r.remember(day, "Shame", format!("Humiliated before witnesses and cast out by {pname}."));
                }
                withdraw_entity(world, target);
                format!("You strip {name} of face and rank before the Jianghu. They flee in disgrace, burning with hatred.")
            }
            NemesisVerdict::Mercy => {
                let fac = self
                    .world()
                    .get::<Faction>(target)
                    .map(|f| f.0.clone())
                    .unwrap_or_else(|| "jianghu".to_string());
                let world = self.world_mut();
                if let Some(mut c) = world.get_mut::<Cultivation>(player) {
                    c.karma += 3;
                }
                crate::jianghu_code::add_face(world, 10);
                crate::jianghu_code::add_public_renown(world, 8);
                crate::jianghu_code::record_life_debt(
                    world,
                    sid,
                    name.clone(),
                    fac,
                    "spared in rival verdict".to_string(),
                );
                let reconciled = world.resource_mut::<NemesisBoard>().get_mut(id).is_some_and(|r| {
                    r.grudge -= 35;
                    r.remember(day, "Mercy", format!("Spared by {pname}."));
                    if r.grudge <= 0 {
                        r.grudge = 0;
                        r.status = NemesisStatus::Reconciled;
                        true
                    } else {
                        false
                    }
                });
                withdraw_entity(world, target);
                if reconciled {
                    format!("{name} bows to the dirt: \"I owe you my life. Our feud is ended.\" (+3 karma)")
                } else {
                    format!("{name} staggers away, shaken by your mercy. (+3 karma)")
                }
            }
        };
        self.push_replay(ReplayCommand::NemesisVerdict { target: sid, verdict });
        push_log(self.world_mut(), msg.clone());
        self.refresh_vision();
        Ok(msg)
    }

    /// 3-State `96×96` RGBA portrait classification & bytes for a `NemesisRecord`.
    pub fn nemesis_portrait_viewed(&self, nemesis_id: u64) -> Option<(crate::portrait::PortraitIdentityState, Vec<u8>)> {
        let style = self.content().portrait_style.as_ref()?;
        // If spawned on active floor, reuse the live 3-state identity renderer.
        if let Some(er) = self.world().iter_entities().find(|er| {
            er.get::<NemesisMark>().is_some_and(|m| m.0 == nemesis_id) && er.get::<Dead>().is_none()
        }) && let Some((state, img)) = self.portrait_image_viewed(er.id())
        {
            return Some((state, img.to_rgba(&style.palette)));
        }
        let rec = self.world().resource::<NemesisBoard>().get(nemesis_id)?;
        let mut portrait = match rec.portrait.clone() {
            Some(p) => p,
            None => {
                let mut rng = SimRng::derive(
                    self.seed() ^ nemesis_id.wrapping_mul(0x9E37_79B9_7F4A_7C15),
                    streams::NEMESIS,
                );
                let persona = rec.persona.unwrap_or(Persona {
                    sex: if rng.chance(70) { Sex::Male } else { Sex::Female },
                    age: 26 + (rec.rank as u32) * 7,
                });
                crate::portrait::generate(self.content(), persona, &mut rng)?
            }
        };
        let masked_kind = rec.creature.contains("masked")
            || rec.creature.contains("cutthroat")
            || rec.creature.contains("assassin");
        let state = if !rec.knows_player && rec.encounters == 0 {
            crate::portrait::PortraitIdentityState::UnknownSilhouette
        } else if masked_kind && rec.revealed < 2 {
            crate::portrait::PortraitIdentityState::MaskedFigure
        } else {
            crate::portrait::PortraitIdentityState::KnownFace
        };
        if state == crate::portrait::PortraitIdentityState::MaskedFigure {
            let m_id = if self.content().portrait_parts.contains_key("mask_iron_demon") {
                "mask_iron_demon"
            } else {
                "mask_silk_veil"
            };
            if let Some(pos) = portrait.parts.iter().position(|pid| {
                self.content()
                    .portrait_parts
                    .get(pid)
                    .is_some_and(|d| d.slot == crate::content::PortraitSlot::FaceMask)
            }) {
                portrait.parts[pos] = m_id.to_string();
            } else {
                portrait.parts.push(m_id.to_string());
            }
        }
        let base = crate::portrait::compose(self.content(), &portrait, rec.persona, &[])?;
        let final_img = match state {
            crate::portrait::PortraitIdentityState::UnknownSilhouette => {
                crate::portrait::to_unknown_silhouette(self.content(), &base)
            }
            _ => base,
        };
        Some((state, final_img.to_rgba(&style.palette)))
    }

    /// Pin a rival Nemesis's rumored whereabouts onto the World Atlas (`AtlasIntelState`).
    pub fn pin_nemesis_on_atlas(&mut self, nemesis_id: u64) -> Result<String, String> {
        self.pin_nemesis_on_atlas_inner(nemesis_id, true)
    }

    pub(crate) fn pin_nemesis_on_atlas_inner(&mut self, nemesis_id: u64, record: bool) -> Result<String, String> {
        let (title, faction) = {
            let rec = self
                .world()
                .resource::<NemesisBoard>()
                .get(nemesis_id)
                .ok_or("No rival with that id on the board.")?;
            (rec.title(), rec.faction.clone())
        };
        let (ow_w, ow_h, anchor_xy) = {
            let ws = self.world().resource::<WorldState>();
            let site = ws.sites.iter().find(|s| s.faction == faction).or_else(|| ws.sites.first());
            let xy = site.map_or((ws.player_overworld_pos().0, ws.player_overworld_pos().1), |s| (s.x, s.y));
            (ws.grid.width().max(20), ws.grid.height().max(20), xy)
        };
        let day = current_day(self.world());
        let subject_key = format!("nemesis_pin_{nemesis_id}");
        let cx = anchor_xy.0.clamp(1, ow_w - 2);
        let cy = anchor_xy.1.clamp(1, ow_h - 2);
        {
            let mut intel = self.world_mut().resource_mut::<crate::atlas_intel::AtlasIntelState>();
            if let Some(existing) = intel.rumors.iter_mut().find(|r| r.subject_key == subject_key) {
                existing.center_x = cx;
                existing.center_y = cy;
                existing.heard_day = day;
                existing.pinpointed = true;
            } else {
                let rid = intel.next_rumor_id.max(1);
                intel.next_rumor_id = rid + 1;
                intel.rumors.push(crate::atlas_intel::AtlasRumor {
                    id: rid,
                    subject_key,
                    kind: "nemesis".to_string(),
                    title: format!("Rival Sighting: {title}"),
                    source: "Nemesis Ledger".to_string(),
                    quote: format!("{title} was tracked near [{cx},{cy}]."),
                    heard_day: day,
                    center_x: cx,
                    center_y: cy,
                    base_radius: 4,
                    pinpointed: true,
                });
            }
        }
        if record {
            self.push_replay(ReplayCommand::PinNemesisAtlas(nemesis_id));
        }
        let msg = format!("Pinned [{title}] near [{cx},{cy}] on the Continental World Atlas!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Hire a Shadow Pavilion assassination contract directly against a `NemesisRecord` (`85c`).
    pub fn contract_nemesis_shadow_pavilion(&mut self, nemesis_id: u64) -> Result<String, String> {
        self.contract_nemesis_shadow_pavilion_inner(nemesis_id, true)
    }

    pub(crate) fn contract_nemesis_shadow_pavilion_inner(&mut self, nemesis_id: u64, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let cost = 85u64;
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(cost));
        if !paid {
            return Err("Shadow Pavilion contract on a named Nemesis costs 85c.".to_string());
        }
        let day = current_day(self.world());
        let (title, killed) = {
            let mut board = self.world_mut().resource_mut::<NemesisBoard>();
            let Some(rec) = board.get_mut(nemesis_id) else {
                return Err("No rival found with that id.".to_string());
            };
            if !rec.is_active() {
                return Err(format!("{} is not currently active on the board.", rec.title()));
            }
            rec.knows_player = true;
            rec.grudge = (rec.grudge + 35).min(100);
            rec.revealed = rec.traits.len() as u8;
            let slain = rec.rank <= 1;
            if slain {
                rec.status = NemesisStatus::Slain;
                rec.remember(day, "Contract", "Slain in the dark by Shadow Pavilion blades.");
            } else {
                rec.scars.push("shadow-needle scar across the ribs".to_string());
                rec.remember(day, "Contract", "Survived a Shadow Pavilion assassination attempt!");
            }
            (rec.title(), slain)
        };
        let msg = if killed {
            format!("Shadow Pavilion executed [{title}] (-85c), contract fulfilled!")
        } else {
            format!("Shadow Pavilion ambushed and scarred [{title}] (-85c, all traits revealed, +35 grudge)!")
        };
        if record {
            self.push_replay(ReplayCommand::ContractNemesisShadow(nemesis_id));
        }
        push_world_chronicle(self.world_mut(), day, msg.clone());
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
