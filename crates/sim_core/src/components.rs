//! Flat ECS components. No inheritance: behaviour emerges from which components an entity has.

use crate::content::IntRange;
use crate::fov::TileSet;
use crate::grid::{Direction, GridPos};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Energy required to take one action.
pub const ACTION_COST: i32 = 100;

/// Spawn-order id. Used to break ties deterministically (never rely on `Entity` bit patterns).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StableId(pub u64);

/// Human-readable name (distinct from Bevy's debug `Name`).
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayName(pub String);

/// The `DisplayName` is a personal name ("Lin Yunfeng"), so messages don't prefix "the".
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct ProperName;

/// Renderer-agnostic presentation hints taken from content definitions.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appearance {
    pub glyph: char,
    /// Slot in the active biome palette.
    pub palette_index: u8,
    /// Optional sprite key; clients fall back to `glyph` if no sprite is registered.
    pub sprite: Option<String>,
}

/// Content id of the creature definition this entity was spawned from.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatureKind(pub String);

/// Content id of the item definition this entity was spawned from.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemKind(pub String);

/// Per-instance state of an item: two rusted jians can differ in grade, quality and wear.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemInstance {
    pub grade: String,
    /// Index into the grade's sub-grades (0 = Low).
    pub sub_grade: u8,
    pub quality: String,
    /// `None` for items that never wear out.
    pub durability: Option<Durability>,
    /// Forging upgrades, +0 to +9.
    pub refinement: u8,
    /// Inscribed enchantments (`[[enchantment]]` ids, max 2).
    #[serde(default)]
    pub enchantments: Vec<String>,
    /// Socketed spirit stones / beast cores (`[[item]]` ids, max 2).
    #[serde(default)]
    pub sockets: Vec<String>,
    /// Blood-bound owner's [`StableId`] (empowers owner, resists others, never drops on sever).
    #[serde(default)]
    pub bound_to: Option<u64>,
    /// Awakened Artifact Spirit [`StableId`] in `SocialGraph`.
    #[serde(default)]
    pub spirit_id: Option<u64>,
    /// Last `GameTime.ticks` when `commune_spirit` granted Soul EXP / bond progress.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_spirit_commune_tick: Option<u64>,
    /// Harvested organ / root / core / nascent soul provenance when this item is a biological specimen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organ: Option<OrganSpecimen>,
    /// Player-created martial art or scripture id etched into an `inscribed_jade_slip`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inscribed_art: Option<String>,
    /// Remnant Nascent Soul ("Grandpa-in-a-Ring") housed inside an `ancient_soul_ring`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ring_soul: Option<crate::possession::RingSoulData>,
    /// Historical provenance ledger (creator, year forged, past owners, famous kills & ruins).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<crate::world_history::ItemHistory>,
    /// V4 Two-Stage material inheritance (`pine_wood`, `basalt`, `star_iron`, `spirit_jade`, ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    /// When `furniture_kit`, names the `[[furniture]]` definition it unpacks into.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub furniture_def: Option<String>,
    /// Locked items cannot be dropped, sold, thrown, or consumed by crafting recipes.
    #[serde(default)]
    pub locked: bool,
    /// StableId of the carried/equipped Storage Ring or Sub-Container holding this item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container_sid: Option<u64>,
    /// Mystery item awaiting Appraisal to reveal full quality/value.
    #[serde(default)]
    pub unappraised: bool,
    /// Faction owning this item before it was stolen (hot goods until fenced or reforged).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stolen_from: Option<String>,
    /// Forged antique bearing fabricated stele `ItemHistory`.
    #[serde(default)]
    pub counterfeit: bool,
    /// Whether a sharp appraiser/scholar has exposed this counterfeit antique.
    #[serde(default)]
    pub counterfeit_exposed: bool,
    /// Cracked by a failed high-tier quench: halves stats until repaired with ore at a forge.
    #[serde(default)]
    pub cracked: bool,
    /// Cooked by a jealous Heavenly Flame: grants +35 Qi and belches nether-fire!
    #[serde(default)]
    pub nether_glazed: bool,
    /// Mirage-bound loot that dissolves into desert sand at sunrise on the given day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirage_expires_day: Option<u32>,
    /// Batch F: Procedural relic/curio power + drawback (`#[serde(default)]`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curio: Option<crate::proc_systems::ProceduralCurio>,
}

pub const HARVEST_ROOT: u8 = 1 << 0;
pub const HARVEST_BLOODLINE: u8 = 1 << 1;
pub const HARVEST_CORE: u8 = 1 << 2;
pub const HARVEST_SOUL: u8 = 1 << 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrganKind {
    SpiritRoot,
    BloodlineEssence,
    GoldenCore,
    NascentSoul,
}

impl OrganKind {
    pub fn mask(self) -> u8 {
        match self {
            Self::SpiritRoot => HARVEST_ROOT,
            Self::BloodlineEssence => HARVEST_BLOODLINE,
            Self::GoldenCore => HARVEST_CORE,
            Self::NascentSoul => HARVEST_SOUL,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SpiritRoot => "Spirit Root",
            Self::BloodlineEssence => "Bloodline Essence",
            Self::GoldenCore => "Golden Core",
            Self::NascentSoul => "Nascent Soul",
        }
    }

