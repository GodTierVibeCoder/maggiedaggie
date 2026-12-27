use super::ModManifest;
use bevy_ecs::prelude::Resource;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;


/// Every biome palette must contain exactly this many colors.
pub const PALETTE_SIZE: usize = 32;
/// The base-game mod; always loaded first.
pub const CORE_MOD: &str = "core";

// ---------------------------------------------------------------------------
// Primitive value types
// ---------------------------------------------------------------------------

/// An sRGB color parsed from a `"#RRGGBB"` string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct Rgb8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl TryFrom<String> for Rgb8 {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        let hex = s
            .strip_prefix('#')
            .ok_or_else(|| format!("color `{s}` must start with `#` (expected `#RRGGBB`)"))?;
        if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("color `{s}` is not a valid `#RRGGBB` hex color"));
        }
        let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).expect("validated hex");
        Ok(Self { r: channel(0), g: channel(2), b: channel(4) })
    }
}

/// Index into the active biome's 32-color palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
#[serde(try_from = "u8")]
pub struct PaletteIndex(pub u8);

impl TryFrom<u8> for PaletteIndex {
    type Error = String;

    fn try_from(v: u8) -> Result<Self, String> {
        if (v as usize) < PALETTE_SIZE {
            Ok(Self(v))
        } else {
            Err(format!("palette index {v} is out of range (must be 0-{})", PALETTE_SIZE - 1))
        }
    }
}

/// Inclusive integer range written as `[min, max]` in TOML.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(try_from = "[i32; 2]", into = "[i32; 2]")]
pub struct IntRange {
    pub min: i32,
    pub max: i32,
}

impl From<IntRange> for [i32; 2] {
    fn from(r: IntRange) -> Self {
        [r.min, r.max]
    }
}

impl TryFrom<[i32; 2]> for IntRange {
    type Error = String;

    fn try_from([min, max]: [i32; 2]) -> Result<Self, String> {
        if min > max {
            Err(format!("range [{min}, {max}] has min greater than max"))
        } else {
            Ok(Self { min, max })
        }
    }
}

// ---------------------------------------------------------------------------
// Definitions
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiKind {
    /// No autonomous behaviour (e.g. bodies driven by `DirectPlayerControl`).
    #[default]
    None,
    /// Chases and attacks visible creatures of other factions; wanders otherwise.
    Hostile,
    /// Lives its life near home and never starts a fight; turns hostile if attacked.
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TacticalArchetype {
    #[default]
    Standard,
    Skirmisher,
    Ambusher,
    PackFlanker,
    ArrayCaster,
    ShieldBearer,
    SelfPreserver,
    Berserker,
    Looter,
}

impl TacticalArchetype {
    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Skirmisher => "Skirmisher",
            Self::Ambusher => "Ambusher",
            Self::PackFlanker => "Pack Flanker",
            Self::ArrayCaster => "Array Caster",
            Self::ShieldBearer => "Shield-Bearer",
            Self::SelfPreserver => "Self-Preserver",
            Self::Berserker => "Berserker",
            Self::Looter => "Looter",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreatureDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub glyph: char,
    pub palette_index: PaletteIndex,
    /// Optional sprite key; renderers fall back to `glyph` when absent or missing.
    #[serde(default)]
    pub sprite: Option<String>,
    pub max_hp: i32,
    /// Energy gained per tick; 100 = one action per tick.
    pub speed: i32,
    /// Natural (unarmed) attack damage; replaced by a wielded weapon's damage.
    pub damage: IntRange,
    /// Chance to hit, in percent.
    pub accuracy: u32,
    pub sight_radius: i32,
    pub faction: String,
    #[serde(default)]
    pub ai: AiKind,
    #[serde(default)]
    pub tactic: TacticalArchetype,
    /// Body plan id (`[[body_plan]]`). Creatures without one can't equip items.
    #[serde(default)]
    pub body: Option<String>,
    /// Name pool for individual names (`[[name_pool]]`); unnamed creatures use `name`.
    #[serde(default)]
    pub name_pool: Option<String>,
    /// Natural armor; subtracted from incoming damage.
    #[serde(default)]
    pub armor: i32,
    /// Maximum total weight carried (inventory + equipment). 0 = can't carry.
    #[serde(default)]
    pub carry_capacity: f32,
    /// Items spawned equipped on matching body parts.
    #[serde(default)]
    pub equipment: Vec<StartingItem>,
    /// Items spawned in the inventory.
    #[serde(default)]
    pub inventory: Vec<StartingItem>,
    /// Cultivation realm id (`[[realm]]`); defaults to the lowest realm.
    #[serde(default)]
    pub realm: Option<String>,
    /// Cultivation method id (`[[cultivation_method]]`) the creature starts with.
    #[serde(default)]
    pub method: Option<String>,
    /// Technique ids (`[[technique]]`) the creature starts knowing.
    #[serde(default)]
    pub techniques: Vec<String>,
    /// Cultivation progress granted to whoever kills it.
    #[serde(default = "default_insight")]
    pub insight: u32,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Age range for people (creatures with a `name_pool`); defaults to 16-60.
    #[serde(default)]
    pub age: Option<IntRange>,
    #[serde(skip)]
    pub source: String,
}

fn default_insight() -> u32 {
    2
}

/// One step of the cultivation ladder. Realms are ordered by `order` (lowest = start).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RealmDef {
    pub id: String,
    pub name: String,
    pub order: u32,
    /// Mortal or immortal ladder.
    #[serde(default)]
    pub tier: Tier,
    #[serde(default)]
    pub description: String,
    /// Stage names within the realm (e.g. Early/Middle/Late/Peak or 1st-9th Layer).
    #[serde(default = "single_stage")]
    pub stages: Vec<String>,
    pub max_qi: i32,
    /// Qi gathered per turn of meditation.
    pub qi_per_meditation: i32,
    /// Progress gained per turn of meditation once qi is full.
    pub progress_per_meditation: u32,
    /// Progress needed to finish each stage. Finishing a stage advances to the next one;
    /// finishing the last stage lets you attempt a breakthrough to the next realm.
    pub progress_per_stage: u32,
    /// Bonus granted per stage above the first.
    #[serde(default)]
    pub stage_bonus: StatModifiers,
    /// Base breakthrough success chance (percent) when leaving this realm.
    pub breakthrough_chance: u32,
    /// Chance (percent) that a failed breakthrough causes a deviation mutation.
    #[serde(default)]
    pub deviation_chance: u32,
    /// Mutation ids a failed breakthrough from this realm can cause.
    #[serde(default)]
    pub deviation_mutations: Vec<String>,
    /// Total stat bonuses of this realm relative to a mortal body.
    #[serde(default)]
    pub bonuses: StatModifiers,
    /// HP restored per turn of meditation.
    #[serde(default = "default_meditation_hp_regen")]
    pub meditation_hp_regen: i32,
    /// Spiritual sense: events within this many cells are perceived even when unseen.
    #[serde(default)]
    pub sense_radius: i32,
    /// Natural lifespan in years at this realm.
    #[serde(default = "default_lifespan")]
    pub lifespan: u32,
    /// Heavenly tribulation waves triggered upon surviving breakthrough *into* the next realm.
    #[serde(default)]
    pub tribulation_waves: u8,
    #[serde(skip)]
    pub source: String,
}

fn default_lifespan() -> u32 {
    75
}

