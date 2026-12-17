//! Data-driven content definitions and the mod loader.
//!
//! Every `*.toml` file inside `mods/<mod_name>/` is parsed into a [`ModFile`], which may
//! contain any mix of `[[item]]`, `[[creature]]`, `[[mutation]]`, `[[material]]` and
//! `[[biome]]` tables. The `core` mod always loads first; other mods load alphabetically
//! and override earlier definitions that share an `id`.
//!
//! Errors are collected (not short-circuited) and reported together with the offending
//! file so modders can fix everything in one pass.

use bevy_ecs::prelude::Resource;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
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
    #[serde(skip)]
    pub source: String,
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
    #[serde(default)]
    pub modifiers: StatModifiers,
    /// Body parts the mutation grows (e.g. a third arm and hand → an extra equipment slot).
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
}

impl CraftDiscipline {
    pub fn label(self) -> &'static str {
        match self {
            Self::Alchemy => "Alchemy",
            Self::Forging => "Forging",
            Self::Talisman => "Talismans",
            Self::Puppetry => "Puppetry",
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

/// Crafting formula (`[[recipe]]`) for alchemy pills, forged relics, talismans, or puppets.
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
    pub bonus_damage: i32,
    #[serde(default)]
    pub bonus_armor: i32,
    #[serde(default)]
    pub element: Option<Element>,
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
}

/// Layer slots of a portrait, in drawing order (back to front).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PortraitSlot {
    Body,
    HairBack,
    Face,
    Eyes,
    Brows,
    Nose,
    Mouth,
    Beard,
    Mark,
    HairFront,
    Headwear,
    /// Drawn on top when the person has the part's `mutation` (sprite modifier for deviations).
    Overlay,
}

impl PortraitSlot {
    /// Slots every portrait picks a part for, in drawing order (overlays are added from mutations).
    pub const GENERATED: [PortraitSlot; 11] = [
        PortraitSlot::Body,
        PortraitSlot::HairBack,
        PortraitSlot::Face,
        PortraitSlot::Eyes,
        PortraitSlot::Brows,
        PortraitSlot::Nose,
        PortraitSlot::Mouth,
        PortraitSlot::Beard,
        PortraitSlot::Mark,
        PortraitSlot::HairFront,
        PortraitSlot::Headwear,
    ];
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

/// Portrait palette (32 colors) plus the color ramps people are drawn with. Part pixels use
/// role letters that are replaced per person: `K` outline, `S`/`s`/`H` skin base/shadow/highlight,
/// `R`/`r`/`h` hair, `E` iris, `W` eye white, `M` lips, `C`/`c`/`A` clothing base/shadow/accent.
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
    /// [base, shadow, highlight] palette slots.
    pub skin_tones: Vec<[u8; 3]>,
    pub hair_colors: Vec<[u8; 3]>,
    /// Hair ramp used from `elder_age` on.
    pub elder_hair: [u8; 3],
    pub elder_age: u32,
    pub eye_colors: Vec<u8>,
    /// [base, shadow, accent] palette slots.
    pub cloth_colors: Vec<[u8; 3]>,
    #[serde(skip)]
    pub source: String,
}

fn default_portrait_size() -> u32 {
    32
}

/// One layer option for a portrait slot. `pixels` is a text grid placed at (`x`, `y`); `.` is
/// transparent, role letters are recolored per person, and `legend` maps extra characters to
/// fixed palette slots. An empty grid is a valid "nothing here" option (e.g. no beard).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortraitPartDef {
    pub id: String,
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
    pub legend: BTreeMap<char, u8>,
    /// Overlay parts: the mutation that shows this layer.
    #[serde(default)]
    pub mutation: Option<String>,
    #[serde(skip)]
    pub source: String,
}

/// Role letters usable in portrait part pixels.
pub const PORTRAIT_ROLES: &str = "KSsHRrhEWMCcA";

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
}

impl Default for AutoCollectRules {
    fn default() -> Self {
        Self { categories: ItemCategory::ALL.to_vec(), min_value_per_weight: 0.0, min_quality: None, liquids: Vec::new() }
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

/// A single problem found while loading content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentError {
    /// File (or virtual source) the problem originates from.
    pub origin: String,
    pub message: String,
}

impl ContentError {
    fn new(origin: impl Into<String>, message: impl Into<String>) -> Self {
        Self { origin: origin.into(), message: message.into() }
    }
}

impl fmt::Display for ContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.origin, self.message)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModManifest {
    pub id: String,
    pub name: String,
    #[serde(default = "default_mod_version")]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub load_after: Vec<String>,
}

fn default_mod_version() -> String {
    "0.1.0".to_string()
}

/// Summary produced when loading mods with quarantine / validation reporting.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModValidationReport {
    pub loaded_mods: Vec<ModManifest>,
    pub overrides: Vec<String>,
    pub quarantined_mods: Vec<String>,
    pub errors: Vec<ContentError>,
}

/// All discovered mod folders, resolved in topological dependency order.
struct DiscoveredMods {
    ordered: Vec<(ModManifest, std::path::PathBuf)>,
    quarantined: Vec<String>,
    errors: Vec<ContentError>,
}