    pub fn item_id(self) -> &'static str {
        match self {
            Self::SpiritRoot => "harvested_spirit_root",
            Self::BloodlineEssence => "bloodline_essence",
            Self::GoldenCore => "harvested_golden_core",
            Self::NascentSoul => "captive_nascent_soul",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::SpiritRoot => "spirit_root",
            Self::BloodlineEssence => "bloodline_essence",
            Self::GoldenCore => "golden_core",
            Self::NascentSoul => "nascent_soul",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "spirit_root" | "spirit root" => Some(Self::SpiritRoot),
            "bloodline_essence" | "bloodline essence" => Some(Self::BloodlineEssence),
            "golden_core" | "golden core" => Some(Self::GoldenCore),
            "nascent_soul" | "nascent soul" => Some(Self::NascentSoul),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrganSpecimen {
    pub kind: OrganKind,
    pub payload: String,
    pub grade: u8,
    pub donor_id: u64,
    pub donor_name: String,
    pub donor_faction: String,
}

impl ItemInstance {
    pub fn is_broken(&self) -> bool {
        self.durability.is_some_and(|d| d.current == 0)
    }

    pub fn is_stolen(&self) -> bool {
        self.stolen_from.is_some()
    }

    pub fn is_unexposed_counterfeit(&self) -> bool {
        self.counterfeit && !self.counterfeit_exposed
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Durability {
    pub current: u32,
    pub max: u32,
}

/// Speed-based scheduling: each world tick adds `speed`; acting costs [`ACTION_COST`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Energy {
    pub current: i32,
    pub speed: i32,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    pub current: i32,
    pub max: i32,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Combat {
    /// Natural attack damage (used when no weapon is equipped).
    pub damage: IntRange,
    /// Chance to hit, in percent.
    pub accuracy: u32,
    /// Natural armor; equipped armor adds to it.
    pub armor: i32,
}

/// Health of a body part. Meridians and the dantian are body parts too, so qi deviations,
/// injuries and medicine all work on the same model.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartCondition {
    #[default]
    Healthy,
    /// Qi flows poorly (meditation can clear it).
    Blocked,
    /// Torn; needs medicine before it can clear.
    Damaged,
    /// Gone (until heaven-defying medicine exists).
    Severed,
}

impl PartCondition {
    pub fn label(self) -> &'static str {
        match self {
            PartCondition::Healthy => "open",
            PartCondition::Blocked => "blocked",
            PartCondition::Damaged => "damaged",
            PartCondition::Severed => "severed",
        }
    }

    /// One step worse.
    pub fn worse(self) -> PartCondition {
        match self {
            PartCondition::Healthy => PartCondition::Blocked,
            PartCondition::Blocked => PartCondition::Damaged,
            PartCondition::Damaged | PartCondition::Severed => PartCondition::Severed,
        }
    }

    /// One step better (severed parts don't heal).
    pub fn better(self) -> PartCondition {
        match self {
            PartCondition::Blocked | PartCondition::Healthy => PartCondition::Healthy,
            PartCondition::Damaged => PartCondition::Blocked,
            PartCondition::Severed => PartCondition::Severed,
        }
    }
}

/// One part of a creature's body, possibly holding an equipped item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyPart {
    pub id: String,
    pub name: String,
    /// Matched against an item's `equip` kind.
    pub kind: String,
    pub equipped: Option<Entity>,
    /// Internal parts (meridians, dantian) hold no equipment and aren't shown as slots.
    pub internal: bool,
    pub condition: PartCondition,
}

impl BodyPart {
    pub fn from_def(def: &crate::content::BodyPartDef) -> Self {
        Self {
            id: def.id.clone(),
            name: def.name.clone(),
            kind: def.kind.clone(),
            equipped: None,
            internal: def.internal,
            condition: PartCondition::Healthy,
        }
    }
}

/// Anatomy. Equipment slots are simply body parts, so changing the body changes the slots.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct Body {
    pub parts: Vec<BodyPart>,
}

impl Body {
    /// Equipped items in body-part order.
    pub fn equipped(&self) -> impl Iterator<Item = Entity> + '_ {
        self.parts.iter().filter_map(|p| p.equipped)
    }

    /// Index of the part holding `item`.
    pub fn part_holding(&self, item: Entity) -> Option<usize> {
        self.parts.iter().position(|p| p.equipped == Some(item))
    }

    /// Number of non-severed hand parts on this body.
    pub fn usable_hand_count(&self) -> usize {
        self.parts
            .iter()
            .filter(|p| !p.internal && p.kind == "hand" && p.condition != PartCondition::Severed)
            .count()
    }

    /// Best part to equip an item of `kind` on: the first empty match, else the first match.
    pub fn slot_for(&self, kind: &str) -> Option<usize> {
        let mut matching = self
            .parts
            .iter()
            .enumerate()
            .filter(|(_, p)| p.kind == kind && !p.internal && p.condition != PartCondition::Severed);
        let first = matching.clone().next().map(|(i, _)| i);
        matching.find(|(_, p)| p.equipped.is_none()).map(|(i, _)| i).or(first)
    }
}

/// Carried (unequipped) items and how much weight the creature can carry in total.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct Inventory {
    pub items: Vec<Entity>,
    pub capacity: f32,
}

#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Faction(pub String);

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vision {
    pub radius: i32,
}

/// Cells this entity can currently see. Recomputed by `update_vision` whenever the entity
/// moves, its vision radius changes, or the terrain changes.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct Viewshed {
    pub visible: TileSet,
    /// Position and radius the cached `visible` set was computed for.
    pub computed_for: Option<(GridPos, i32)>,
}

/// Occupies its cell; other blockers cannot move into it.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct BlocksMovement;

/// The entity's actions come from the human player's command queue.
/// Any creature can gain or lose this; nothing else is player-specific.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct DirectPlayerControl;

/// Autonomous hostile behaviour (chase & attack other factions, wander otherwise).
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct HostileAi;

/// Marks a dead creature; it no longer acts or blocks.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Dead;

/// Persistent corpse state for named people, cultivators, and major beasts until decay.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Corpse {
    pub decay_ticks: u32,
    #[serde(default)]
    pub harvested: u8,
}

/// Grafted chimera spirit root and stolen organ provenance carried inside a cultivator.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraftedOrgans {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chimera_root: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub records: Vec<OrganSpecimen>,
}

/// Marks a reanimated corpse puppet forged from a named cultivator or beast corpse.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorpsePuppet {
    pub donor_id: u64,
    pub donor_name: String,
    pub donor_faction: String,
}

/// Active meridian-sealing needles/chains locking a captured player's qi circulation.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeridianSeal {
    pub layers: u8,
    pub captor_id: Option<u64>,
    pub faction: String,
    pub ransom_copper: u64,
    pub chest_pos: GridPos,
}

/// Short-lived tactical status ailments (lightning stun, sword-array root).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatStatus {
    #[serde(default)]
    pub stunned_turns: u8,
    #[serde(default)]
    pub rooted_turns: u8,
}

/// 1-turn windup/intent telegraph icon shown over enemies so combat reads like a puzzle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnemyIntentKind {
    Rush,
    Aim,
    Heal,
    Brace,
    Array,
    Alarm,
    Flee,
}