fn default_meditation_hp_regen() -> i32 {
    1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Element {
    Wood,
    Fire,
    Earth,
    Metal,
    Water,
}

impl Element {
    pub fn label(self) -> &'static str {
        match self {
            Self::Wood => "wood",
            Self::Fire => "fire",
            Self::Earth => "earth",
            Self::Metal => "metal",
            Self::Water => "water",
        }
    }

    /// Five-Phase generating cycle: Wood -> Fire -> Earth -> Metal -> Water -> Wood.
    pub fn generates(self) -> Element {
        match self {
            Self::Wood => Self::Fire,
            Self::Fire => Self::Earth,
            Self::Earth => Self::Metal,
            Self::Metal => Self::Water,
            Self::Water => Self::Wood,
        }
    }

    /// Five-Phase overcoming cycle: Wood -> Earth -> Water -> Fire -> Metal -> Wood.
    pub fn overcomes(self) -> Element {
        match self {
            Self::Wood => Self::Earth,
            Self::Earth => Self::Water,
            Self::Water => Self::Fire,
            Self::Fire => Self::Metal,
            Self::Metal => Self::Wood,
        }
    }
}

/// A cultivation manual's method: how fast you progress and how far it can take you.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CultivationMethodDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub element: Element,
    /// Extra qi gathered per meditation turn.
    #[serde(default)]
    pub qi_bonus: i32,
    /// Progress multiplier in percent (100 = normal).
    #[serde(default = "hundred")]
    pub progress_percent: u32,
    /// Added to breakthrough success chance (may be negative).
    #[serde(default)]
    pub breakthrough_bonus: i32,
    /// Highest realm this method can reach.
    pub max_realm: String,
    #[serde(skip)]
    pub source: String,
}

fn hundred() -> u32 {
    100
}

/// Which ladder a cultivation realm belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    #[default]
    Mortal,
    Immortal,
}

fn single_stage() -> Vec<String> {
    vec![String::new()]
}

impl RealmDef {
    /// Display name of a stage: "Qi Condensation (3rd Layer)", or just the realm name for
    /// single-stage realms.
    pub fn stage_label(&self, stage: u8) -> String {
        match self.stages.get(stage as usize).filter(|s| !s.is_empty()) {
            Some(s) if self.stages.len() > 1 => format!("{} ({s})", self.name),
            _ => self.name.clone(),
        }
    }

    pub fn last_stage(&self) -> u8 {
        self.stages.len().saturating_sub(1) as u8
    }
}

/// How exalted an item is (Mortal, Spirit, Earth, Heaven, Immortal, Divine).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GradeDef {
    pub id: String,
    pub name: String,
    pub order: u32,
    /// Stat multiplier in percent (100 = mortal baseline).
    pub stat_percent: u32,
    #[serde(default = "default_sub_grades")]
    pub sub_grades: Vec<String>,
    /// Extra stat percent per sub-grade step.
    #[serde(default = "default_sub_grade_step")]
    pub sub_grade_step: u32,
    /// Cultivation realm needed to wield the item at full power (half power below it).
    #[serde(default)]
    pub wield_realm: Option<String>,
    /// Upper-realm percentage resonance scaling applied to wielder innate attack/defense.
    #[serde(default)]
    pub resonance_pct: u32,
    /// Name color slot in the active palette.
    pub palette_index: PaletteIndex,
    #[serde(skip)]
    pub source: String,
}

fn default_sub_grades() -> Vec<String> {
    ["Low", "Middle", "High", "Peak"].iter().map(|s| s.to_string()).collect()
}

fn default_sub_grade_step() -> u32 {
    5
}

/// How well a particular item was made (Crude ... Legendary).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QualityDef {
    pub id: String,
    pub name: String,
    pub order: u32,
    /// Stat multiplier in percent (100 = standard).
    pub stat_percent: u32,
    /// Max-durability multiplier in percent.
    #[serde(default = "hundred")]
    pub durability_percent: u32,
    /// Relative chance when loot quality is rolled.
    pub spawn_weight: u32,
    /// The quality of items created without a roll (starting gear, scripted spawns).
    #[serde(default)]
    pub standard: bool,
    /// Whether the quality name prefixes the item name ("Fine rusted jian").
    #[serde(default = "yes")]
    pub show_in_name: bool,
    pub palette_index: PaletteIndex,
    #[serde(skip)]
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TechniqueEffect {
    /// Melee blow against an adjacent creature.
    Strike,
    /// Projectile of qi that hits the first creature along a line.
    Bolt,
    /// Restore your own HP.
    Heal,
    /// Qinggong: leap to a visible, empty cell within range.
    Leap,
}

/// Specialized technique evolution unlocked at Dao mastery (tier 4).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TechniqueEvolutionDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub power_bonus_pct: i32,
    #[serde(default)]
    pub qi_discount: i32,
    #[serde(default)]
    pub range_bonus: i32,
    #[serde(default)]
    pub accuracy_bonus: i32,
    /// Optional special tag: `"burn"`, `"freeze"`, `"pierce_armor"`, `"cleanse"`, `"knockback"`.
    #[serde(default)]
    pub special: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TechniqueDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub effect: TechniqueEffect,
    pub qi_cost: i32,
    #[serde(default)]
    pub damage: Option<IntRange>,
    #[serde(default)]
    pub heal: i32,
    /// Range in cells for `bolt` and `leap`.
    #[serde(default = "one")]
    pub range: i32,
    #[serde(default)]
    pub accuracy_bonus: i32,
    /// Lowest realm that can use it (default: any).
    #[serde(default)]
    pub min_realm: Option<String>,
    #[serde(default)]
    pub element: Option<Element>,
    /// Dao domain this technique deepens and draws power from.
    #[serde(default)]
    pub dao: Option<String>,
    /// Name displayed once the technique reaches Dao mastery (tier 4).
    #[serde(default)]
    pub evolved_name: Option<String>,
    /// Branching specialized evolutions offered at Dao mastery.
    #[serde(default)]
    pub evolutions: Vec<TechniqueEvolutionDef>,
    /// Body part id of the meridian it flows through: blocked = costlier, damaged = unusable.
    #[serde(default)]
    pub meridian: Option<String>,
    #[serde(skip)]
    pub source: String,
}

fn one() -> i32 {
    1
}

/// An item a creature may spawn with.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartingItem {
    pub item: String,
    /// Percent chance to spawn with it (default 100).
    #[serde(default = "always")]
    pub chance: u32,
}

fn always() -> u32 {
    100
}

/// One part of a body. `kind` is free-form (`hand`, `head`, `tentacle`, ...); items whose
/// `equip` matches a part's kind can be equipped on it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyPartDef {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// Internal parts (meridians, dantian) hold no equipment and aren't shown as slots.
    #[serde(default)]
    pub internal: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyPlanDef {
    pub id: String,
    pub name: String,
    pub parts: Vec<BodyPartDef>,
    #[serde(skip)]
    pub source: String,
}

/// Pattern-based name generator. Patterns contain `{part}` placeholders filled with a random
/// entry from `parts[part]`; `{part^}` capitalises the entry's first letter.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamePoolDef {
    pub id: String,
    /// Picked uniformly; repeat a pattern to make it more common.
    pub patterns: Vec<String>,
    pub parts: BTreeMap<String, Vec<String>>,
    #[serde(skip)]
    pub source: String,
}