fn discover_and_order_mods(root: &Path) -> Result<DiscoveredMods, ContentError> {
    let entries = std::fs::read_dir(root)
        .map_err(|e| ContentError::new(root.display().to_string(), format!("cannot read mods directory: {e}")))?;
    let mut mod_dirs: Vec<_> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect();
    mod_dirs.sort_by(|(a, _), (b, _)| (a != CORE_MOD, a).cmp(&(b != CORE_MOD, b)));

    let has_core = mod_dirs.iter().any(|(name, _)| name == CORE_MOD);
    let mut errors = Vec::new();
    let mut quarantined = Vec::new();
    if !has_core {
        errors.push(ContentError::new(
            root.display().to_string(),
            format!("the `{CORE_MOD}` mod folder is missing"),
        ));
    }

    let mut manifests_by_id: BTreeMap<String, (ModManifest, std::path::PathBuf, String)> = BTreeMap::new();
    for (folder, dir) in mod_dirs {
        let mpath = dir.join("mod.toml");
        let origin = format!("mods/{folder}/mod.toml");
        let manifest = if mpath.is_file() {
            match std::fs::read_to_string(&mpath) {
                Ok(text) => match toml::from_str::<ModManifest>(&text) {
                    Ok(m) if !is_valid_id(&m.id) => {
                        errors.push(ContentError::new(&origin, format!("mod id `{}` is invalid: use lowercase letters, digits and `_` only", m.id)));
                        quarantined.push(folder);
                        continue;
                    }
                    Ok(m) => m,
                    Err(e) => {
                        errors.push(ContentError::new(&origin, e.to_string().trim_end()));
                        quarantined.push(folder);
                        continue;
                    }
                },
                Err(e) => {
                    errors.push(ContentError::new(&origin, format!("cannot read mod.toml: {e}")));
                    quarantined.push(folder);
                    continue;
                }
            }
        } else {
            ModManifest {
                id: folder.clone(),
                name: folder.clone(),
                version: "0.1.0".to_string(),
                author: String::new(),
                description: String::new(),
                dependencies: if folder != CORE_MOD && has_core {
                    vec![CORE_MOD.to_string()]
                } else {
                    Vec::new()
                },
                load_after: Vec::new(),
            }
        };

        if let Some((_, _, first_origin)) = manifests_by_id.get(&manifest.id) {
            errors.push(ContentError::new(
                &origin,
                format!("duplicate mod id `{}` (already defined at {first_origin})", manifest.id),
            ));
            quarantined.push(manifest.id);
            continue;
        }
        manifests_by_id.insert(manifest.id.clone(), (manifest, dir, origin));
    }

    // Validate hard dependencies and drop mods with missing deps from the candidate graph.
    let all_ids: BTreeSet<String> = manifests_by_id.keys().cloned().collect();
    let mut valid_ids: BTreeSet<String> = BTreeSet::new();
    for (id, (m, _, origin)) in &manifests_by_id {
        let mut missing = Vec::new();
        for dep in &m.dependencies {
            if dep == id || !all_ids.contains(dep) {
                missing.push(dep.clone());
            }
        }
        if missing.is_empty() {
            valid_ids.insert(id.clone());
        } else {
            for dep in missing {
                errors.push(ContentError::new(origin, format!("mod `{id}` requires missing dependency `{dep}`")));
            }
            quarantined.push(id.clone());
        }
    }

    // Topological sort (Kahn): `core` first when ready, then alphabetical; edges from dependencies + present `load_after`.
    let mut in_deg: BTreeMap<String, usize> = BTreeMap::new();
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for id in &valid_ids {
        in_deg.insert(id.clone(), 0);
        edges.insert(id.clone(), BTreeSet::new());
    }
    for id in &valid_ids {
        let (m, _, _) = &manifests_by_id[id];
        let mut preds = BTreeSet::new();
        for dep in m.dependencies.iter().chain(&m.load_after) {
            if dep != id && valid_ids.contains(dep) {
                preds.insert(dep.clone());
            }
        }
        for p in preds {
            if edges.get_mut(&p).expect("valid").insert(id.clone()) {
                *in_deg.get_mut(id).expect("valid") += 1;
            }
        }
    }

    let mut ready: BTreeSet<(bool, String)> = in_deg
        .iter()
        .filter(|&(_, &deg)| deg == 0)
        .map(|(id, _)| (id != CORE_MOD, id.clone()))
        .collect();
    let mut ordered = Vec::new();
    let mut placed: BTreeSet<String> = BTreeSet::new();

    while let Some((_, id)) = ready.pop_first() {
        placed.insert(id.clone());
        let (m, path, _) = &manifests_by_id[&id];
        ordered.push((m.clone(), path.clone()));
        for succ in &edges[&id] {
            let deg = in_deg.get_mut(succ).expect("valid");
            *deg -= 1;
            if *deg == 0 {
                ready.insert((succ != CORE_MOD, succ.clone()));
            }
        }
    }

    let cyclic: Vec<String> = valid_ids.difference(&placed).cloned().collect();
    if !cyclic.is_empty() {
        errors.push(ContentError::new(
            root.display().to_string(),
            format!("dependency cycle involving mod(s): {}", cyclic.join(", ")),
        ));
        quarantined.extend(cyclic);
    }

    Ok(DiscoveredMods { ordered, quarantined, errors })
}

/// Every problem found while loading content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentErrors(pub Vec<ContentError>);