impl EnemyIntentKind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Rush => "rush",
            Self::Aim => "aim",
            Self::Heal => "heal",
            Self::Brace => "brace",
            Self::Array => "array",
            Self::Alarm => "alarm",
            Self::Flee => "flee",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Rush => "Bull-Rush (1t)",
            Self::Aim => "Aimed Qi Bolt (1t)",
            Self::Heal => "Healing Elixir (1t)",
            Self::Brace => "Iron Brace",
            Self::Array => "Array Cast",
            Self::Alarm => "Sounding Alarm",
            Self::Flee => "Retreating",
        }
    }
}

/// Procedural combat quirk assigned to named dungeon elites and floor guardians.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EliteQuirk {
    LightningRetaliating,
    MirrorSplitting,
    QiDrainingAura,
    FireImmune,
}

impl EliteQuirk {
    pub const ALL: [Self; 4] = [
        Self::LightningRetaliating,
        Self::MirrorSplitting,
        Self::QiDrainingAura,
        Self::FireImmune,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::LightningRetaliating => "Lightning-Retaliating",
            Self::MirrorSplitting => "Mirror-Splitting",
            Self::QiDrainingAura => "Qi-Draining Aura",
            Self::FireImmune => "Fire-Immune",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::LightningRetaliating => "Thunder-Counter",
            Self::MirrorSplitting => "Mirror-Split",
            Self::QiDrainingAura => "Qi-Drain",
            Self::FireImmune => "Fire-Immune",
        }
    }

    pub fn title_prefix(self) -> &'static str {
        match self {
            Self::LightningRetaliating => "Thunder-Warded",
            Self::MirrorSplitting => "Mirror-Veiled",
            Self::QiDrainingAura => "Qi-Devouring",
            Self::FireImmune => "Blaze-Born",
        }
    }
}

/// Per-entity tactical AI state (windup intents, brace stance, elite quirks, loot flight).
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TacticalState {
    #[serde(default)]
    pub intent: Option<EnemyIntentKind>,
    #[serde(default)]
    pub intent_dir: Option<Direction>,
    #[serde(default)]
    pub intent_target: Option<GridPos>,
    #[serde(default)]
    pub braced_turns: u8,
    #[serde(default)]
    pub cooldown: u8,
    #[serde(default)]
    pub quirk: Option<EliteQuirk>,
    #[serde(default)]
    pub quirk_triggered: bool,
    #[serde(default)]
    pub begged_mercy: bool,
    #[serde(default)]
    pub stealth_ready: bool,
    #[serde(default)]
    pub carrying_loot: bool,
    #[serde(default)]
    pub boss_phase2: bool,
}

/// Marks a member of a competing rival sect expedition inside a Secret Realm floor.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RivalExpeditionMember {
    pub sect_name: String,
    pub is_leader: bool,
}

/// Locked prison cell bars (keeps FOV open across the threshold while blocking prisoner exit).
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrisonDoor {
    pub hp: i32,
    pub lock_dc: i32,
    pub faction: String,
    pub ransom_copper: u64,
}

/// Stronghold jailer guarding a prisoner cell (supports bribe / ransom or turning hostile).
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrisonWarden {
    pub faction: String,
    pub ransom_copper: u64,
    pub chest_pos: GridPos,
}

/// Shackled/caged NPC held captive by the player.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CagedCaptive {
    pub captor_id: u64,
    pub orig_faction: String,
    pub interrogations: u8,
}

/// Tracks cumulative elemental damage suffered so surviving Nemeses adapt counter-elements.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElementalDamageTaken(pub std::collections::BTreeMap<String, i32>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrisonAction {
    PickLock,
    SmashDoor,
    BribeWarden,
    PayRansom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptiveAction {
    Ransom,
    Interrogate,
    Indoctrinate,
    ReleaseMercy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AimTarget {
    Arm,
    Legs,
    Head,
    Dantian,
}

impl AimTarget {
    pub const ALL: [AimTarget; 4] = [AimTarget::Arm, AimTarget::Legs, AimTarget::Head, AimTarget::Dantian];

    pub fn label(self) -> &'static str {
        match self {
            Self::Arm => "arm",
            Self::Legs => "legs",
            Self::Head => "head",
            Self::Dantian => "dantian",
        }
    }

    pub fn qi_cost(self) -> i32 {
        match self {
            Self::Dantian => 4,
            _ => 2,
        }
    }

    pub fn acc_penalty(self) -> i32 {
        match self {
            Self::Arm => -10,
            Self::Legs => -8,
            Self::Head => -14,
            Self::Dantian => -18,
        }
    }
}