/// Placeholder names (`part` and whether it is capitalised) in a pattern, or an error message.
pub fn pattern_placeholders(pattern: &str) -> Result<Vec<(String, bool)>, String> {
    let mut out = Vec::new();
    let mut rest = pattern;
    while let Some(open) = rest.find(['{', '}']) {
        if rest.as_bytes()[open] == b'}' {
            return Err(format!("pattern `{pattern}` has an unmatched `}}`"));
        }
        let after = &rest[open + 1..];
        let close = after.find('}').ok_or_else(|| format!("pattern `{pattern}` has an unclosed `{{`"))?;
        let key = &after[..close];
        let (name, cap) = match key.strip_suffix('^') {
            Some(k) => (k, true),
            None => (key, false),
        };
        if name.is_empty() || name.contains('{') {
            return Err(format!("pattern `{pattern}` has an empty or nested placeholder"));
        }
        out.push((name.to_string(), cap));
        rest = &after[close + 1..];
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemCategory {
    Weapon,
    Armor,
    Tool,
    Food,
    Pill,
    LiquidContainer,
    Material,
    Trinket,
    Manual,
}

impl ItemCategory {
    pub const ALL: [ItemCategory; 9] = [
        Self::Weapon,
        Self::Armor,
        Self::Tool,
        Self::Food,
        Self::Pill,
        Self::LiquidContainer,
        Self::Material,
        Self::Trinket,
        Self::Manual,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Weapon => "weapon",
            Self::Armor => "armor",
            Self::Tool => "tool",
            Self::Food => "food",
            Self::Pill => "pill",
            Self::LiquidContainer => "liquid container",
            Self::Material => "material",
            Self::Trinket => "trinket",
            Self::Manual => "manual",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub category: ItemCategory,
    pub glyph: char,
    pub palette_index: PaletteIndex,
    #[serde(default)]
    pub sprite: Option<String>,
    pub weight: f32,
    pub value: u32,
    pub material: String,
    /// Attack damage when equipped (makes the item a weapon).
    #[serde(default)]
    pub damage: Option<IntRange>,
    /// Body-part kind this item is equipped on (`hand`, `head`, `body`, `feet`, ...).
    #[serde(default)]
    pub equip: Option<String>,
    /// Number of hands required when equipped in `"hand"` (default 1; 2 for halberds/greatswords).
    #[serde(default = "default_one_u8")]
    pub hands_required: u8,
    /// Armor granted while equipped.
    #[serde(default)]
    pub armor: i32,
    /// What happens when the item is used (eaten, applied, ...).
    #[serde(default)]
    pub on_use: Option<UseEffect>,
    /// Number of uses of a contained liquid (e.g. drams in a water gourd).
    #[serde(default)]
    pub charges: Option<u32>,
    /// Damage when thrown; items without it do 0-1.
    #[serde(default)]
    pub thrown_damage: Option<IntRange>,
    /// Maximum throwing distance in cells.
    #[serde(default = "default_throw_range")]
    pub throw_range: i32,
    /// Liquid contained (must reference a material with `liquid = true`).
    #[serde(default)]
    pub liquid: Option<String>,
    /// Studying this item adopts the given cultivation method (manuals).
    #[serde(default)]
    pub teaches_method: Option<String>,
    /// Studying this item teaches the given technique (scrolls).
    #[serde(default)]
    pub teaches_technique: Option<String>,
    /// Item grade id (`[[grade]]`); defaults to the lowest grade.
    #[serde(default)]
    pub grade: Option<String>,
    /// Base max durability; items without it never wear out.
    #[serde(default)]
    pub durability: Option<u32>,
    /// Extra carry weight capacity while carried or equipped (storage pouches/rings).
    #[serde(default)]
    pub carry_bonus: f32,
    /// Sub-container role (`"storage_ring"`, `"herb_satchel"`, `"pill_gourd"`, `"beast_bag"`, `"sword_box"`).
    #[serde(default)]
    pub container_kind: Option<String>,
    /// Weight multiplier applied to items stored inside this container (`0.0` = weightless spatial ring).
    #[serde(default)]
    pub container_weight_mult: Option<f32>,
    /// Pill toxicity added when swallowed (too much toxicity dulls pills).
    #[serde(default)]
    pub pill_toxicity: u32,
    /// Alchemy cauldron/furnace or special flame bonus to crafted output quality.
    #[serde(default)]
    pub furnace_bonus: i32,
    /// Bonus weapon damage / armor granted when socketed into gear.
    #[serde(default)]
    pub socket_bonus_damage: i32,
    #[serde(default)]
    pub socket_bonus_armor: i32,
    /// Deploys a `[[formation]]` on the actor's tile when used.
    #[serde(default)]
    pub deploys_formation: Option<String>,
    /// Plants a `SpiritCrop` that harvests into the named herb item id.
    #[serde(default)]
    pub plants_herb: Option<String>,
    /// Can be thrown/used to tame weakened wild beasts into loyal companions.
    #[serde(default)]
    pub tames_beast: bool,
    /// Spawns an allied puppet construct (`[[creature]]`) adjacent to the user.
    #[serde(default)]
    pub deploys_puppet: Option<String>,
    /// Single-use talisman firing the named `[[technique]]` for 0 qi.
    #[serde(default)]
    pub talisman_technique: Option<String>,
    /// Enshrines an ancestral/master spirit tablet on the floor when used.
    #[serde(default)]
    pub enshrines_tablet: bool,
    /// Harvested organ / core / bloodline / nascent soul specimen grafted when used.
    #[serde(default)]
    pub grafts_organ: bool,
    /// Weapon school (`jian`, `dao`, `spear`, `halberd`, `fist`, `staff`, `fan`, `zither`, `needle`).
    #[serde(default)]
    pub weapon_family: Option<String>,
    /// Gear set identifier for 2-piece / 4-piece bonuses.
    #[serde(default)]
    pub set_id: Option<String>,
    /// Marks named boss / celestial unique relics.
    #[serde(default)]
    pub unique_relic: bool,
    /// Extra upper-realm resonance percentage added on top of grade resonance.
    #[serde(default)]
    pub resonance_bonus: i32,
    #[serde(default)]
    pub hp_pct: i32,
    #[serde(default)]
    pub qi_pct: i32,
    #[serde(default)]
    pub speed_bonus: i32,
    #[serde(default)]
    pub accuracy_bonus: i32,
    #[serde(default)]
    pub crit_chance: i32,
    #[serde(default)]
    pub lifesteal_pct: i32,
    #[serde(default)]
    pub qi_on_hit: i32,
    #[serde(default)]
    pub armor_rend_pct: i32,
    #[serde(default)]
    pub tribulation_ward: i32,
    #[serde(default)]
    pub passive_id: Option<String>,
    /// Extra resonance percentage granted when this gem/core is socketed into gear.
    #[serde(default)]
    pub socket_resonance_pct: i32,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(skip)]
    pub source: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialDef {
    pub id: String,
    pub name: String,
    pub density: f32,
    #[serde(default)]
    pub flammable: bool,
    #[serde(default)]
    pub liquid: bool,
    pub palette_index: PaletteIndex,
    /// Effect of drinking this material (liquids only).
    #[serde(default)]
    pub drink: Option<DrinkEffect>,
    /// Five-element affinity of buildings/furniture made from this material.
    #[serde(default)]
    pub element: Option<Element>,
    /// Relative structural hardness (100 = baseline; 40 = fragile bamboo, 260 = star-iron).
    #[serde(default = "hundred_i32")]
    pub hardness: i32,
    /// Bonus Feng Shui aura when used in walls/furniture.
    #[serde(default)]
    pub feng_shui_bonus: i32,
    /// Sprite recolor ramp index (`mat_ramp_<n>`) for V4 crafted gear and furniture.
    #[serde(default)]
    pub mat_ramp: Option<u8>,
    #[serde(skip)]
    pub source: String,
}

fn hundred_i32() -> i32 {
    100
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FurnitureCategory {
    Workstation,
    Bed,
    Storage,
    Bath,
    Decor,
    Door,
    Trapdoor,
}

/// Interactive architectural/interior furniture & workstation (`[[furniture]]` in `furniture.toml`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FurnitureDef {
    pub id: String,
    pub name: String,
    pub category: FurnitureCategory,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub station_tag: Option<String>,
    #[serde(default)]
    pub default_material: String,
    #[serde(default)]
    pub blocks_movement: bool,
    #[serde(default)]
    pub blocks_sight_when_closed: bool,
    #[serde(default)]
    pub comfort: i32,
    #[serde(default)]
    pub feng_shui_score: i32,
    #[serde(default)]
    pub element: Option<Element>,
    #[serde(default)]
    pub storage_slots: u8,
    #[serde(default)]
    pub comprehension_bonus: i32,
    #[serde(default)]
    pub social_tea_bonus: i32,
    #[serde(default = "hundred_i32")]
    pub base_hp: i32,
    #[serde(default = "default_furniture_value")]
    pub value_copper: u64,
    pub sprite: String,
    #[serde(skip)]
    pub source: String,
}

fn default_furniture_value() -> u64 {
    25
}

fn default_one_u8() -> u8 {
    1
}

fn default_throw_range() -> i32 {
    6
}

/// Effect of using an item directly (food, salves, ...).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UseEffect {
    /// Shown in menus and messages: "eat", "apply", ...
    pub verb: String,
    /// HP restored (negative hurts).
    #[serde(default)]
    pub heal: i32,
    /// Whether the item is used up (default true).
    #[serde(default = "yes")]
    pub consumed: bool,
    /// Qi restored.
    #[serde(default)]
    pub qi: i32,
    /// Added to the user's next breakthrough chance (percent points).
    #[serde(default)]
    pub breakthrough_bonus: i32,
    /// Durability restored to every equipped item.
    #[serde(default)]
    pub repair: u32,
    /// Steps of meridian healing (damaged -> blocked -> open), worst meridian first.
    #[serde(default)]
    pub mend_meridians: u32,
    /// Steps of external limb healing (damaged -> open), worst injured limb first.
    #[serde(default)]
    pub mend_limb: u32,
    /// If set (`"arm"` or `"legs"`), grafts a prosthetic onto a severed limb of that kind.
    #[serde(default)]
    pub prosthetic_kind: Option<String>,
    /// If true and user is Core Formation+, regrows 1 severed limb/meridian/prosthetic organically.
    #[serde(default)]
    pub regrow_limb: bool,
    /// Body cultivation experience gained.
    #[serde(default)]
    pub body_exp: u32,
    /// Soul cultivation experience gained.
    #[serde(default)]
    pub soul_exp: u32,
    /// Points cleared from accumulated heart demons.
    #[serde(default)]
    pub clear_heart_demon: u32,
    /// If true, clears active qi mishap, removes 25 pill toxicity, and purges 1 harmful deviation mutation.
    #[serde(default)]
    pub cure_deviation: bool,
    #[serde(default)]
    pub message: Option<String>,
}

/// Effect of drinking one charge of a liquid.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrinkEffect {
    #[serde(default)]
    pub heal: i32,
    #[serde(default)]
    pub message: Option<String>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MutationKind {
    Physical,
    Mental,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatModifiers {
    #[serde(default)]
    pub max_hp: i32,
    #[serde(default)]
    pub attack: i32,
    #[serde(default)]
    pub defense: i32,
    #[serde(default)]
    pub speed: i32,
    #[serde(default)]
    pub accuracy: i32,
    #[serde(default)]
    pub sight_radius: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MutationDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub kind: MutationKind,
    /// Guaranteed UI fallback text (HUD / inspect badge).
    pub badge: String,
    /// Optional sprite modifier key (overlay / tint / sub-sprite).
    #[serde(default)]
    pub sprite_tag: Option<String>,
    /// True if this mutation is a harmful qi-deviation flaw that can be purged by detox pills or acupuncture.
    #[serde(default)]
    pub harmful: bool,
    /// Optional mutation id this trait can be refined/transmuted into at high meridian control.
    #[serde(default)]
    pub refines_into: Option<String>,
    /// Percentage modifier applied to maximum qi pool (e.g. -15 for qi leak, +15 for radiant halo).
    #[serde(default)]
    pub qi_pct_bonus: i32,
    #[serde(default)]
    pub modifiers: StatModifiers,
    /// Body parts the mutation grows (e.g. a third arm and hand â†’ an extra equipment slot).
    #[serde(default)]
    pub adds_parts: Vec<BodyPartDef>,
    #[serde(skip)]
    pub source: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnEntry {
    pub creature: String,
    pub weight: u32,
    /// Only spawns on this floor index or deeper (0 = first floor).
    #[serde(default)]
    pub min_depth: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LootEntry {
    pub item: String,
    pub weight: u32,
    /// Only appears on this floor index or deeper (0 = first floor).
    #[serde(default)]
    pub min_depth: u32,
}

/// Semantic palette slots used for terrain and UI.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BiomeRoles {
    pub floor: PaletteIndex,
    pub floor_alt: PaletteIndex,
    pub wall: PaletteIndex,
    /// Explored-but-not-currently-visible floor (fog of war stays inside the palette).
    pub floor_remembered: PaletteIndex,
    /// Explored-but-not-currently-visible wall.
    pub wall_remembered: PaletteIndex,
    pub stairs_down: PaletteIndex,
    pub ui_background: PaletteIndex,
    pub ui_panel: PaletteIndex,
    pub ui_text: PaletteIndex,
    pub ui_text_dim: PaletteIndex,
    pub ui_highlight: PaletteIndex,
    pub ui_danger: PaletteIndex,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapParams {
    pub width: i32,
    pub height: i32,
    pub max_rooms: u32,
    pub room_min_size: i32,
    pub room_max_size: i32,
    #[serde(default)]
    pub style: MapStyle,
}

/// Map generator used by a biome.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MapStyle {
    /// Rooms joined by corridors (secret realms).
    #[default]
    RoomsAndCorridors,
    /// Open ground with walled houses (settlements); `max_rooms` is the number of houses.
    Village,
    /// Central bazaar plaza with open-front market stalls along an east-west avenue and shopfronts.
    Market,
    /// Symmetric Daoist sect / palace courtyard with discipline halls and central assembly plaza.
    Sect,
}

/// What a biome is for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BiomeKind {
    /// A secret realm: floors of monsters, loot and a guardian.
    #[default]
    Realm,
    /// A surface settlement where runs begin; its stairs lead down into a realm.
    Settlement,
}

/// Lines people say, chosen by speaker and by how they feel about the listener.
/// Placeholders: `{player}`, `{name}` (speaker), `{realm}`, `{village}`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueDef {
    pub id: String,
    /// Required speaker mood (absent = any mood).
    #[serde(default)]
    pub mood: Option<Mood>,
    /// What the lines are about: `chat` (Talk), `realm` (Ask about), `insulted`, `recruit_yes`,
    /// `recruit_no`.
    #[serde(default = "default_topic")]
    pub topic: String,
    /// Creature ids that may say these lines (empty = anyone).
    #[serde(default)]
    pub speakers: Vec<String>,
    pub lines: Vec<String>,
    #[serde(skip)]
    pub source: String,
}

fn default_topic() -> String {
    "chat".to_string()
}

/// Topics a `[[dialogue]]` entry can cover.
pub const DIALOGUE_TOPICS: [&str; 20] = [
    "chat",
    "realm",
    "insulted",
    "recruit_yes",
    "recruit_no",
    "spar",
    "train",
    "threaten_yield",
    "threaten_defy",
    "oath_yes",
    "oath_no",
    "dismiss",
    "court",
    "confess_yes",
    "confess_no",
    "marry",
    "yandere_subtle",
    "yandere_unmasked",
    "oath_blood",
    "impart_dao",
];

/// A personality trait (`[[personality_trait]]`). People get two, rolled at birth.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TraitDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_weight")]
    pub weight: u32,
    /// Added to the opinion gained from a friendly chat.
    #[serde(default)]
    pub chat_bonus: i32,
    /// Lowers the opinion they need before agreeing to travel with you.
    #[serde(default)]
    pub recruit_bonus: i32,
    /// Percent of the normal opinion loss from an insult.
    #[serde(default = "hundred")]
    pub insult_percent: u32,
    /// Percent of the normal opinion gain from any gift.
    #[serde(default = "hundred")]
    pub gift_percent: u32,
    /// Gift categories they love (double) or dislike (no gain).
    #[serde(default)]
    pub likes: Vec<ItemCategory>,
    #[serde(default)]
    pub dislikes: Vec<ItemCategory>,
    /// Turns hostile once opinion of someone sinks this low (from insults); 0 = never.
    #[serde(default)]
    pub anger_threshold: i32,
    /// Trait ids that can't be rolled together with this one.
    #[serde(default)]
    pub excludes: Vec<String>,
    /// Outer social mask shown before `KNOW_INNER_HEART` is pierced.
    #[serde(default)]
    pub mask_as: Option<String>,
    /// Concealment score (0..=100) masking true traits and obsession.
    #[serde(default)]
    pub concealment: u8,
    /// Inclination (0..=100) toward hidden romantic obsession.
    #[serde(default)]
    pub obsession_tendency: u8,
    /// Strongly respects sworn Heart-Demon Oaths.
    #[serde(default)]
    pub oath_honorable: bool,
    /// Attuned to literal-wording loopholes in vows.
    #[serde(default)]
    pub oath_loophole_savvy: bool,
    #[serde(skip)]
    pub source: String,
}

/// A spirit root (`[[spirit_root]]`): the talent for cultivation a person is born with.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpiritRootDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub elements: Vec<Element>,
    #[serde(default)]
    pub mutated: bool,
    /// Percent of normal meditation progress (0 = cannot cultivate at all).
    pub progress_percent: u32,
    #[serde(default = "default_weight")]
    pub weight: u32,
    #[serde(skip)]
    pub source: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhysiqueKind {
    #[default]
    Physique,
    Bloodline,
}

/// An innate physique or ancestral bloodline (`[[physique]]`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhysiqueDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub kind: PhysiqueKind,
    #[serde(default)]
    pub element: Option<Element>,
    #[serde(default)]
    pub modifiers: StatModifiers,
    #[serde(default)]
    pub lifespan_bonus: u32,
    #[serde(default = "hundred")]
    pub qi_percent: u32,
    #[serde(default = "hundred")]
    pub heart_demon_percent: u32,
    #[serde(default)]
    pub heritable: bool,
    pub badge: String,
    #[serde(default)]
    pub sprite_tag: Option<String>,
    #[serde(default = "default_weight")]
    pub weight: u32,
    #[serde(skip)]
    pub source: String,
}