impl fmt::Display for ContentErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "failed to load mod content ({} problem(s)):", self.0.len())?;
        for e in &self.0 {
            writeln!(f, "  - {e}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ContentErrors {}

trait ContentDef {
    const KIND: &'static str;
    fn id(&self) -> &str;
    fn source(&self) -> &str;
    fn set_source(&mut self, source: &str);
}

macro_rules! impl_content_def {
    ($ty:ty, $kind:literal) => {
        impl ContentDef for $ty {
            const KIND: &'static str = $kind;
            fn id(&self) -> &str {
                &self.id
            }
            fn source(&self) -> &str {
                &self.source
            }
            fn set_source(&mut self, source: &str) {
                self.source = source.to_string();
            }
        }
    };
}

impl_content_def!(ItemDef, "item");
impl_content_def!(CreatureDef, "creature");
impl_content_def!(MutationDef, "mutation");
impl_content_def!(MaterialDef, "material");
impl_content_def!(BiomeDef, "biome");
impl_content_def!(BodyPlanDef, "body plan");
impl_content_def!(NamePoolDef, "name pool");
impl_content_def!(PaletteDef, "palette");
impl_content_def!(RealmDef, "realm");
impl_content_def!(CultivationMethodDef, "cultivation method");
impl_content_def!(TechniqueDef, "technique");
impl_content_def!(GradeDef, "grade");
impl_content_def!(QualityDef, "quality");
impl_content_def!(PortraitPartDef, "portrait part");
impl_content_def!(DialogueDef, "dialogue");
impl_content_def!(TraitDef, "personality trait");
impl_content_def!(SpiritRootDef, "spirit root");
impl_content_def!(PhysiqueDef, "physique");
impl_content_def!(DaoDef, "dao");
impl_content_def!(RecipeDef, "recipe");
impl_content_def!(EnchantmentDef, "enchantment");
impl_content_def!(FormationDef, "formation");
impl_content_def!(FactionDef, "faction");
impl_content_def!(WorldDef, "world");
impl_content_def!(OfficeDef, "office");

impl ContentRegistry {
    /// Realms from lowest to highest `order`.
    pub fn realm_ladder(&self) -> Vec<&RealmDef> {
        let mut ladder: Vec<&RealmDef> = self.realms.values().collect();
        ladder.sort_by_key(|r| (r.order, r.id.clone()));
        ladder
    }

    /// The starting (lowest) realm, if any realms are defined.
    pub fn lowest_realm(&self) -> Option<&RealmDef> {
        self.realm_ladder().into_iter().next()
    }

    /// The realm directly above `id`.
    pub fn next_realm(&self, id: &str) -> Option<&RealmDef> {
        let order = self.realms.get(id)?.order;
        self.realm_ladder().into_iter().find(|r| r.order > order)
    }

    /// An item's grade: its own, else the lowest-order grade.
    pub fn grade_of(&self, item: &ItemDef) -> Option<&GradeDef> {
        item.grade.as_ref().and_then(|g| self.grades.get(g)).or_else(|| self.grades.values().min_by_key(|g| g.order))
    }

    /// Quality used for items created without a roll.
    pub fn standard_quality(&self) -> Option<&QualityDef> {
        self.qualities.values().find(|q| q.standard).or_else(|| self.qualities.values().min_by_key(|q| q.order))
    }
}

/// Incrementally loads mod sources, then validates cross-references in [`finish`](Self::finish).
#[derive(Debug, Default)]
pub struct ContentLoader {
    registry: ContentRegistry,
    errors: Vec<ContentError>,
}

impl ContentLoader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse one TOML document. `origin` is used in error messages (usually a file path).
    pub fn add_source(&mut self, origin: &str, text: &str) {
        match toml::from_str::<ModFile>(text) {
            Ok(file) => self.merge(origin, file),
            Err(e) => self.errors.push(ContentError::new(origin, e.to_string().trim_end())),
        }
    }

    /// Load every mod folder under `root` (`core` first, then dependency-resolved order).
    pub fn add_mods_dir(&mut self, root: &Path) {
        let discovered = match discover_and_order_mods(root) {
            Ok(d) => d,
            Err(e) => {
                self.errors.push(e);
                return;
            }
        };
        self.errors.extend(discovered.errors);
        for (manifest, dir) in discovered.ordered {
            self.load_single_mod_dir(&manifest, &dir);
        }
    }

    fn load_single_mod_dir(&mut self, manifest: &ModManifest, dir: &Path) {
        let mut files: Vec<_> = match std::fs::read_dir(dir) {
            Ok(entries) => entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && p.extension().is_some_and(|ext| ext == "toml")
                        && p.file_name().is_none_or(|n| n != "mod.toml")
                })
                .collect(),
            Err(e) => {
                self.errors.push(ContentError::new(
                    dir.display().to_string(),
                    format!("cannot read mod folder: {e}"),
                ));
                return;
            }
        };
        files.sort();
        for file in files {
            let origin = format!("mods/{}/{}", manifest.id, file.file_name().unwrap_or_default().to_string_lossy());
            match std::fs::read_to_string(&file) {
                Ok(text) => self.add_source(&origin, &text),
                Err(e) => self.errors.push(ContentError::new(origin, format!("cannot read file: {e}"))),
            }
        }
        self.registry.loaded_mods.push(manifest.id.clone());
        self.registry.manifests.push(manifest.clone());
    }

    fn merge(&mut self, origin: &str, file: ModFile) {
        let reg: &mut ContentRegistryInner = &mut self.registry;
        insert_defs(&mut reg.items, file.item, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.creatures, file.creature, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.mutations, file.mutation, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.materials, file.material, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.biomes, file.biome, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.body_plans, file.body_plan, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.name_pools, file.name_pool, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.palettes, file.palette, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.realms, file.realm, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.methods, file.cultivation_method, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.techniques, file.technique, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.grades, file.grade, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.qualities, file.quality, origin, &mut reg.overrides, &mut self.errors);
        if let Some(rules) = file.auto_collect {
            if reg.auto_collect.is_some() {
                reg.overrides.push(format!("auto_collect rules overridden by {origin}"));
            }
            reg.auto_collect = Some(rules);
        }
        if let Some(rules) = file.rules {
            if reg.rules_source.is_some() {
                reg.overrides.push(format!("rules overridden by {origin}"));
            }
            reg.rules = rules;
            reg.rules_source = Some(origin.to_string());
        }
        if let Some(mut style) = file.portrait_style {
            if reg.portrait_style.is_some() {
                reg.overrides.push(format!("portrait_style overridden by {origin}"));
            }
            style.source = origin.to_string();
            reg.portrait_style = Some(style);
        }
        insert_defs(&mut reg.portrait_parts, file.portrait_part, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.dialogue, file.dialogue, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.traits, file.personality_trait, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.spirit_roots, file.spirit_root, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.physiques, file.physique, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.daos, file.dao, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.recipes, file.recipe, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.enchantments, file.enchantment, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.formations, file.formation, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.factions, file.faction, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.worlds, file.world, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.offices, file.office, origin, &mut reg.overrides, &mut self.errors);
    }

    /// Validate cross-references and invariants, returning the registry or every problem found.
    pub fn finish(mut self) -> Result<ContentRegistry, ContentErrors> {
        self.errors.extend(validate(&self.registry));
        if self.errors.is_empty() { Ok(self.registry) } else { Err(ContentErrors(self.errors)) }
    }
}