/// Something an actor can do with its turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Pass the turn.
    Wait,
    /// Step one cell; bumping a hostile creature attacks it.
    Move(Direction),
    /// Melee an adjacent entity.
    Attack(Entity),
    /// Aimed tactical melee strike targeting a limb, head, or dantian.
    AimedAttack(Entity, AimTarget),
    /// Extend Divine Sense to actively inspect a visible creature's stats and aura.
    Probe(Entity),
    /// Walk toward a cell over several turns (interrupted when hostiles come into view).
    TravelTo(GridPos),
    /// Pick up an item lying on the actor's cell.
    PickUp(Entity),
    /// Drop a carried or equipped item onto the actor's cell.
    Drop(Entity),
    /// Equip a carried item on a matching body part (swapping out what's there if needed).
    Equip(Entity),
    /// Move an equipped item back into the inventory.
    Unequip(Entity),
    /// Use a carried item: eat food, drink from a container, apply a salve...
    Use(Entity),
    /// Throw a carried or equipped item at a visible cell within the item's range.
    Throw(Entity, GridPos),
    /// Sit and circulate qi; continues automatically until done or interrupted.
    Meditate,
    /// Attempt to break through to the next cultivation realm.
    Breakthrough,
    /// Use the technique in slot `n` of the actor's [`Techniques`], aimed at a cell.
    UseTechnique(u8, GridPos),
    /// Choose a branching specialized Dao evolution for the technique in `slot` (`choice` index).
    ChooseTechniqueEvolution(u8, u8),
    /// Go down the stairs the actor is standing on.
    Descend,
    /// Go up the stairs the actor is standing on.
    Ascend,
    /// Auto-explore: walk to unexplored areas and collect items until something interesting happens.
    Explore,
    /// Talk with an adjacent person.
    Talk(Entity),
    /// Give a carried item to an adjacent creature.
    Give(Entity, Entity),
    /// Ask an adjacent person what they know about the realm.
    AskAbout(Entity),
    /// Insult an adjacent person.
    Insult(Entity),
    /// Ask an adjacent person to travel and fight with you.
    Recruit(Entity),
    /// Non-lethal martial duel with an adjacent peaceful person (stops at 25% HP).
    Spar(Entity),
    /// Train together with an ally/master/disciple (grants cultivation progress & may teach a technique).
    Train(Entity),
    /// Intimidate an adjacent peaceful person into surrendering something of value.
    Threaten(Entity),
    /// Part ways amicably with an adjacent companion.
    Dismiss(Entity),
    /// Propose a lasting bond (Friend, SwornSibling, Master, Disciple).
    ProposeBond(Entity, crate::social::Bond),
    /// Romantic courtship with an adjacent compatible person.
    Court(Entity),
    /// Confess romantic devotion (becomes Partner if reciprocated).
    Confess(Entity),
    /// Marry an adjacent Partner (becomes Spouse, unlocks Dual Harmony).
    Marry(Entity),
    /// Welcome a child with an adjacent Spouse.
    HaveChild(Entity),
    /// Secluded cultivation / time-skip (`years` = 1 or 5): ages people, advances qi, checks lifespan.
    Seclude(u8),
    /// Mark/unmark an item as a clan heirloom.
    ToggleHeirloom(Entity),
    /// Continue the lineage as a living heir (`StableId` u64).
    SucceedAs(u64),
    /// Craft a recipe (`index` into sorted `ContentRegistry::recipes`).
    Craft(u16),
    /// Refine an item +1..+9 using a carried spirit stone or spirit-iron ore.
    RefineItem(Entity),
    /// Inscribe enchantment (`enc_idx` into sorted `ContentRegistry::enchantments`) onto `item`.
    InscribeItem(Entity, u16),
    /// Socket a carried beast core or spirit stone into an item.
    SocketItem(Entity, Entity),
    /// Blood-refine an item (binds to actor; awakens high-grade or +4+ artifacts as spirits).
    BloodBind(Entity),
    /// Commune with an awakened treasure's artifact spirit.
    CommuneSpirit(Entity),
    /// Harvest a mature `SpiritCrop` standing on the floor.
    HarvestCrop(Entity),
    /// Step through paired space-folding Teleport Beacon arrays on the floor.
    UseTeleportArray,
    /// Draw 1 physical currency item out of the creature's pouch into inventory.
    WithdrawCurrency(CurrencyKind),
    /// Trade: buy an unequipped item from an adjacent merchant NPC (`merchant, item`).
    BuyItem(Entity, Entity),
    /// Trade: sell an unequipped carried item to an adjacent merchant NPC (`merchant, item`).
    SellItem(Entity, Entity),
    /// Swear a binding Heart-Demon Oath with an adjacent person.
    SwearOath(Entity, crate::oaths::OathKind),
    /// Personally pass cultivation method/technique and guide a disciple's breakthrough.
    ImpartDao(Entity),
    /// Accept an obsessive admirer into permanent Ride-or-Die devotion.
    EmbraceDevotion(Entity),
    /// Confront an obsessive admirer (`Tempered` vs. crimson `SecludedFury` trap climax).
    RebukeObsession(Entity),
    /// Burn incense / spirit offering at an adjacent Ancestral Spirit Tablet for counsel & protection.
    OfferIncense(Entity),
}

impl Action {
    pub fn is_item_action(&self) -> bool {
        matches!(
            self,
            Action::PickUp(_)
                | Action::Drop(_)
                | Action::Equip(_)
                | Action::Unequip(_)
                | Action::Use(_)
                | Action::Throw(..)
                | Action::WithdrawCurrency(_)
        )
    }

    pub fn is_cultivation_action(&self) -> bool {
        matches!(self, Action::Meditate | Action::Breakthrough | Action::UseTechnique(..) | Action::ChooseTechniqueEvolution(..))
    }

    pub fn is_social_action(&self) -> bool {
        matches!(
            self,
            Action::Talk(_)
                | Action::Give(..)
                | Action::AskAbout(_)
                | Action::Insult(_)
                | Action::Recruit(_)
                | Action::Spar(_)
                | Action::Train(_)
                | Action::Threaten(_)
                | Action::Dismiss(_)
                | Action::ProposeBond(..)
                | Action::BuyItem(..)
                | Action::SellItem(..)
                | Action::SwearOath(..)
                | Action::ImpartDao(_)
                | Action::EmbraceDevotion(_)
                | Action::RebukeObsession(_)
                | Action::OfferIncense(_)
        )
    }

    pub fn is_family_action(&self) -> bool {
        matches!(
            self,
            Action::Court(_)
                | Action::Confess(_)
                | Action::Marry(_)
                | Action::HaveChild(_)
                | Action::Seclude(_)
                | Action::ToggleHeirloom(_)
                | Action::SucceedAs(_)
        )
    }

    pub fn is_craft_action(&self) -> bool {
        matches!(
            self,
            Action::Craft(_)
                | Action::RefineItem(_)
                | Action::InscribeItem(..)
                | Action::SocketItem(..)
                | Action::BloodBind(_)
                | Action::CommuneSpirit(_)
                | Action::HarvestCrop(_)
                | Action::UseTeleportArray
        )
    }
}

/// Qi stored in the dantian.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Qi {
    pub current: i32,
    pub max: i32,
}

/// Where a creature stands on the cultivation ladder.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cultivation {
    /// Current realm id.
    pub realm: String,
    /// Stage within the realm (index into the realm's `stages`).
    pub stage: u8,
    /// Progress within the current stage.
    pub progress: u32,
    /// Cultivation method id, if any.
    pub method: Option<String>,
    /// Bonus (percent points) to the next breakthrough attempt, from pills.
    pub breakthrough_aid: i32,
    /// Accumulated heart demons from oaths broken, slaughter, or failed breakthroughs.
    #[serde(default)]
    pub heart_demon: u32,
    /// Spiritual karma (positive from heroic rescue, negative from cruelty/murder).
    #[serde(default)]
    pub karma: i32,
    /// Permanent Golden Core quality grade (`1..=9`, where `1` is flawless).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub golden_core_grade: Option<u8>,
    /// Lifetime dose count per pill item id (drives diminishing efficacy).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pill_repeats: BTreeMap<String, u16>,
    /// Last day index on which sparring yielded insight.
    #[serde(default)]
    pub last_spar_day: u32,
    /// Last day index on which guided training succeeded.
    #[serde(default)]
    pub last_train_day: u32,
}