/// A comprehensible Dao domain (`[[dao]]`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DaoDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub element: Option<Element>,
    #[serde(skip)]
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CraftDiscipline {
    Alchemy,
    Forging,
    Talisman,
    Puppetry,
    Carpentry,
    Masonry,
    Tailoring,
    Cooking,
}

impl CraftDiscipline {
    pub fn label(self) -> &'static str {
        match self {
            Self::Alchemy => "Alchemy",
            Self::Forging => "Forging",
            Self::Talisman => "Talismans",
            Self::Puppetry => "Puppetry",
            Self::Carpentry => "Carpentry",
            Self::Masonry => "Masonry",
            Self::Tailoring => "Tailoring",
            Self::Cooking => "Cooking",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecipeInput {
    pub item: String,
    #[serde(default = "one_u32")]
    pub count: u32,
}

fn one_u32() -> u32 {
    1
}

/// Crafting formula (`[[recipe]]`) for alchemy pills, forged relics, furniture, materials, talismans, or puppets.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecipeDef {
    pub id: String,
    pub name: String,
    pub discipline: CraftDiscipline,
    #[serde(default)]
    pub description: String,
    pub inputs: Vec<RecipeInput>,
    pub output: String,
    #[serde(default)]
    pub station: Option<String>,
    #[serde(default)]
    pub min_realm: Option<String>,
    #[serde(default)]
    pub special_flame: Option<String>,
    /// When `output = "furniture_kit"`, specifies which `[[furniture]]` id to assemble.
    #[serde(default)]
    pub furniture_output: Option<String>,
    /// Propagates the first typed raw/refined input's `ItemMaterial` onto the crafted output.
    #[serde(default)]
    pub inherit_material: bool,
    #[serde(default)]
    pub output_count: Option<u32>,
    #[serde(skip)]
    pub source: String,
}

/// Weapon/armor inscription (`[[enchantment]]`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnchantmentDef {
    pub id: String,
    pub name: String,
    pub prefix: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub bonus_damage: i32,
    #[serde(default)]
    pub bonus_armor: i32,
    #[serde(default)]
    pub element: Option<Element>,
    #[serde(default)]
    pub resonance_pct: i32,
    #[serde(default)]
    pub hp_pct: i32,
    #[serde(default)]
    pub qi_pct: i32,
    #[serde(default)]
    pub speed_bonus: i32,
    #[serde(default)]
    pub accuracy_bonus: i32,
    #[serde(default)]
    pub crit_chance: i32,
    #[serde(default)]
    pub lifesteal_pct: i32,
    #[serde(default)]
    pub qi_on_hit: i32,
    #[serde(default)]
    pub armor_rend_pct: i32,
    #[serde(default)]
    pub tribulation_ward: i32,
    #[serde(default)]
    pub weiya_pierce: bool,
    #[serde(default)]
    pub passive_id: Option<String>,
    pub catalyst: String,
    #[serde(skip)]
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FormationKind {
    SpiritGathering,
    DefensiveWard,
    LightningTrap,
    TeleportBeacon,
    LightningRod,
    SealingCage,
    SealingArray,
    IllusionVeil,
}

/// Deployable map formation / array (`[[formation]]`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormationDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub kind: FormationKind,
    #[serde(default)]
    pub element: Option<Element>,
    #[serde(default = "two_i32")]
    pub radius: i32,
    #[serde(default = "four_i32")]
    pub power: i32,
    pub palette_index: PaletteIndex,
    #[serde(skip)]
    pub source: String,
}