/// Convenience: load and validate every mod under `root`.
pub fn load_mods_dir(root: &Path) -> Result<ContentRegistry, ContentErrors> {
    let mut loader = ContentLoader::new();
    loader.add_mods_dir(root);
    loader.finish()
}

/// Load mods with quarantine recovery: if optional user mods contain broken TOML or invalid
/// references, keep `core` + valid mods loaded and return every error inside [`ModValidationReport`].
pub fn load_mods_dir_resilient(root: &Path) -> Result<(ContentRegistry, ModValidationReport), ContentErrors> {
    if let Ok(reg) = load_mods_dir(root) {
        let report = ModValidationReport {
            loaded_mods: reg.manifests.clone(),
            overrides: reg.overrides.clone(),
            quarantined_mods: Vec::new(),
            errors: Vec::new(),
        };
        return Ok((reg, report));
    }

    let discovered = discover_and_order_mods(root).map_err(|e| ContentErrors(vec![e]))?;
    let Some(core_idx) = discovered.ordered.iter().position(|(m, _)| m.id == CORE_MOD) else {
        return Err(ContentErrors(discovered.errors));
    };

    let load_subset = |mods: &[(ModManifest, std::path::PathBuf)]| -> Result<ContentRegistry, ContentErrors> {
        let mut loader = ContentLoader::new();
        for (m, p) in mods {
            loader.load_single_mod_dir(m, p);
        }
        loader.finish()
    };

    let mut accepted = vec![discovered.ordered[core_idx].clone()];
    let mut accepted_ids: BTreeSet<String> = BTreeSet::from([CORE_MOD.to_string()]);
    let mut current_reg = load_subset(&accepted)?;

    let mut report = ModValidationReport {
        quarantined_mods: discovered.quarantined,
        errors: discovered.errors,
        ..Default::default()
    };

    for (manifest, path) in discovered.ordered {
        if manifest.id == CORE_MOD {
            continue;
        }
        if let Some(missing) = manifest.dependencies.iter().find(|d| !accepted_ids.contains(*d)) {
            report.quarantined_mods.push(manifest.id.clone());
            report.errors.push(ContentError::new(
                format!("mods/{}/mod.toml", manifest.id),
                format!("skipped `{}` because dependency `{missing}` failed to load", manifest.id),
            ));
            continue;
        }
        let mut candidate = accepted.clone();
        candidate.push((manifest.clone(), path.clone()));
        match load_subset(&candidate) {
            Ok(next_reg) => {
                accepted.push((manifest.clone(), path));
                accepted_ids.insert(manifest.id);
                current_reg = next_reg;
            }
            Err(ContentErrors(errs)) => {
                report.quarantined_mods.push(manifest.id);
                report.errors.extend(errs);
            }
        }
    }

    report.loaded_mods = current_reg.manifests.clone();
    report.overrides = current_reg.overrides.clone();
    Ok((current_reg, report))
}

/// Convenience: load and validate in-memory sources `(origin, toml_text)`, e.g. for tests.
pub fn load_sources(sources: &[(&str, &str)]) -> Result<ContentRegistry, ContentErrors> {
    let mut loader = ContentLoader::new();
    for (origin, text) in sources {
        loader.add_source(origin, text);
    }
    loader.finish()
}

fn insert_defs<T: ContentDef>(
    map: &mut BTreeMap<String, T>,
    defs: Vec<T>,
    origin: &str,
    overrides: &mut Vec<String>,
    errors: &mut Vec<ContentError>,
) {
    let mut seen = BTreeSet::new();
    for mut def in defs {
        def.set_source(origin);
        let id = def.id().to_string();
        if !is_valid_id(&id) {
            errors.push(ContentError::new(
                origin,
                format!("{} id `{id}` is invalid: use lowercase letters, digits and `_` only", T::KIND),
            ));
            continue;
        }
        if !seen.insert(id.clone()) {
            errors.push(ContentError::new(origin, format!("{} `{id}` is defined twice in this file", T::KIND)));
            continue;
        }
        if let Some(previous) = map.insert(id.clone(), def) {
            overrides.push(format!("{} `{id}` from {} overridden by {origin}", T::KIND, previous.source()));
        }
    }
}