/// Innate physiques and bloodline ids (`[[physique]]`).
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InnatePhysiques(pub Vec<String>);

/// Three Paths cultivation beyond the Qi path: Body Tempering and Soul (Divine Sense).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreePaths {
    pub body_stage: u8,
    pub body_exp: u32,
    pub soul_stage: u8,
    pub soul_exp: u32,
}

/// Dao comprehension and per-technique mastery scores.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DaoMastery {
    pub daos: BTreeMap<String, u32>,
    pub techniques: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub evolutions: BTreeMap<String, String>,
}

/// Accumulated pill toxicity on a cultivator (decays over time; high toxicity dulls pills).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PillToxicity(pub u32);

/// Deployed map formation / array (`[[formation]]`).
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedFormation {
    pub def_id: String,
    pub owner_id: u64,
    #[serde(default)]
    pub charges: u8,
    #[serde(default)]
    pub spirit_stones: u32,
    #[serde(default)]
    pub siphon_qi: bool,
    #[serde(default)]
    pub ancient_seal: bool,
    #[serde(default)]
    pub array_skill: u8,
    #[serde(default)]
    pub hostile_array: bool,
}

/// Ancient cultivator trapped inside a ruin Sealing Array (`ancient_seal = true`).
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AncientPrisoner {
    pub skill_id: u32,
    pub dao: String,
    pub righteous: bool,
    #[serde(default)]
    pub bargained: bool,
}

/// Escaping top-grade alchemy elixir with tiny ginseng legs (`sentient_pill`).
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentientPill {
    pub item_id: String,
    pub turns_left: u8,
}

/// Temporary wacky qi-deviation side effects (reversed directional inputs, stray sword-qi leaks).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QiMishap {
    pub reversed_turns: u8,
    pub leaky_sword_turns: u8,
}

/// Marker linking a live map entity on the 80x50 Overworld layer back to `WorldState.roving_parties`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverworldRovingRef(pub u64);

/// Freeform *Dongfu* cave-abode construction options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildKind {
    SpiritWoodWall,
    JadeStoneWall,
    IronveinWall,
    CaveDoor,
    PillFurnace,
    ForgeAnvil,
    SpiritWell,
    MeditationDais,
    HerbPlot,
}

impl BuildKind {
    pub const ALL: [Self; 9] = [
        Self::SpiritWoodWall,
        Self::JadeStoneWall,
        Self::IronveinWall,
        Self::CaveDoor,
        Self::PillFurnace,
        Self::ForgeAnvil,
        Self::SpiritWell,
        Self::MeditationDais,
        Self::HerbPlot,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::SpiritWoodWall => "Spirit-Wood Wall",
            Self::JadeStoneWall => "Jade-Stone Wall",
            Self::IronveinWall => "Ironvein Wall",
            Self::CaveDoor => "Cave Doorway",
            Self::PillFurnace => "Pill Furnace",
            Self::ForgeAnvil => "Forge Anvil",
            Self::SpiritWell => "Spirit Well",
            Self::MeditationDais => "Meditation Dais",
            Self::HerbPlot => "Herb Plot",
        }
    }

    pub fn element(self) -> crate::content::Element {
        use crate::content::Element;
        match self {
            Self::SpiritWoodWall | Self::CaveDoor | Self::HerbPlot => Element::Wood,
            Self::JadeStoneWall | Self::MeditationDais => Element::Earth,
            Self::IronveinWall | Self::ForgeAnvil => Element::Metal,
            Self::PillFurnace => Element::Fire,
            Self::SpiritWell => Element::Water,
        }
    }

    pub fn cost_copper(self) -> u64 {
        match self {
            Self::SpiritWoodWall | Self::CaveDoor => 15,
            Self::JadeStoneWall | Self::HerbPlot => 20,
            Self::IronveinWall => 25,
            Self::SpiritWell | Self::MeditationDais => 30,
            Self::PillFurnace | Self::ForgeAnvil => 40,
        }
    }

    pub fn is_wall(self) -> bool {
        matches!(self, Self::SpiritWoodWall | Self::JadeStoneWall | Self::IronveinWall)
    }

    pub fn required_materials(self) -> (&'static [&'static str], &'static str) {
        match self {
            Self::SpiritWoodWall | Self::CaveDoor | Self::HerbPlot => {
                (&["timber_plank", "raw_timber_log", "raw_bamboo_culm"], "1x Timber/Bamboo")
            }
            Self::JadeStoneWall | Self::MeditationDais | Self::SpiritWell => {
                (&["cut_stone_block", "polished_jade_slab", "raw_stone_chunk", "raw_jade_boulder"], "1x Stone/Jade")
            }
            Self::IronveinWall | Self::PillFurnace | Self::ForgeAnvil => {
                (&["metal_ingot", "cut_stone_block", "spirit_iron_ore", "raw_stone_chunk"], "1x Ingot/Stone")
            }
        }
    }

    pub fn glyph(self) -> char {
        match self {
            Self::SpiritWoodWall | Self::JadeStoneWall | Self::IronveinWall => '#',
            Self::CaveDoor => '+',
            Self::PillFurnace => '&',
            Self::ForgeAnvil => 'T',
            Self::SpiritWell => 'O',
            Self::MeditationDais => '^',
            Self::HerbPlot => '"',
        }
    }

    pub fn palette_index(self) -> u8 {
        match self {
            Self::SpiritWoodWall | Self::HerbPlot => 20,
            Self::JadeStoneWall | Self::MeditationDais => 29,
            Self::IronveinWall | Self::ForgeAnvil => 11,
            Self::CaveDoor => 13,
            Self::PillFurnace => 27,
            Self::SpiritWell => 30,
        }
    }

    pub fn sprite(self) -> &'static str {
        match self {
            Self::SpiritWoodWall | Self::JadeStoneWall | Self::IronveinWall => "wall",
            Self::CaveDoor => "dongfu_door",
            Self::PillFurnace => "bronze_pill_furnace",
            Self::ForgeAnvil => "spirit_iron_ore",
            Self::SpiritWell => "spirit_stone",
            Self::MeditationDais => "ancestral_spirit_tablet",
            Self::HerbPlot => "lingzhi",
        }
    }
}