fn two_i32() -> i32 {
    2
}

fn four_i32() -> i32 {
    4
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FactionGoal {
    #[default]
    RighteousOrder,
    Dominate,
    WealthAndTrade,
    SecludedDao,
    Plunder,
}

/// A named Jianghu faction (`[[faction]]`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FactionDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub goal: FactionGoal,
    #[serde(default = "default_faction_stat")]
    pub initial_power: i32,
    #[serde(default = "default_faction_stat")]
    pub initial_wealth: i32,
    #[serde(default)]
    pub rivals: Vec<String>,
    #[serde(default)]
    pub allies: Vec<String>,
    #[serde(skip)]
    pub source: String,
}

fn default_faction_stat() -> i32 {
    50
}

/// A habitable realm / plane (`[[world]]`) with its own qi density and time flow.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tier: Tier,
    /// How many mortal-plane days pass per local day in this world (`>= 1`).
    #[serde(default = "one_u32")]
    pub time_ratio: u32,
    /// Qi gathering / meditation progress multiplier in percent (`100` = mortal baseline).
    #[serde(default = "hundred_u32")]
    pub qi_density_percent: u32,
    pub max_realm: String,
    #[serde(default)]
    pub biomes: Vec<String>,
    #[serde(default)]
    pub factions: Vec<String>,
    #[serde(skip)]
    pub source: String,
}