fn is_valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn validate(reg: &ContentRegistry) -> Vec<ContentError> {
    let mut errors = Vec::new();
    let mut err = |origin: &str, msg: String| errors.push(ContentError::new(origin, msg));

    for m in reg.materials.values() {
        if m.density <= 0.0 {
            err(&m.source, format!("material `{}` must have density > 0", m.id));
        }
        if m.drink.is_some() && !m.liquid {
            err(&m.source, format!("material `{}` has a `drink` effect but liquid = false", m.id));
        }
    }

    for c in reg.creatures.values() {
        let who = format!("creature `{}`", c.id);
        if c.max_hp <= 0 {
            err(&c.source, format!("{who} must have max_hp > 0"));
        }
        if c.speed <= 0 {
            err(&c.source, format!("{who} must have speed > 0"));
        }
        if c.accuracy > 100 {
            err(&c.source, format!("{who} has accuracy {} (must be 0-100)", c.accuracy));
        }
        if c.sight_radius < 0 {
            err(&c.source, format!("{who} must have sight_radius >= 0"));
        }
        if c.damage.min < 0 {
            err(&c.source, format!("{who} cannot have negative damage"));
        }
        if c.faction.trim().is_empty() {
            err(&c.source, format!("{who} must have a non-empty faction"));
        }
        if let Some(body) = &c.body
            && !reg.body_plans.contains_key(body)
        {
            err(&c.source, format!("{who} uses unknown body plan `{body}`"));
        }
        if let Some(pool) = &c.name_pool
            && !reg.name_pools.contains_key(pool)
        {
            err(&c.source, format!("{who} uses unknown name pool `{pool}`"));
        }
        if c.carry_capacity < 0.0 || !c.carry_capacity.is_finite() {
            err(&c.source, format!("{who} must have a finite, non-negative carry_capacity"));
        }
        for start in c.equipment.iter().chain(&c.inventory) {
            if !reg.items.contains_key(&start.item) {
                err(&c.source, format!("{who} starts with unknown item `{}`", start.item));
            }
        }
        for start in &c.equipment {
            if reg.items.get(&start.item).is_some_and(|i| i.equip.is_none()) {
                err(&c.source, format!("{who} lists `{}` under equipment, but that item has no `equip` slot", start.item));
            }
        }
    }

    for plan in reg.body_plans.values() {
        if plan.parts.is_empty() {
            err(&plan.source, format!("body plan `{}` must have at least one part", plan.id));
        }
        let mut ids = BTreeSet::new();
        for part in &plan.parts {
            if !ids.insert(part.id.as_str()) {
                err(&plan.source, format!("body plan `{}` repeats part id `{}`", plan.id, part.id));
            }
            if part.kind.trim().is_empty() {
                err(&plan.source, format!("body plan `{}` part `{}` needs a kind", plan.id, part.id));
            }
        }
    }

    for i in reg.items.values() {
        let what = format!("item `{}`", i.id);
        if !reg.materials.contains_key(&i.material) {
            err(&i.source, format!("{what} references unknown material `{}`", i.material));
        }
        if let Some(liquid) = &i.liquid {
            match reg.materials.get(liquid) {
                None => err(&i.source, format!("{what} references unknown liquid `{liquid}`")),
                Some(m) if !m.liquid => {
                    err(&i.source, format!("{what} uses `{liquid}` as a liquid, but that material has liquid = false"))
                }
                _ => {}
            }
        }
        if i.weight < 0.0 || !i.weight.is_finite() {
            err(&i.source, format!("{what} must have a finite, non-negative weight"));
        }
        if i.damage.is_some_and(|d| d.min < 0) {
            err(&i.source, format!("{what} cannot have negative damage"));
        }
        if i.equip.as_ref().is_some_and(|k| k.trim().is_empty()) {
            err(&i.source, format!("{what} has an empty `equip` slot"));
        }
        if (i.damage.is_some() || i.armor != 0) && i.equip.is_none() {
            err(&i.source, format!("{what} has damage/armor but no `equip` slot, so it can never be used"));
        }
        if i.on_use.as_ref().is_some_and(|u| u.verb.trim().is_empty()) {
            err(&i.source, format!("{what} has an `on_use` with an empty `verb`"));
        }
        if i.charges.is_some() && i.liquid.is_none() {
            err(&i.source, format!("{what} has `charges` but no `liquid` to hold"));
        }
        if i.thrown_damage.is_some_and(|d| d.min < 0) {
            err(&i.source, format!("{what} cannot have negative thrown_damage"));
        }
        if i.throw_range < 1 {
            err(&i.source, format!("{what} must have throw_range >= 1"));
        }
    }

    for m in reg.mutations.values() {
        if m.badge.trim().is_empty() {
            err(&m.source, format!("mutation `{}` must define a non-empty `badge` (UI fallback)", m.id));
        }
    }

    for pool in reg.name_pools.values() {
        let what = format!("name pool `{}`", pool.id);
        if pool.patterns.is_empty() {
            err(&pool.source, format!("{what} needs at least one pattern"));
        }
        for pattern in &pool.patterns {
            match pattern_placeholders(pattern) {
                Err(msg) => err(&pool.source, format!("{what}: {msg}")),
                Ok(keys) => {
                    for (key, _) in keys {
                        match pool.parts.get(&key) {
                            None => err(&pool.source, format!("{what}: pattern `{pattern}` uses unknown part `{key}`")),
                            Some(list) if list.is_empty() => err(&pool.source, format!("{what}: part `{key}` is empty")),
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    validate_cultivation(reg, &mut err);
    validate_portraits(reg, &mut err);

    for palette in reg.palettes.values() {
        if palette.colors.len() != PALETTE_SIZE {
            err(
                &palette.source,
                format!("palette `{}` defines {} colors; exactly {PALETTE_SIZE} are required", palette.id, palette.colors.len()),
            );
        }
    }

    if reg.biomes.is_empty() {
        err("<content>", "no biomes are defined; at least one `[[biome]]` is required".to_string());
    }
    for b in reg.biomes.values() {
        let what = format!("biome `{}`", b.id);
        if let Some(pool) = &b.place_name_pool
            && !reg.name_pools.contains_key(pool)
        {
            err(&b.source, format!("{what} uses unknown name pool `{pool}`"));
        }
        if let Some(g) = &b.guardian
            && !reg.creatures.contains_key(g)
        {
            err(&b.source, format!("{what} has unknown guardian creature `{g}`"));
        }
        if b.floors == 0 || b.floors > 50 {
            err(&b.source, format!("{what} needs 1-50 floors"));
        }
        if b.palette.len() != PALETTE_SIZE {
            err(
                &b.source,
                format!("{what} defines {} colors in `palette`; exactly {PALETTE_SIZE} are required", b.palette.len()),
            );
        }
        for s in &b.spawns {
            if !reg.creatures.contains_key(&s.creature) {
                err(&b.source, format!("{what} spawns unknown creature `{}`", s.creature));
            }
        }
        for l in &b.loot {
            if !reg.items.contains_key(&l.item) {
                err(&b.source, format!("{what} lists unknown loot item `{}`", l.item));
            }
        }
        if b.creatures_per_room.min < 0 || b.items_per_room.min < 0 {
            err(&b.source, format!("{what} cannot have negative per-room counts"));
        }
        let m = &b.map;
        if m.width < 20 || m.height < 15 {
            err(&b.source, format!("{what} map must be at least 20x15 (got {}x{})", m.width, m.height));
        }
        if m.room_min_size < 3 || m.room_min_size > m.room_max_size {
            err(&b.source, format!("{what} needs 3 <= room_min_size <= room_max_size"));
        }
        if m.room_max_size > m.width.min(m.height) - 3 {
            err(&b.source, format!("{what} room_max_size {} is too large for a {}x{} map", m.room_max_size, m.width, m.height));
        }
        if m.max_rooms == 0 {
            err(&b.source, format!("{what} must allow at least one room"));
        }
        if b.floors > 1 && m.max_rooms < 2 {
            err(&b.source, format!("{what} has several floors, so it needs max_rooms >= 2 (one room for each stair)"));
        }
        match b.kind {
            BiomeKind::Settlement => {
                if b.leads_to.is_empty() {
                    err(&b.source, format!("{what} is a settlement but `leads_to` names no realm"));
                }
                for realm in &b.leads_to {
                    match reg.biomes.get(realm) {
                        Some(r) if r.kind == BiomeKind::Realm => {}
                        Some(_) => err(&b.source, format!("{what} leads to `{realm}`, which is not a realm biome")),
                        None => err(&b.source, format!("{what} leads to unknown biome `{realm}`")),
                    }
                }
            }
            BiomeKind::Realm if !b.leads_to.is_empty() => {
                err(&b.source, format!("{what} is a realm; only settlements have `leads_to`"));
            }
            BiomeKind::Realm => {}
        }
    }
    for d in reg.dialogue.values() {
        if d.lines.is_empty() {
            err(&d.source, format!("dialogue `{}` has no lines", d.id));
        }
        if !DIALOGUE_TOPICS.contains(&d.topic.as_str()) {
            err(&d.source, format!("dialogue `{}` has unknown topic `{}` (expected {})", d.id, d.topic, DIALOGUE_TOPICS.join(", ")));
        }
        for s in &d.speakers {
            if !reg.creatures.contains_key(s) {
                err(&d.source, format!("dialogue `{}` names unknown speaker `{s}`", d.id));
            }
        }
    }
    for t in reg.traits.values() {
        for other in &t.excludes {
            if !reg.traits.contains_key(other) {
                err(&t.source, format!("personality trait `{}` excludes unknown trait `{other}`", t.id));
            }
        }
        if let Some(mask) = &t.mask_as
            && (mask == &t.id || !reg.traits.contains_key(mask))
        {
            err(&t.source, format!("personality trait `{}` has invalid mask_as `{mask}`", t.id));
        }
    }
    if !reg.spirit_roots.is_empty() && !reg.spirit_roots.values().any(|r| r.progress_percent > 0 && r.weight > 0) {
        err("<content>", "at least one spirit root must allow cultivation (progress_percent > 0)".to_string());
    }
    for p in reg.physiques.values() {
        if p.badge.trim().is_empty() {
            err(&p.source, format!("physique `{}` must define a non-empty `badge` (UI fallback)", p.id));
        }
        if p.qi_percent < 10 {
            err(&p.source, format!("physique `{}` qi_percent must be >= 10", p.id));
        }
    }

    let r = &reg.rules;
    let rules_origin = reg.rules_source.as_deref().unwrap_or("<rules>");
    if !(0..=100).contains(&r.explore_low_hp_percent) || r.ai_idle_wait_percent > 100 {
        err(rules_origin, "rules percentages must be 0-100".to_string());
    }
    if r.breakthrough_min_chance < 0 || r.breakthrough_min_chance > r.breakthrough_max_chance || r.breakthrough_max_chance > 100 {
        err(rules_origin, "rules need 0 <= breakthrough_min_chance <= breakthrough_max_chance <= 100".to_string());
    }
    if r.deviation_damage_divisor < 1 {
        err(rules_origin, "rules.deviation_damage_divisor must be >= 1".to_string());
    }

    errors
}

/// Cross-checks for realms, methods, techniques and the content that references them.
fn validate_cultivation(reg: &ContentRegistry, err: &mut impl FnMut(&str, String)) {
    let mut orders = BTreeMap::new();
    for realm in reg.realms.values() {
        let what = format!("realm `{}`", realm.id);
        if let Some(other) = orders.insert(realm.order, realm.id.clone()) {
            err(&realm.source, format!("{what} has the same order {} as realm `{other}`", realm.order));
        }
        if realm.max_qi < 0 || realm.qi_per_meditation < 0 || realm.meditation_hp_regen < 0 {
            err(&realm.source, format!("{what} cannot have negative qi or regeneration values"));
        }
        if realm.breakthrough_chance > 100 || realm.deviation_chance > 100 {
            err(&realm.source, format!("{what} chances must be 0-100"));
        }
        if realm.stages.is_empty() || realm.stages.len() > 32 {
            err(&realm.source, format!("{what} needs 1-32 stages"));
        }
        for m in &realm.deviation_mutations {
            if !reg.mutations.contains_key(m) {
                err(&realm.source, format!("{what} lists unknown deviation mutation `{m}`"));
            }
        }
    }
    let realm_ref = |id: &Option<String>| id.as_ref().is_none_or(|r| reg.realms.contains_key(r));

    for method in reg.methods.values() {
        if !reg.realms.contains_key(&method.max_realm) {
            err(&method.source, format!("cultivation method `{}` has unknown max_realm `{}`", method.id, method.max_realm));
        }
        // Meditation must be able to fill qi, or a meditation session could never finish.
        for realm in reg.realms.values() {
            if realm.max_qi > 0 && realm.qi_per_meditation + method.qi_bonus <= 0 {
                err(
                    &method.source,
                    format!("cultivation method `{}` leaves realm `{}` with no qi gain from meditation", method.id, realm.id),
                );
            }
        }
    }
    for t in reg.techniques.values() {
        let what = format!("technique `{}`", t.id);
        if !realm_ref(&t.min_realm) {
            err(&t.source, format!("{what} has unknown min_realm"));
        }
        if t.qi_cost < 0 || t.range < 1 {
            err(&t.source, format!("{what} needs qi_cost >= 0 and range >= 1"));
        }
        if let Some(dao) = &t.dao
            && !reg.daos.contains_key(dao)
        {
            err(&t.source, format!("{what} names unknown dao `{dao}`"));
        }
        match t.effect {
            TechniqueEffect::Strike | TechniqueEffect::Bolt if t.damage.is_none() => {
                err(&t.source, format!("{what} is an attack but has no `damage`"));
            }
            TechniqueEffect::Heal if t.heal <= 0 => err(&t.source, format!("{what} heals but has no positive `heal`")),
            _ => {}
        }
        let mut evo_ids = BTreeSet::new();
        for evo in &t.evolutions {
            if evo.id.trim().is_empty() || !evo_ids.insert(evo.id.as_str()) {
                err(&t.source, format!("{what} has empty or duplicate evolution id `{}`", evo.id));
            }
            if let Some(sp) = &evo.special
                && !matches!(sp.as_str(), "burn" | "freeze" | "pierce_armor" | "cleanse" | "knockback")
            {
                err(&t.source, format!("{what} evolution `{}` has unknown special `{sp}`", evo.id));
            }
        }
    }
    for c in reg.creatures.values() {
        let who = format!("creature `{}`", c.id);
        if !realm_ref(&c.realm) {
            err(&c.source, format!("{who} has unknown realm"));
        }
        if c.method.as_ref().is_some_and(|m| !reg.methods.contains_key(m)) {
            err(&c.source, format!("{who} has unknown cultivation method"));
        }
        for t in &c.techniques {
            if !reg.techniques.contains_key(t) {
                err(&c.source, format!("{who} knows unknown technique `{t}`"));
            }
        }
    }
    for i in reg.items.values() {
        if i.teaches_method.as_ref().is_some_and(|m| !reg.methods.contains_key(m)) {
            err(&i.source, format!("item `{}` teaches unknown cultivation method", i.id));
        }
        if i.teaches_technique.as_ref().is_some_and(|t| !reg.techniques.contains_key(t)) {
            err(&i.source, format!("item `{}` teaches unknown technique", i.id));
        }
        if i.grade.as_ref().is_some_and(|g| !reg.grades.contains_key(g)) {
            err(&i.source, format!("item `{}` has unknown grade", i.id));
        }
        if i.durability == Some(0) {
            err(&i.source, format!("item `{}` has durability 0; omit it for items that never wear", i.id));
        }
        if let Some(f) = &i.deploys_formation
            && !reg.formations.contains_key(f)
        {
            err(&i.source, format!("item `{}` deploys unknown formation `{f}`", i.id));
        }
        if let Some(h) = &i.plants_herb
            && !reg.items.contains_key(h)
        {
            err(&i.source, format!("item `{}` plants unknown herb `{h}`", i.id));
        }
        if let Some(p) = &i.deploys_puppet
            && !reg.creatures.contains_key(p)
        {
            err(&i.source, format!("item `{}` deploys unknown puppet `{p}`", i.id));
        }
        if let Some(t) = &i.talisman_technique
            && !reg.techniques.contains_key(t)
        {
            err(&i.source, format!("item `{}` casts unknown technique `{t}`", i.id));
        }
    }
    for r in reg.recipes.values() {
        if !reg.items.contains_key(&r.output) {
            err(&r.source, format!("recipe `{}` produces unknown item `{}`", r.id, r.output));
        }
        for inp in &r.inputs {
            if !reg.items.contains_key(&inp.item) || inp.count == 0 {
                err(&r.source, format!("recipe `{}` has invalid input `{}`", r.id, inp.item));
            }
        }
        if let Some(st) = &r.station
            && !reg.items.contains_key(st)
        {
            err(&r.source, format!("recipe `{}` requires unknown station `{st}`", r.id));
        }
        if let Some(fl) = &r.special_flame
            && !reg.items.contains_key(fl)
        {
            err(&r.source, format!("recipe `{}` names unknown flame `{fl}`", r.id));
        }
        if !realm_ref(&r.min_realm) {
            err(&r.source, format!("recipe `{}` names unknown min_realm", r.id));
        }
    }
    for enc in reg.enchantments.values() {
        if !reg.items.contains_key(&enc.catalyst) {
            err(&enc.source, format!("enchantment `{}` uses unknown catalyst `{}`", enc.id, enc.catalyst));
        }
    }
    for fac in reg.factions.values() {
        for other in fac.rivals.iter().chain(&fac.allies) {
            if other == &fac.id {
                err(&fac.source, format!("faction `{}` lists itself in rivals/allies", fac.id));
            } else if !reg.factions.contains_key(other) {
                err(&fac.source, format!("faction `{}` references unknown faction `{other}`", fac.id));
            }
        }
    }
    for w in reg.worlds.values() {
        if !reg.realms.contains_key(&w.max_realm) {
            err(&w.source, format!("world `{}` names unknown max_realm `{}`", w.id, w.max_realm));
        }
        if w.time_ratio == 0 {
            err(&w.source, format!("world `{}` must have time_ratio >= 1", w.id));
        }
        if w.qi_density_percent < 10 {
            err(&w.source, format!("world `{}` must have qi_density_percent >= 10", w.id));
        }
        for b in &w.biomes {
            if !reg.biomes.contains_key(b) {
                err(&w.source, format!("world `{}` names unknown biome `{b}`", w.id));
            }
        }
        for f in &w.factions {
            if !reg.factions.contains_key(f) {
                err(&w.source, format!("world `{}` names unknown faction `{f}`", w.id));
            }
        }
    }
    for o in reg.offices.values() {
        if !reg.realms.contains_key(&o.min_realm) {
            err(&o.source, format!("office `{}` names unknown min_realm `{}`", o.id, o.min_realm));
        }
    }
    for g in reg.grades.values() {
        if g.sub_grades.is_empty() {
            err(&g.source, format!("grade `{}` needs at least one sub-grade", g.id));
        }
        if g.wield_realm.as_ref().is_some_and(|r| !reg.realms.contains_key(r)) {
            err(&g.source, format!("grade `{}` has unknown wield_realm", g.id));
        }
    }
    if reg.qualities.values().filter(|q| q.standard).count() > 1 {
        err("<content>", "more than one quality is marked `standard = true`".to_string());
    }
    if let Some(rules) = &reg.auto_collect {
        if !rules.min_value_per_weight.is_finite() || rules.min_value_per_weight < 0.0 {
            err("<auto_collect>", "auto_collect.min_value_per_weight must be a finite, non-negative number".to_string());
        }
        if rules.min_quality.as_ref().is_some_and(|q| !reg.qualities.contains_key(q)) {
            err("<auto_collect>", "auto_collect.min_quality names an unknown quality".to_string());
        }
        for liquid in &rules.liquids {
            if !reg.materials.get(liquid).is_some_and(|m| m.liquid) {
                err("<auto_collect>", format!("auto_collect.liquids lists `{liquid}`, which is not a liquid material"));
            }
        }
    }
    if !reg.qualities.is_empty() && reg.qualities.values().all(|q| q.spawn_weight == 0) {
        err("<content>", "every quality has spawn_weight 0".to_string());
    }
    for m in reg.mutations.values() {
        for part in &m.adds_parts {
            if part.kind.trim().is_empty() {
                err(&m.source, format!("mutation `{}` adds a part with no kind", m.id));
            }
        }
    }
}

/// Portrait style and parts: palette size, ramp slots, grid shapes and characters, and that every
/// generated slot has an option for both sexes.
fn validate_portraits(reg: &ContentRegistry, err: &mut impl FnMut(&str, String)) {
    let Some(style) = &reg.portrait_style else {
        if let Some(part) = reg.portrait_parts.values().next() {
            err(&part.source, "portrait parts are defined but there is no [portrait_style]".to_string());
        }
        return;
    };
    let origin = style.source.as_str();
    if style.palette.len() != PALETTE_SIZE {
        err(origin, format!("portrait_style defines {} colors; exactly {PALETTE_SIZE} are required", style.palette.len()));
    }
    if style.size == 0 || style.size > 128 {
        err(origin, "portrait_style.size must be 1-128".to_string());
    }
    let mut slots: Vec<u8> = vec![style.outline, style.eye_white, style.lips];
    slots.extend(style.elder_hair);
    slots.extend(style.eye_colors.iter().copied());
    for ramp in style.skin_tones.iter().chain(&style.hair_colors).chain(&style.cloth_colors) {
        slots.extend(ramp);
    }
    if slots.iter().any(|s| *s as usize >= PALETTE_SIZE) {
        err(origin, format!("portrait_style uses a palette slot outside 0-{}", PALETTE_SIZE - 1));
    }
    if style.skin_tones.is_empty() || style.hair_colors.is_empty() || style.eye_colors.is_empty() || style.cloth_colors.is_empty() {
        err(origin, "portrait_style needs at least one skin tone, hair color, eye color and cloth color".to_string());
    }

    let size = style.size as i32;
    for part in reg.portrait_parts.values() {
        let what = format!("portrait part `{}`", part.id);
        let rows = part.rows();
        if let Some(first) = rows.first() {
            let width = first.chars().count();
            if rows.iter().any(|r| r.chars().count() != width) {
                err(&part.source, format!("{what} has rows of different widths"));
            }
            if part.x < 0 || part.y < 0 || part.x + width as i32 > size || part.y + rows.len() as i32 > size {
                err(&part.source, format!("{what} does not fit the {size}x{size} canvas at ({}, {})", part.x, part.y));
            }
            for c in rows.iter().flat_map(|r| r.chars()) {
                if c != '.' && !PORTRAIT_ROLES.contains(c) && !part.legend.contains_key(&c) {
                    err(&part.source, format!("{what} uses `{c}`, which is neither a role letter nor in its legend"));
                    break;
                }
            }
        }
        for (c, slot) in &part.legend {
            if PORTRAIT_ROLES.contains(*c) || *c == '.' {
                err(&part.source, format!("{what} legend redefines reserved character `{c}`"));
            }
            if *slot as usize >= PALETTE_SIZE {
                err(&part.source, format!("{what} legend maps `{c}` outside the palette"));
            }
        }
        match (&part.mutation, part.slot) {
            (None, PortraitSlot::Overlay) => err(&part.source, format!("{what} is an overlay but names no `mutation`")),
            (Some(_), slot) if slot != PortraitSlot::Overlay => {
                err(&part.source, format!("{what} names a mutation but is not in the overlay slot"))
            }
            (Some(m), _) if !reg.mutations.contains_key(m) => err(&part.source, format!("{what} names unknown mutation `{m}`")),
            _ => {}
        }
    }
    for slot in PortraitSlot::GENERATED {
        for sex in [SexFilter::Male, SexFilter::Female] {
            let any = reg
                .portrait_parts
                .values()
                .any(|p| p.slot == slot && p.weight > 0 && p.min_age == 0 && (p.sex == SexFilter::Any || p.sex == sex));
            if !any {
                err(origin, format!("no portrait part for slot {slot:?} suits a young {sex:?} person"));
            }
        }
    }
}