/// Player-constructed wall, cave door, or workshop fixture inside a local map.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedStructure {
    pub kind: BuildKind,
    pub builder_id: u64,
}

/// Faction land patrol / tax collector dispatched when building without a deed or illusion veil.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LandTaxCollector {
    pub faction: String,
    pub amount_copper: u64,
    #[serde(default)]
    pub paid: bool,
    #[serde(default)]
    pub escalation_stage: u8,
}

/// Active opponent in a legal 1v1 Sect Gate Honor Challenge or Tournament bout.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HonorDuelist {
    pub sect_faction: String,
    pub rung: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tournament_round: Option<u8>,
}

/// Swaggering NPC impostor spreading exaggerated stories under the player's name.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImpostorState {
    pub claims_name: String,
    pub boast: String,
    #[serde(default)]
    pub settled: bool,
}

/// Enshrined Spirit Tablet anchoring a fallen elder/ancestor's remnant spirit & daily counsel.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpiritTablet {
    pub ancestor_id: u64,
    pub ancestor_name: String,
    pub ancestor_realm: String,
    pub realm_order: u32,
    #[serde(default)]
    pub incense_turns: u32,
    #[serde(default)]
    pub last_counsel_day: u32,
}

/// Planted medicinal herb crop growing in a spirit field or cavern.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpiritCrop {
    pub herb_id: String,
    pub growth: u8,
    #[serde(default)]
    pub watered: bool,
    #[serde(default)]
    pub spirit_infused: bool,
    #[serde(default)]
    pub mutated: bool,
}

/// Known techniques; `Action::UseTechnique(slot, ..)` indexes this list.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Techniques(pub Vec<String>);

/// Mutation ids (physiques, bloodlines, deviations) the creature has.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mutations(pub Vec<String>);

/// The creature is in a meditation session (auto-continues like travel).
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Meditating;

/// Remaining uses of an item's contained liquid (per item instance).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Charges(pub u32);

/// The action an actor has chosen for its current turn.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Intent(pub Option<Action>);

/// Multi-turn travel goal (player click-to-travel today, colonist jobs later).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoTravel(pub Option<GridPos>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sex {
    Male,
    Female,
}

impl Sex {
    pub fn label(self) -> &'static str {
        match self {
            Sex::Male => "man",
            Sex::Female => "woman",
        }
    }
}

/// Romantic preference (whether romance is enabled and who attracts this person).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RomancePref {
    pub enabled: bool,
    pub target: crate::content::SexFilter,
}

impl Default for RomancePref {
    fn default() -> Self {
        Self { enabled: true, target: crate::content::SexFilter::Any }
    }
}

/// Who a person is, beyond their body: sex and age (people only).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Persona {
    pub sex: Sex,
    pub age: u32,
}

/// Per-layer pixel nudge (`-6..=6`) and horizontal flip applied during portrait composition.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PortraitTransform {
    pub dx: i8,
    pub dy: i8,
    pub flip_x: bool,
}

impl PortraitTransform {
    pub fn is_identity(&self) -> bool {
        self.dx == 0 && self.dy == 0 && !self.flip_x
    }
}

/// A person's face: one portrait part id per slot plus their color ramps (indices into the
/// portrait style's lists) and optional per-layer transforms. Pixels are composed on demand by
/// [`crate::portrait::compose`].
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Portrait {
    pub parts: Vec<String>,
    pub skin: u8,
    pub hair: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hair_sub: Option<u8>,
    pub eyes: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eyes_right: Option<u8>,
    pub cloth: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ornament: Option<u8>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub transforms: std::collections::BTreeMap<crate::content::PortraitSlot, PortraitTransform>,
}

/// Peaceful AI: lives near [`Home`], never starts fights. Replaced by [`HostileAi`] if attacked.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct NeutralAi;

/// Where a creature lives; neutral AI wanders within a few cells of it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Home(pub GridPos);

/// Personality trait ids (`[[personality_trait]]`).
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonalityTraits(pub Vec<String>);

/// Spirit root id (`[[spirit_root]]`): talent for cultivation.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpiritRoot(pub String);

/// Spirit-stone & coin denominations tracked automatically inside a creature's [`Wallet`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurrencyKind {
    CopperCash,
    SpiritStone,
    MidSpiritStone,
    HighSpiritStone,
    ImmortalSpiritJade,
}

impl CurrencyKind {
    pub const ALL: [CurrencyKind; 5] = [
        CurrencyKind::CopperCash,
        CurrencyKind::SpiritStone,
        CurrencyKind::MidSpiritStone,
        CurrencyKind::HighSpiritStone,
        CurrencyKind::ImmortalSpiritJade,
    ];

    pub fn from_item_id(id: &str) -> Option<Self> {
        match id {
            "copper_cash" => Some(Self::CopperCash),
            "spirit_stone" => Some(Self::SpiritStone),
            "mid_spirit_stone" => Some(Self::MidSpiritStone),
            "high_spirit_stone" => Some(Self::HighSpiritStone),
            "immortal_spirit_jade" => Some(Self::ImmortalSpiritJade),
            _ => None,
        }
    }

    pub fn item_id(self) -> &'static str {
        match self {
            Self::CopperCash => "copper_cash",
            Self::SpiritStone => "spirit_stone",
            Self::MidSpiritStone => "mid_spirit_stone",
            Self::HighSpiritStone => "high_spirit_stone",
            Self::ImmortalSpiritJade => "immortal_spirit_jade",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::CopperCash => "copper cash",
            Self::SpiritStone => "low-grade spirit stone",
            Self::MidSpiritStone => "mid-grade spirit stone",
            Self::HighSpiritStone => "high-grade spirit stone",
            Self::ImmortalSpiritJade => "immortal spirit jade",
        }
    }

    /// Standard exchange value expressed in copper cash.
    pub fn copper_value(self) -> u64 {
        match self {
            Self::CopperCash => 1,
            Self::SpiritStone => 20,
            Self::MidSpiritStone => 100,
            Self::HighSpiritStone => 500,
            Self::ImmortalSpiritJade => 2500,
        }
    }
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

/// Auto-collected weightless currency pouch attached to creatures.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wallet {
    #[serde(skip_serializing_if = "is_zero_u64")]
    pub copper: u64,
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub low_stones: u32,
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub mid_stones: u32,
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub high_stones: u32,
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub immortal_jade: u32,
}