fn hundred_u32() -> u32 {
    100
}

/// An official post in the Heavenly Court bureaucracy (`[[office]]`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfficeDef {
    pub id: String,
    pub name: String,
    pub ministry: String,
    pub rank: u8,
    pub min_realm: String,
    #[serde(default)]
    pub merit_required: i32,
    #[serde(default)]
    pub stipend_stones: i32,
    #[serde(default)]
    pub authority: String,
    #[serde(skip)]
    pub source: String,
}

/// How the speaker feels about the listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mood {
    Warm,
    Neutral,
    Cold,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BiomeDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub palette: Vec<Rgb8>,
    #[serde(default = "default_weight")]
    pub spawn_weight: u32,
    pub creatures_per_room: IntRange,
    pub items_per_room: IntRange,
    #[serde(default)]
    pub spawns: Vec<SpawnEntry>,
    #[serde(default)]
    pub loot: Vec<LootEntry>,
    pub roles: BiomeRoles,
    pub map: MapParams,
    /// Name pool used to name each generated zone of this biome.
    #[serde(default)]
    pub place_name_pool: Option<String>,
    /// Floors in a secret realm of this biome (the guardian waits on the last).
    #[serde(default = "default_floors")]
    pub floors: u8,
    /// Extra maximum creatures per room for each floor of depth.
    #[serde(default = "default_depth_extra")]
    pub depth_extra_creatures: i32,
    /// Creature spawned in the last room of the last floor; killing it conquers the realm.
    #[serde(default)]
    pub guardian: Option<String>,
    #[serde(default)]
    pub kind: BiomeKind,
    /// Settlements: realm biomes whose entrance lies here (one is picked per world, weighted by
    /// the realm's `spawn_weight`).
    #[serde(default)]
    pub leads_to: Vec<String>,
    #[serde(skip)]
    pub source: String,
}

fn default_weight() -> u32 {
    1
}

fn default_floors() -> u8 {
    3
}

fn default_depth_extra() -> i32 {
    1
}

impl BiomeDef {
    /// Resolve a palette slot to a color. Validation guarantees 32 entries.
    pub fn color(&self, index: PaletteIndex) -> Rgb8 {
        self.palette[index.0 as usize % self.palette.len().max(1)]
    }
}

/// The on-disk shape of any `.toml` file inside a mod folder.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModFile {
    #[serde(default)]
    pub item: Vec<ItemDef>,
    #[serde(default)]
    pub creature: Vec<CreatureDef>,
    #[serde(default)]
    pub mutation: Vec<MutationDef>,
    #[serde(default)]
    pub material: Vec<MaterialDef>,
    #[serde(default)]
    pub biome: Vec<BiomeDef>,
    #[serde(default)]
    pub body_plan: Vec<BodyPlanDef>,
    #[serde(default)]
    pub name_pool: Vec<NamePoolDef>,
    #[serde(default)]
    pub palette: Vec<PaletteDef>,
    #[serde(default)]
    pub realm: Vec<RealmDef>,
    #[serde(default)]
    pub cultivation_method: Vec<CultivationMethodDef>,
    #[serde(default)]
    pub technique: Vec<TechniqueDef>,
    #[serde(default)]
    pub grade: Vec<GradeDef>,
    #[serde(default)]
    pub quality: Vec<QualityDef>,
    /// Default auto-collect rules (a single table; later mods replace earlier ones).
    #[serde(default)]
    pub auto_collect: Option<AutoCollectRules>,
    /// Global tuning numbers (a single table; later mods replace earlier ones).
    #[serde(default)]
    pub rules: Option<GameRules>,
    /// Portrait palette and color ramps (a single table; later mods replace earlier ones).
    #[serde(default)]
    pub portrait_style: Option<PortraitStyleDef>,
    #[serde(default)]
    pub portrait_part: Vec<PortraitPartDef>,
    #[serde(default)]
    pub dialogue: Vec<DialogueDef>,
    #[serde(default)]
    pub personality_trait: Vec<TraitDef>,
    #[serde(default)]
    pub spirit_root: Vec<SpiritRootDef>,
    #[serde(default)]
    pub physique: Vec<PhysiqueDef>,
    #[serde(default)]
    pub dao: Vec<DaoDef>,
    #[serde(default)]
    pub recipe: Vec<RecipeDef>,
    #[serde(default)]
    pub enchantment: Vec<EnchantmentDef>,
    #[serde(default)]
    pub formation: Vec<FormationDef>,
    #[serde(default)]
    pub faction: Vec<FactionDef>,
    #[serde(default)]
    pub world: Vec<WorldDef>,
    #[serde(default)]
    pub office: Vec<OfficeDef>,
    #[serde(default)]
    pub site_anchor: Vec<SiteAnchorDef>,
    #[serde(default)]
    pub scenario: Vec<ScenarioDef>,
    #[serde(default)]
    pub furniture: Vec<FurnitureDef>,
}

/// Curated or asymmetric starting scenario (`[[scenario]]`) for Character Creation.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioDef {
    pub id: String,
    pub name: String,
    pub difficulty: String,
    #[serde(default)]
    pub difficulty_order: u8,
    pub description: String,
    #[serde(default = "default_human_species")]
    pub species: String,
    #[serde(default)]
    pub locked_species: bool,
    #[serde(default = "default_destiny_points")]
    pub destiny_points: i32,
    #[serde(default)]
    pub start_site_biome: String,
    #[serde(default)]
    pub start_in_wilds: bool,
    #[serde(default)]
    pub realm: Option<String>,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub techniques: Vec<String>,
    #[serde(default)]
    pub equipment: Vec<String>,
    #[serde(default)]
    pub items: Vec<String>,
    #[serde(default)]
    pub copper: u64,
    #[serde(default)]
    pub spirit_stones: u32,
    #[serde(default)]
    pub karma: i32,
    #[serde(default)]
    pub tutorial_default: bool,
    #[serde(default)]
    pub starting_companion: Option<String>,
    #[serde(default)]
    pub nemesis_grudge: i32,
    #[serde(default)]
    pub reputation: BTreeMap<String, i32>,
    #[serde(default)]
    pub start_world: Option<String>,
    #[serde(default)]
    pub court_office: Option<String>,
    #[serde(default)]
    pub spirit_root: Option<String>,
    #[serde(skip)]
    pub source: String,
}

fn default_human_species() -> String {
    "human".to_string()
}

fn default_destiny_points() -> i32 {
    crate::destiny::BASE_DESTINY_BUDGET
}