impl Wallet {
    pub fn is_empty(&self) -> bool {
        self.copper == 0 && self.low_stones == 0 && self.mid_stones == 0 && self.high_stones == 0 && self.immortal_jade == 0
    }

    pub fn count(&self, kind: CurrencyKind) -> u64 {
        match kind {
            CurrencyKind::CopperCash => self.copper,
            CurrencyKind::SpiritStone => self.low_stones as u64,
            CurrencyKind::MidSpiritStone => self.mid_stones as u64,
            CurrencyKind::HighSpiritStone => self.high_stones as u64,
            CurrencyKind::ImmortalSpiritJade => self.immortal_jade as u64,
        }
    }

    pub fn add(&mut self, kind: CurrencyKind, amount: u32) {
        match kind {
            CurrencyKind::CopperCash => self.copper = self.copper.saturating_add(amount as u64),
            CurrencyKind::SpiritStone => self.low_stones = self.low_stones.saturating_add(amount),
            CurrencyKind::MidSpiritStone => self.mid_stones = self.mid_stones.saturating_add(amount),
            CurrencyKind::HighSpiritStone => self.high_stones = self.high_stones.saturating_add(amount),
            CurrencyKind::ImmortalSpiritJade => self.immortal_jade = self.immortal_jade.saturating_add(amount),
        }
    }

    pub fn spend(&mut self, kind: CurrencyKind, amount: u32) -> bool {
        if self.count(kind) < amount as u64 {
            return false;
        }
        match kind {
            CurrencyKind::CopperCash => self.copper -= amount as u64,
            CurrencyKind::SpiritStone => self.low_stones -= amount,
            CurrencyKind::MidSpiritStone => self.mid_stones -= amount,
            CurrencyKind::HighSpiritStone => self.high_stones -= amount,
            CurrencyKind::ImmortalSpiritJade => self.immortal_jade -= amount,
        }
        true
    }

    /// Total purchasing power expressed in copper cash.
    pub fn total_copper_value(&self) -> u64 {
        self.copper
            .saturating_add((self.low_stones as u64).saturating_mul(CurrencyKind::SpiritStone.copper_value()))
            .saturating_add((self.mid_stones as u64).saturating_mul(CurrencyKind::MidSpiritStone.copper_value()))
            .saturating_add((self.high_stones as u64).saturating_mul(CurrencyKind::HighSpiritStone.copper_value()))
            .saturating_add((self.immortal_jade as u64).saturating_mul(CurrencyKind::ImmortalSpiritJade.copper_value()))
    }

    /// Add `amount` copper worth of coinage, promoting whole higher tiers cleanly.
    pub fn receive_copper_value(&mut self, mut amount: u64) {
        for tier in [CurrencyKind::HighSpiritStone, CurrencyKind::MidSpiritStone, CurrencyKind::SpiritStone] {
            let val = tier.copper_value();
            if amount >= val {
                let n = (amount / val).min(u32::MAX as u64) as u32;
                self.add(tier, n);
                amount -= n as u64 * val;
            }
        }
        self.copper = self.copper.saturating_add(amount);
    }

    /// Spend `cost` copper worth of currency, consuming smallest denominations first and making change.
    pub fn pay_copper_value(&mut self, cost: u64) -> bool {
        if self.total_copper_value() < cost {
            return false;
        }
        let mut rem = cost;
        let take_c = self.copper.min(rem);
        self.copper -= take_c;
        rem -= take_c;
        for tier in [
            CurrencyKind::SpiritStone,
            CurrencyKind::MidSpiritStone,
            CurrencyKind::HighSpiritStone,
            CurrencyKind::ImmortalSpiritJade,
        ] {
            if rem == 0 {
                break;
            }
            let avail = self.count(tier);
            if avail == 0 {
                continue;
            }
            let val = tier.copper_value();
            let take = rem.div_ceil(val).min(avail);
            self.spend(tier, take as u32);
            let paid = take * val;
            if paid >= rem {
                let change = paid - rem;
                rem = 0;
                if change > 0 {
                    self.receive_copper_value(change);
                }
            } else {
                rem -= paid;
            }
        }
        true
    }

    pub fn short_label(&self) -> String {
        let mut parts = Vec::new();
        if self.immortal_jade > 0 {
            parts.push(format!("{}j", self.immortal_jade));
        }
        if self.high_stones > 0 {
            parts.push(format!("{}H", self.high_stones));
        }
        if self.mid_stones > 0 {
            parts.push(format!("{}M", self.mid_stones));
        }
        if self.low_stones > 0 {
            parts.push(format!("{}S", self.low_stones));
        }
        if self.copper > 0 || parts.is_empty() {
            parts.push(format!("{}c", self.copper));
        }
        parts.join(" ")
    }
}

/// Travels with and fights for the creature with this stable id.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Companion {
    pub leader: u64,
}

/// Marker separating daily-coin hired *Biaoju* mercenaries from sworn companions.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MercenaryTag;

/// Submerged swimming breath tracker (`CanalWater` / `SwiftRiver`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwimState {
    pub breath: i32,
    pub max_breath: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_dry_pos: Option<GridPos>,
}

/// Restorative warm-spring radiance gained from soaking in a Bathhouse or Hot Spring.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BathhouseBuff {
    pub ticks_left: u32,
}

/// 4-phase daily settlement routine (`work_pos` by Dawn/Day, `leisure_pos` at Dusk,
/// `bed_pos` asleep indoors at Night with reduced vision unless `night_watch`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcSchedule {
    pub work_pos: GridPos,
    pub leisure_pos: GridPos,
    pub bed_pos: GridPos,
    #[serde(default)]
    pub night_watch: bool,
}

/// Trap mechanism rigged inside a storage chest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChestTrapKind {
    PoisonNeedle,
    ThunderTalisman,
    NumbingMiasma,
    SoulAlarmBell,
}

impl ChestTrapKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::PoisonNeedle => "Poison-Needle Spring",
            Self::ThunderTalisman => "Thunder-Seal Trap",
            Self::NumbingMiasma => "Numbing-Miasma Vial",
            Self::SoulAlarmBell => "Soul-Alarm Bell",
        }
    }
}