/// Constrained overworld landmark anchor (`[[site_anchor]]`) for deterministic procedural worldgen.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteAnchorDef {
    pub id: String,
    pub order: u16,
    pub name: String,
    pub kind: String,
    pub faction: String,
    pub biome_id: String,
    #[serde(default)]
    pub realm_biome: Option<String>,
    #[serde(default = "default_one_u8")]
    pub danger: u8,
    #[serde(default = "default_prosperity")]
    pub prosperity: i32,
    #[serde(default)]
    pub preferred_terrains: Vec<String>,
    #[serde(default)]
    pub min_dist_from_start: i32,
    #[serde(default = "default_max_anchor_dist")]
    pub max_dist_from_start: i32,
    #[serde(default)]
    pub min_dist_any: i32,
    #[serde(default)]
    pub connect_road: bool,
    #[serde(skip)]
    pub source: String,
}

fn default_prosperity() -> i32 {
    50
}

fn default_max_anchor_dist() -> i32 {
    60
}

/// Layer slots of a portrait, in drawing order (back to front).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PortraitSlot {
    Aura,
    HairBack,
    ShoulderProp,
    Body,
    Neck,
    RobeTrim,
    Ears,
    Face,
    FaceShade,
    AgeLines,
    Blush,
    Scar,
    Mark,
    Mouth,
    Nose,
    Sclera,
    Eyes,
    Lashes,
    Brows,
    Beard,
    HairCrown,
    HairFront,
    Headwear,
    FaceMask,
    /// Drawn on top when the person has the part's `mutation` (sprite modifier for deviations).
    Overlay,
}

impl PortraitSlot {
    /// All 24 generated portrait slots in painter's order (back to front).
    /// Overlays are added dynamically from mutations.
    pub const GENERATED: [PortraitSlot; 24] = [
        PortraitSlot::Aura,
        PortraitSlot::HairBack,
        PortraitSlot::ShoulderProp,
        PortraitSlot::Body,
        PortraitSlot::Neck,
        PortraitSlot::RobeTrim,
        PortraitSlot::Ears,
        PortraitSlot::Face,
        PortraitSlot::FaceShade,
        PortraitSlot::AgeLines,
        PortraitSlot::Blush,
        PortraitSlot::Scar,
        PortraitSlot::Mark,
        PortraitSlot::Mouth,
        PortraitSlot::Nose,
        PortraitSlot::Sclera,
        PortraitSlot::Eyes,
        PortraitSlot::Lashes,
        PortraitSlot::Brows,
        PortraitSlot::Beard,
        PortraitSlot::HairCrown,
        PortraitSlot::HairFront,
        PortraitSlot::Headwear,
        PortraitSlot::FaceMask,
    ];

    /// Studio tab index (`0..=4`) in the 5-tab Portrait Creator / Vanity Mirror.
    pub fn studio_tab(self) -> u8 {
        match self {
            Self::Ears | Self::Face | Self::FaceShade | Self::AgeLines | Self::Nose => 0,
            Self::Sclera | Self::Eyes | Self::Lashes | Self::Brows | Self::Mouth | Self::Blush => 1,
            Self::HairBack | Self::HairCrown | Self::HairFront | Self::Beard => 2,
            Self::Body | Self::Neck | Self::RobeTrim | Self::ShoulderProp | Self::Headwear | Self::FaceMask => 3,
            Self::Scar | Self::Mark | Self::Aura | Self::Overlay => 4,
        }
    }

    /// Whether players can apply `±6px` X/Y nudges and horizontal flip to this slot.
    pub fn can_transform(self) -> bool {
        matches!(
            self,
            Self::ShoulderProp
                | Self::Ears
                | Self::Blush
                | Self::Scar
                | Self::Mark
                | Self::Mouth
                | Self::Nose
                | Self::Eyes
                | Self::Brows
                | Self::Beard
                | Self::HairCrown
                | Self::HairFront
                | Self::Headwear
                | Self::FaceMask
        )
    }

    /// Stable snake_case identifier for UI & JSON serialization.
    pub fn id_str(self) -> &'static str {
        match self {
            Self::Aura => "aura",
            Self::HairBack => "hair_back",
            Self::ShoulderProp => "shoulder_prop",
            Self::Body => "body",
            Self::Neck => "neck",
            Self::RobeTrim => "robe_trim",
            Self::Ears => "ears",
            Self::Face => "face",
            Self::FaceShade => "face_shade",
            Self::AgeLines => "age_lines",
            Self::Blush => "blush",
            Self::Scar => "scar",
            Self::Mark => "mark",
            Self::Mouth => "mouth",
            Self::Nose => "nose",
            Self::Sclera => "sclera",
            Self::Eyes => "eyes",
            Self::Lashes => "lashes",
            Self::Brows => "brows",
            Self::Beard => "beard",
            Self::HairCrown => "hair_crown",
            Self::HairFront => "hair_front",
            Self::Headwear => "headwear",
            Self::FaceMask => "face_mask",
            Self::Overlay => "overlay",
        }
    }
}

/// Which sexes a portrait part suits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SexFilter {
    #[default]
    Any,
    Male,
    Female,
}

/// Portrait palette (32 or 64 colors) plus the shaded color ramps people are drawn with.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortraitStyleDef {
    pub palette: Vec<Rgb8>,
    /// Canvas width and height in pixels.
    #[serde(default = "default_portrait_size")]
    pub size: u32,
    pub outline: u8,
    pub eye_white: u8,
    pub lips: u8,
    /// `[base, shadow, highlight(, deep_shadow)]` palette slots.
    pub skin_tones: Vec<Vec<u8>>,
    pub hair_colors: Vec<Vec<u8>>,
    #[serde(default)]
    pub hair_secondary_colors: Vec<Vec<u8>>,
    /// Hair ramp used from `elder_age` on.
    pub elder_hair: Vec<u8>,
    pub elder_age: u32,
    pub eye_colors: Vec<u8>,
    /// `[base, shadow, accent(, deep_shadow)]` palette slots.
    pub cloth_colors: Vec<Vec<u8>>,
    #[serde(default)]
    pub trim_colors: Vec<Vec<u8>>,
    #[serde(default)]
    pub ornament_colors: Vec<Vec<u8>>,
    /// Number of leading `skin_tones` reserved for random human NPCs (`None` = all).
    #[serde(default)]
    pub human_skin_count: Option<usize>,
    #[serde(skip)]
    pub source: String,
}

fn default_portrait_size() -> u32 {
    32
}

/// One layer option for a portrait slot. `pixels` is a text grid placed at (`x`, `y`); `.` is
/// transparent, role letters are recolored per person, and `legend` maps extra characters to
/// fixed palette slots. External `.png` layers may also be referenced via `png`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortraitPartDef {
    pub id: String,
    #[serde(default)]
    pub label: Option<String>,
    pub slot: PortraitSlot,
    #[serde(default = "default_weight")]
    pub weight: u32,
    #[serde(default)]
    pub sex: SexFilter,
    #[serde(default)]
    pub min_age: u32,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default)]
    pub pixels: String,
    #[serde(default)]
    pub png: Option<String>,
    #[serde(skip)]
    pub png_pixels: Option<(u32, u32, Vec<Option<u8>>)>,
    #[serde(default)]
    pub legend: BTreeMap<char, u8>,
    /// Overlay parts: the mutation that shows this layer.
    #[serde(default)]
    pub mutation: Option<String>,
    #[serde(skip)]
    pub source: String,
}

/// Role letters usable in portrait part pixels (`E` = left iris, `e` = right iris, `G` = ornament highlight).
pub const PORTRAIT_ROLES: &str = "KSsHDRrhUFfLEWMCcAXTvVOoGe";

impl PortraitPartDef {
    /// Non-empty pixel rows (leading/trailing blank lines and indentation removed).
    pub fn rows(&self) -> Vec<&str> {
        self.pixels.lines().map(str::trim).filter(|l| !l.is_empty()).collect()
    }
}

/// Global tuning numbers that aren't tied to one definition.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct GameRules {
    /// Auto-explore refuses to start / stops below this HP percent.
    pub explore_low_hp_percent: i32,
    /// Chance (percent) an idle hostile waits instead of wandering.
    pub ai_idle_wait_percent: u32,
    /// Breakthrough success chance is clamped to this range (percent).
    pub breakthrough_min_chance: i32,
    pub breakthrough_max_chance: i32,
    /// A failed breakthrough deals max HP / this (never lethal).
    pub deviation_damage_divisor: i32,
    /// Stat percent gained per refinement level.
    pub refinement_percent: u32,
    /// Stat percent kept when wielding gear above your realm.
    pub underleveled_wield_percent: u32,
    /// Ticks for a fading memory (a slight, a favour) to be forgotten entirely.
    pub memory_fade_ticks: u64,
    /// Body-part kind of meridians and of the dantian.
    pub meridian_kind: String,
    pub dantian_kind: String,
    /// Share of a meridian's (or the dantian's) qi capacity kept when blocked / damaged.
    pub blocked_qi_percent: u32,
    pub damaged_qi_percent: u32,
    /// Chance per turn of meditation to force open one blocked meridian.
    pub meridian_clear_chance: u32,
    /// Chance a qi deviation injures a meridian.
    pub deviation_meridian_chance: u32,
    /// Qi cost (percent) of a technique whose meridian is blocked.
    pub blocked_technique_cost_percent: u32,
}

impl Default for GameRules {
    fn default() -> Self {
        Self {
            explore_low_hp_percent: 50,
            ai_idle_wait_percent: 50,
            breakthrough_min_chance: 5,
            breakthrough_max_chance: 95,
            deviation_damage_divisor: 4,
            refinement_percent: 10,
            underleveled_wield_percent: 50,
            memory_fade_ticks: 3000,
            meridian_kind: "meridian".to_string(),
            dantian_kind: "dantian".to_string(),
            blocked_qi_percent: 50,
            damaged_qi_percent: 20,
            meridian_clear_chance: 4,
            deviation_meridian_chance: 60,
            blocked_technique_cost_percent: 150,
        }
    }
}

fn default_true_ac() -> bool {
    true
}

/// Which items auto-explore picks up on its own.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, bevy_ecs::prelude::Resource)]
#[serde(deny_unknown_fields)]
pub struct AutoCollectRules {
    /// Item categories to collect.
    pub categories: Vec<ItemCategory>,
    /// Skip items worth less than this per unit of weight (weightless items always pass).
    #[serde(default)]
    pub min_value_per_weight: f32,
    /// Skip items below this quality (by quality `order`).
    #[serde(default)]
    pub min_quality: Option<String>,
    /// Liquid containers are only collected if they hold one of these liquids (empty = any).
    #[serde(default)]
    pub liquids: Vec<String>,
    /// Automatically tuck newly picked-up items into owned specialty pouches / storage rings.
    #[serde(default)]
    pub auto_bag_on_pickup: bool,
    /// Always grab procedural `[CURIO]` items regardless of quality/value filters.
    #[serde(default = "default_true_ac")]
    pub always_collect_curios: bool,
}

impl Default for AutoCollectRules {
    fn default() -> Self {
        Self {
            categories: ItemCategory::ALL.to_vec(),
            min_value_per_weight: 0.0,
            min_quality: None,
            liquids: Vec::new(),
            auto_bag_on_pickup: false,
            always_collect_curios: true,
        }
    }
}

/// A standalone 32-color palette. The `reference` palette defines what each slot "means"
/// for sprites: sprite pixels are snapped to the nearest reference color, and that slot is
/// drawn with the active biome's color for the same slot.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaletteDef {
    pub id: String,
    pub colors: Vec<Rgb8>,
    #[serde(skip)]
    pub source: String,
}

/// Id of the palette sprites are authored against.
pub const REFERENCE_PALETTE: &str = "reference";

// ---------------------------------------------------------------------------
// Registry
// ---------------------------------------------------------------------------

/// All loaded definitions, keyed by id. `BTreeMap` keeps iteration deterministic.
#[derive(Debug, Clone, Default)]
pub struct ContentRegistryInner {
    pub items: BTreeMap<String, ItemDef>,
    pub creatures: BTreeMap<String, CreatureDef>,
    pub mutations: BTreeMap<String, MutationDef>,
    pub materials: BTreeMap<String, MaterialDef>,
    pub biomes: BTreeMap<String, BiomeDef>,
    pub body_plans: BTreeMap<String, BodyPlanDef>,
    pub name_pools: BTreeMap<String, NamePoolDef>,
    pub palettes: BTreeMap<String, PaletteDef>,
    pub realms: BTreeMap<String, RealmDef>,
    pub methods: BTreeMap<String, CultivationMethodDef>,
    pub techniques: BTreeMap<String, TechniqueDef>,
    pub grades: BTreeMap<String, GradeDef>,
    pub qualities: BTreeMap<String, QualityDef>,
    pub auto_collect: Option<AutoCollectRules>,
    pub rules: GameRules,
    /// Mods in the order they were loaded.
    pub loaded_mods: Vec<String>,
    /// Metadata manifests (`mod.toml` or synthesized defaults) in load order.
    pub manifests: Vec<ModManifest>,
    /// Human-readable notes about definitions replaced by later mods.
    pub overrides: Vec<String>,
    /// File that supplied `rules`, if any did.
    pub rules_source: Option<String>,
    pub portrait_style: Option<PortraitStyleDef>,
    pub portrait_parts: BTreeMap<String, PortraitPartDef>,
    pub dialogue: BTreeMap<String, DialogueDef>,
    pub traits: BTreeMap<String, TraitDef>,
    pub spirit_roots: BTreeMap<String, SpiritRootDef>,
    pub physiques: BTreeMap<String, PhysiqueDef>,
    pub daos: BTreeMap<String, DaoDef>,
    pub recipes: BTreeMap<String, RecipeDef>,
    pub enchantments: BTreeMap<String, EnchantmentDef>,
    pub formations: BTreeMap<String, FormationDef>,
    pub factions: BTreeMap<String, FactionDef>,
    pub worlds: BTreeMap<String, WorldDef>,
    pub offices: BTreeMap<String, OfficeDef>,
    pub site_anchors: BTreeMap<String, SiteAnchorDef>,
    pub scenarios: BTreeMap<String, ScenarioDef>,
    pub furniture: BTreeMap<String, FurnitureDef>,
}

/// Shared copy-on-write handle to loaded content so cloning across systems/worlds is O(1).
#[derive(Resource, Debug, Clone, Default)]
pub struct ContentRegistry(std::sync::Arc<ContentRegistryInner>);

impl std::ops::Deref for ContentRegistry {
    type Target = ContentRegistryInner;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for ContentRegistry {
    fn deref_mut(&mut self) -> &mut Self::Target {
        std::sync::Arc::make_mut(&mut self.0)
    }
}