/// V4 placed interior furniture, crafting workstation, chest, door, or trapdoor.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedFurniture {
    pub def_id: String,
    pub material: String,
    pub hp: i32,
    pub max_hp: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_faction: Option<String>,
    #[serde(default)]
    pub fee_copper: u64,
    #[serde(default)]
    pub closed: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub concealed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trap: Option<ChestTrapKind>,
    #[serde(default)]
    pub trap_armed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basement_id: Option<u32>,
    #[serde(default)]
    pub facing: u8,
}

/// Harvestable wilderness/outskirt tree, bamboo culm, stone outcrop, ore vein, or jade seam.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestableNode {
    pub node_kind: String,
    pub material: String,
    pub yield_item: String,
    pub remaining: u8,
    #[serde(default)]
    pub max_remaining: u8,
    #[serde(default)]
    pub regrow_at_tick: u64,
}

/// Ambient wilderness/canal/cavern wildlife steering state.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WildlifeAi {
    pub kind: String,
    #[serde(default)]
    pub skittish: bool,
    #[serde(default)]
    pub fleeing_turns: u8,
    #[serde(default)]
    pub home_pos: Option<GridPos>,
    #[serde(default)]
    pub graze_cooldown: u8,
}

/// A secluded Nascent Soul grandmaster disguised as a humble townsfolk sweeper or beggar.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisguisedOldMonster {
    #[serde(default)]
    pub unveiled: bool,
    #[serde(default)]
    pub hostile: bool,
    #[serde(default)]
    pub realm_tier: u8,
    #[serde(default)]
    pub reward_given: bool,
}

/// Chronic room-aura accumulation from lingering or secluding inside auspicious or baleful rooms.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FengShuiExposure {
    pub baleful_ticks: u32,
    pub auspicious_ticks: u32,
}

/// How a cultivator projects their *Weiya* (realm pressure) aura toward weaker beings.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuraStance {
    /// Projects full realm suppression: weaker foes cower/flee; intimidates mortals & rivals.
    Unleashed,
    /// Keeps aura politely leashed so townsfolk & wild creatures aren't terrified by your presence.
    #[default]
    Restrained,
    /// Actively masks realm aura like a disguised wanderer/old monster; resists passive probes.
    Concealed,
}

impl AuraStance {
    pub fn key(self) -> &'static str {
        match self {
            AuraStance::Unleashed => "unleashed",
            AuraStance::Restrained => "restrained",
            AuraStance::Concealed => "concealed",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AuraStance::Unleashed => "Unleashed",
            AuraStance::Restrained => "Restrained (Peaceful)",
            AuraStance::Concealed => "Concealed (Incognito)",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            AuraStance::Unleashed => "Projects full Weiya pressure, weaker hostiles hesitate or flee on sight.",
            AuraStance::Restrained => "Politely leashes your pressure, peaceful coexistence without intimidating creatures.",
            AuraStance::Concealed => "Hides your cultivation behind a mortal veil, resists passive probes & intimidation.",
        }
    }

    pub fn cycle_next(self) -> Self {
        match self {
            AuraStance::Unleashed => AuraStance::Restrained,
            AuraStance::Restrained => AuraStance::Concealed,
            AuraStance::Concealed => AuraStance::Unleashed,
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s {
            "unleashed" => Some(AuraStance::Unleashed),
            "restrained" | "peaceful" => Some(AuraStance::Restrained),
            "concealed" | "incognito" => Some(AuraStance::Concealed),
            _ => None,
        }
    }
}

/// Phase 7 (`E3`): Multi-tile occupancy footprint anchored at top-left [`GridPos`]
/// (e.g. `width: 2, height: 2` for giant Yao-King Herald Bosses).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiTileFootprint {
    pub width: u8,
    pub height: u8,
}

impl MultiTileFootprint {
    pub const TWO_BY_TWO: Self = Self { width: 2, height: 2 };

    pub fn covers(self, anchor: GridPos, tile: GridPos) -> bool {
        let w = self.width.max(1) as i32;
        let h = self.height.max(1) as i32;
        tile.x >= anchor.x && tile.x < anchor.x + w && tile.y >= anchor.y && tile.y < anchor.y + h
    }

    pub fn chebyshev_to(self, anchor: GridPos, other: GridPos) -> i32 {
        let w = self.width.max(1) as i32;
        let h = self.height.max(1) as i32;
        let cx = other.x.clamp(anchor.x, anchor.x + w - 1);
        let cy = other.y.clamp(anchor.y, anchor.y + h - 1);
        (other.x - cx).abs().max((other.y - cy).abs())
    }

    pub fn for_each_tile(self, anchor: GridPos, mut f: impl FnMut(GridPos)) {
        let w = self.width.max(1) as i32;
        let h = self.height.max(1) as i32;
        for dy in 0..h {
            for dx in 0..w {
                f(GridPos::new(anchor.x + dx, anchor.y + dy));
            }
        }
    }
}

/// Marker linking a physical seated NPC inside the Grand Velvet Auction Hall
/// to their live `AuctionBidder` record in `CommerceState.auction`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuctionGuest {
    pub bidder_id: crate::commerce::BidderId,
    #[serde(default)]
    pub drinks_plied: u8,
}

/// Marker identifying one of the 4 handcrafted Signature Companions.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignatureCompanionMark(pub crate::main_saga::SignatureCompanionId);

/// Marker placed on a cultivator's dormant original body during voluntary Duoshe possession.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OriginalVessel {
    pub soul_owner_sid: u64,
}

/// Persistent construct tier, core charge, and overclock state for Mohist combat puppets.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConstructPuppet {
    pub base_tier: u8,
    pub tier: u8,
    pub core_charge: u8,
    pub overclock_turns: u8,
    pub craft_bonus: u8,
    pub item_id: String,
}

impl Default for ConstructPuppet {
    fn default() -> Self {
        Self {
            base_tier: 1,
            tier: 1,
            core_charge: 100,
            overclock_turns: 0,
            craft_bonus: 0,
            item_id: "bronze_puppet_core".to_string(),
        }
    }
}

/// Persistent bloodline awakening stage, XP, and bond bonuses for tamed Spirit Beasts & Wildlife.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TamedBeast {
    pub bloodline_stage: u8,
    pub bloodline_xp: u32,
    pub bond_bonus: u8,
    pub affinity: String,
}

impl Default for TamedBeast {
    fn default() -> Self {
        Self {
            bloodline_stage: 0,
            bloodline_xp: 0,
            bond_bonus: 0,
            affinity: "Spirit-Wild".to_string(),
        }
    }
}
