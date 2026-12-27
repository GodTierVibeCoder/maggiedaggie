//! Unified `Skills`: 38 core martial, footwork, cultivation, craft, and life proficiencies plus
//! procedural unique NPC signature styles (`SkillRegistry`), reachable `Lv.100` progression with
//! milestone perks (`Lv.25/50/75/100`), 8 stackable XP boosters, NPC tuition / bond teaching /
//! extortion, Divine-Sense combat observation, and Fortuitous Encounters (*Qiyu*).

use crate::components::*;
use crate::content::Element;
use crate::grid::GridPos;
use crate::rng::{SimRng, WorldSeed, streams};
use crate::social::{Bond, SocialGraph};
use crate::systems::{capitalize, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_SKILL_LEVEL: u16 = 100;

/// Soft-capped combat/craft potency scaling derived from `0..=100` skill level.
/// Levels `0..=10` stay 1:1 with legacy formulas; `25 -> 20`, `50 -> 32`, `75 -> 42`, `100 -> 52`.
pub fn effective_skill_power(level: u16) -> i32 {
    if level <= 10 {
        level as i32
    } else {
        let over = (level.min(MAX_SKILL_LEVEL) - 10) as f64;
        10 + (over.sqrt() * 4.4).round() as i32
    }
}

/// Milestone title reached at key skill thresholds (`Lv.25 / 50 / 75 / 100`).
pub fn skill_milestone_tag(level: u16) -> Option<&'static str> {
    match level {
        100.. => Some("Dao Saint"),
        75..=99 => Some("Grandmaster"),
        50..=74 => Some("Master"),
        25..=49 => Some("Expert"),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillCategory {
    Martial,
    Footwork,
    Cultivation,
    Crafts,
}

impl SkillCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Martial => "Martial",
            Self::Footwork => "Footwork",
            Self::Cultivation => "Cultivation",
            Self::Crafts => "Crafts",
        }
    }
}

/// Every core proficiency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillId {
    DualWielding,
    OneArmedBalance,
    IronFist,
    HeavyImpact,
    Swordplay,
    SabreCleaving,
    SpearReach,
    HiddenWeapons,
    DrunkenSway,
    BreathStealth,
    QinggongLightness,
    SevenStarEvasion,
    ThunderMarrow,
    DivineVigilance,
    ScarBody,
    QiControl,
    MeridianTempering,
    HeartCalm,
    ArrayComprehension,
    PoisonStomach,
    FurnaceTamer,
    SilverTongue,
    OrganButchery,
    SpiritForging,
    TalismanInscription,
    BeastWhispering,
    Herbalism,
    Mining,
    Logging,
    Fishing,
    Cooking,
    Appraisal,
    Farming,
    GuqinMusic,
    Pickpocketing,
    Weightlifting,
    ShrineFaith,
    DreamCultivation,
}

impl SkillId {
    pub const ALL: [SkillId; 38] = [
        SkillId::Swordplay,
        SkillId::SabreCleaving,
        SkillId::SpearReach,
        SkillId::IronFist,
        SkillId::DualWielding,
        SkillId::OneArmedBalance,
        SkillId::HeavyImpact,
        SkillId::HiddenWeapons,
        SkillId::QinggongLightness,
        SkillId::SevenStarEvasion,
        SkillId::DrunkenSway,
        SkillId::BreathStealth,
        SkillId::QiControl,
        SkillId::MeridianTempering,
        SkillId::ThunderMarrow,
        SkillId::HeartCalm,
        SkillId::DivineVigilance,
        SkillId::ScarBody,
        SkillId::ArrayComprehension,
        SkillId::FurnaceTamer,
        SkillId::SpiritForging,
        SkillId::TalismanInscription,
        SkillId::PoisonStomach,
        SkillId::SilverTongue,
        SkillId::OrganButchery,
        SkillId::BeastWhispering,
        SkillId::Herbalism,
        SkillId::Mining,
        SkillId::Logging,
        SkillId::Fishing,
        SkillId::Cooking,
        SkillId::Appraisal,
        SkillId::Farming,
        SkillId::GuqinMusic,
        SkillId::Pickpocketing,
        SkillId::Weightlifting,
        SkillId::ShrineFaith,
        SkillId::DreamCultivation,
    ];

    pub fn category(self) -> SkillCategory {
        match self {
            Self::DualWielding
            | Self::OneArmedBalance
            | Self::IronFist
            | Self::HeavyImpact
            | Self::Swordplay
            | Self::SabreCleaving
            | Self::SpearReach
            | Self::HiddenWeapons
            | Self::Weightlifting => SkillCategory::Martial,
            Self::DrunkenSway
            | Self::BreathStealth
            | Self::QinggongLightness
            | Self::SevenStarEvasion
            | Self::Pickpocketing => SkillCategory::Footwork,
            Self::ThunderMarrow
            | Self::DivineVigilance
            | Self::ScarBody
            | Self::QiControl
            | Self::MeridianTempering
            | Self::HeartCalm
            | Self::ArrayComprehension
            | Self::ShrineFaith
            | Self::DreamCultivation => SkillCategory::Cultivation,
            Self::PoisonStomach
            | Self::FurnaceTamer
            | Self::SilverTongue
            | Self::OrganButchery
            | Self::SpiritForging
            | Self::TalismanInscription
            | Self::BeastWhispering
            | Self::Herbalism
            | Self::Mining
            | Self::Logging
            | Self::Fishing
            | Self::Cooking
            | Self::Appraisal
            | Self::Farming
            | Self::GuqinMusic => SkillCategory::Crafts,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::DualWielding => "Twin-Blade Coordination",
            Self::OneArmedBalance => "Single-Arm Sword Stance",
            Self::IronFist => "Bare-Knuckle Temper",
            Self::HeavyImpact => "Mountain-Cleaving Force",
            Self::Swordplay => "Straight-Sword Forms",
            Self::SabreCleaving => "Hegemon Sabre Edge",
            Self::SpearReach => "Dragon-Halberd & Spear Craft",
            Self::HiddenWeapons => "Sleeve-Needle & Stone Art",
            Self::DrunkenSway => "Drunken Immortal Step",
            Self::BreathStealth => "Breath-Veiling Shadow",
            Self::QinggongLightness => "Willow-Feather Qinggong",
            Self::SevenStarEvasion => "Seven-Star Footwork",
            Self::ThunderMarrow => "Thunder-Tempered Marrow",
            Self::DivineVigilance => "Keen Divine Vigilance",
            Self::ScarBody => "Unyielding Scar-Body",
            Self::QiControl => "Subtle Qi Circulation",
            Self::MeridianTempering => "Meridian Vessel Tempering",
            Self::HeartCalm => "Still-Lake Dao Heart",
            Self::ArrayComprehension => "Array & Seal Geometry",
            Self::PoisonStomach => "Hundred-Poison Stomach",
            Self::FurnaceTamer => "Flame & Furnace Tamer",
            Self::SilverTongue => "Silver-Tongued Appraisal",
            Self::OrganButchery => "Core & Organ Stripper",
            Self::SpiritForging => "Spirit-Iron Forging",
            Self::TalismanInscription => "Cinnabar Seal Inscription",
            Self::BeastWhispering => "Spirit-Beast Attunement",
            Self::Herbalism => "Spirit-Herb Foraging",
            Self::Mining => "Spirit-Vein Mining",
            Self::Logging => "Timber & Bamboo Felling",
            Self::Fishing => "Spirit-River Angling",
            Self::Cooking => "Wok & Medicinal Cuisine",
            Self::Appraisal => "Relic & Elixir Appraisal",
            Self::Farming => "Spirit-Field Husbandry",
            Self::GuqinMusic => "Seven-String Guqin Art",
            Self::Pickpocketing => "Cloud-Sleeve Pickpocketing",
            Self::Weightlifting => "Stone-Lock Weightlifting",
            Self::ShrineFaith => "Incense & Shrine Devotion",
            Self::DreamCultivation => "Zhougong Dream-Dao",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::DualWielding => "Reduces untrained main/off-hand accuracy and damage penalties when wielding 2+ weapons.",
            Self::OneArmedBalance => "Restores accuracy and strikes deeper when fighting one-armed after losing a limb.",
            Self::IronFist => "Raises unarmed fist accuracy and strike damage.",
            Self::HeavyImpact => "Increases knockback force, slamming enemies through interior walls.",
            Self::Swordplay => "Sharpens straight-sword (`jian`) accuracy and crisp point penetration.",
            Self::SabreCleaving => "Deepens cleaving edge weight with heavy sabres (`dao`) and battle axes.",
            Self::SpearReach => "Improves balance and piercing force with polearms, staves, and halberds.",
            Self::HiddenWeapons => "Boosts thrown needle, stone, and concealed-projectile accuracy and damage.",
            Self::DrunkenSway => "Turns wine-soaked sway into evasive strikes and balance.",
            Self::BreathStealth => "Conceals your qi breath at dusk/night and masks your aura against probes.",
            Self::QinggongLightness => "Boosts natural movement speed and lightness across long battles.",
            Self::SevenStarEvasion => "Grants a chance to sidestep incoming melee blows completely.",
            Self::ThunderMarrow => "Tempers marrow against heavenly lightning and thunder techniques.",
            Self::DivineVigilance => "Sharpens spiritual Probing range, combat skill observation, and appraisal.",
            Self::ScarBody => "Hardens skin when fighting through severe wounds below 35% HP.",
            Self::QiControl => "Extends maximum qi pool and softens qi-technique casting waste.",
            Self::MeridianTempering => "Helps meditate open blocked meridians faster and shields against deviation tears.",
            Self::HeartCalm => "Resists Heart Demon corruption, Yandere enthrallment, and Duoshe possession.",
            Self::ArrayComprehension => "Strengthens Sealing Arrays, Ward arrays, and Custom Art comprehension.",
            Self::PoisonStomach => "Softens pill toxicity buildup from swallowing medicinal & forbidden elixirs.",
            Self::FurnaceTamer => "Stabilizes pill refinement, forging, and furnace work.",
            Self::SilverTongue => "Reads people faster in conversation and boosts merchant bargaining.",
            Self::OrganButchery => "Sharpens beast harvesting and organ/core extraction precision.",
            Self::SpiritForging => "Improves gear refinement, inscription stability, and weapon forging quality.",
            Self::TalismanInscription => "Improves talismans, Sealing Array banners, and Jade-Slip transcription.",
            Self::BeastWhispering => "Raises wild beast taming odds and loyal companion resonance.",
            Self::Herbalism => "Yields extra medicinal herbs, ginseng, and rare seeds when foraging patches.",
            Self::Mining => "Extracts bonus ore chunks, jade nodules, and spirit stones from outcrops and veins.",
            Self::Logging => "Fells timber and bamboo cleaner with higher bonus yield.",
            Self::Fishing => "Improves spirit carp catches, golden dragonets, and sunken river curios.",
            Self::Cooking => "Raises hearth dish quality, extra servings, and feast recovery.",
            Self::Appraisal => "Reveals mystery relic quality, provenance, and true trade value.",
            Self::Farming => "Accelerates planted spirit-herb growth and yields extra harvests & rare seeds.",
            Self::GuqinMusic => "Calms heart demons, boosts insight, and strikes foes with Seven-Kill sonic chords.",
            Self::Pickpocketing => "Lifts copper and hidden trinkets from unwary NPCs under sleeve cover.",
            Self::Weightlifting => "Permanently expands carry weight capacity and strengthens 0-Qi Fist & Suplex arts.",
            Self::ShrineFaith => "Deepens ancestral incense blessings, Inspiration gains, and Fortune.",
            Self::DreamCultivation => "Turns bed rest and seclusion into lucid dreams granting 2× Skill Inspiration & Soul EXP.",
        }
    }

    pub fn dao_domain(self) -> &'static str {
        match self {
            Self::Swordplay | Self::DualWielding | Self::OneArmedBalance => "sword",
            Self::SabreCleaving => "sabre",
            Self::SpearReach | Self::HeavyImpact => "earth",
            Self::IronFist | Self::ScarBody | Self::Weightlifting => "fist",
            Self::HiddenWeapons | Self::SpiritForging => "sword",
            Self::DrunkenSway | Self::QinggongLightness | Self::SevenStarEvasion | Self::BreathStealth | Self::Pickpocketing => "void",
            Self::ThunderMarrow => "thunder",
            Self::DivineVigilance | Self::HeartCalm | Self::DreamCultivation | Self::GuqinMusic => "soul",
            Self::QiControl | Self::MeridianTempering | Self::PoisonStomach | Self::BeastWhispering | Self::Herbalism | Self::Cooking | Self::Farming => "life",
            Self::ArrayComprehension | Self::TalismanInscription | Self::ShrineFaith => "seal",
            Self::FurnaceTamer => "flame",
            Self::SilverTongue | Self::Fishing | Self::Appraisal => "water",
            Self::OrganButchery => "blood",
            Self::Mining | Self::Logging => "earth",
        }
    }

    pub fn persona_attr(self) -> crate::persona_stats::PersonaAttr {
        use crate::persona_stats::PersonaAttr as A;
        match self {
            Self::IronFist | Self::ScarBody | Self::Weightlifting | Self::HeavyImpact | Self::PoisonStomach | Self::Mining | Self::Logging => A::Constitution,
            Self::HeartCalm | Self::ShrineFaith | Self::ThunderMarrow | Self::MeridianTempering => A::Willpower,
            Self::SilverTongue | Self::GuqinMusic | Self::BeastWhispering | Self::Cooking => A::Presence,
            Self::DreamCultivation | Self::Fishing | Self::Farming | Self::Herbalism => A::Fortune,
            _ => A::Wit,
        }
    }

    /// Actions required before an unawakened character (`level == 0`) awakens Lv 1.
    pub fn awaken_threshold(self) -> u32 {
        match self {
            Self::Herbalism | Self::Mining | Self::Logging | Self::Fishing | Self::Cooking | Self::Appraisal | Self::Farming | Self::GuqinMusic | Self::Weightlifting | Self::ShrineFaith | Self::DreamCultivation => 12,
            Self::SilverTongue | Self::OneArmedBalance | Self::Pickpocketing => 45,
            Self::PoisonStomach => 46,
            Self::DualWielding | Self::HeavyImpact | Self::HiddenWeapons | Self::DrunkenSway => 48,
            Self::Swordplay | Self::SabreCleaving | Self::SpearReach | Self::IronFist | Self::ThunderMarrow | Self::DivineVigilance | Self::OrganButchery => 50,
            Self::ScarBody => 52,
            Self::QinggongLightness | Self::FurnaceTamer | Self::SpiritForging | Self::TalismanInscription | Self::BeastWhispering => 55,
            Self::SevenStarEvasion | Self::QiControl | Self::HeartCalm => 60,
            Self::MeridianTempering => 65,
            Self::ArrayComprehension => 75,
            Self::BreathStealth => 90,
        }
    }

    /// XP required to advance from `level` (`0..99`) to `level + 1`.
    /// Smoothly reachable `Lv.1..=100` curve (`Lv.25 = 4,425`, `Lv.50 = 14,800`, `Lv.75 = 26,800`, `Lv.99 = 47,728`).
    pub fn xp_for_next(self, level: u16) -> u32 {
        if level == 0 {
            self.awaken_threshold()
        } else if level <= 10 {
            let l = level as u32;
            12 * l * l
        } else if level <= 50 {
            let o = (level - 10) as u32;
            1_200 + o * 140 + o * o * 5
        } else {
            let o = (level.min(MAX_SKILL_LEVEL - 1) - 50) as u32;
            14_800 + o * 280 + o * o * 8
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillProgress {
    pub level: u16,
    pub xp: u32,
    #[serde(default)]
    pub hinted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeneratedSkillCategory {
    MartialStyle,
    Footwork,
    InnerHabit,
}

impl GeneratedSkillCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::MartialStyle => "Signature Martial Style",
            Self::Footwork => "Signature Footwork",
            Self::InnerHabit => "Signature Breathing Habit",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillRider {
    BleedFlurry,
    RiposteOnDodge,
    ArmorPierce,
    MeridianShock,
    FreeSlipStep,
    WeatherQiSurge,
    LowHpFrenzy,
    TribulationWard,
}

impl SkillRider {
    pub const ALL: [SkillRider; 8] = [
        SkillRider::BleedFlurry,
        SkillRider::RiposteOnDodge,
        SkillRider::ArmorPierce,
        SkillRider::MeridianShock,
        SkillRider::FreeSlipStep,
        SkillRider::WeatherQiSurge,
        SkillRider::LowHpFrenzy,
        SkillRider::TribulationWard,
    ];

    pub fn summary(self) -> &'static str {
        match self {
            Self::BleedFlurry => "+damage & crimson bleeding follow-through on melee hits",
            Self::RiposteOnDodge => "+evasion and swift counter-cut reflex when evading",
            Self::ArmorPierce => "pierces part of enemy armor on weapon/palm strikes",
            Self::MeridianShock => "jolts victim qi and blocks a meridian on heavy hits",
            Self::FreeSlipStep => "+speed and wind-slip agility in cramped melee",
            Self::WeatherQiSurge => "+20% qi circulation under elemental weather skies",
            Self::LowHpFrenzy => "+accuracy & fierce damage when wounded below 50% HP",
            Self::TribulationWard => "softens incoming tribulation lightning by up to 20%",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedSkillDef {
    pub id: u32,
    pub name: String,
    pub category: GeneratedSkillCategory,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<Element>,
    pub dao: String,
    pub rider: SkillRider,
    pub rarity: u8,
    pub creator_name: String,
    pub description: String,
}

/// World-level registry of procedural unique NPC signature skills (persisted across saves).
#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SkillRegistry {
    pub next_id: u32,
    pub entries: BTreeMap<u32, GeneratedSkillDef>,
    #[serde(default)]
    pub encounters_triggered: BTreeSet<(u64, String)>,
}

impl Default for SkillRegistry {
    fn default() -> Self {
        Self {
            next_id: 1,
            entries: BTreeMap::new(),
            encounters_triggered: BTreeSet::new(),
        }
    }
}

impl SkillRegistry {
    pub fn get(&self, id: u32) -> Option<&GeneratedSkillDef> {
        self.entries.get(&id)
    }

    pub fn insert_generated(
        &mut self,
        seed: u64,
        creator_name: String,
        dao_hint: Option<&str>,
    ) -> u32 {
        let mut rng = SimRng::derive(seed ^ (self.next_id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15), streams::SKILLS);
        let id = self.next_id.max(1);
        self.next_id = id + 1;

        let prefixes = [
            "Nine-Fold", "Broken-Moon", "Whispering", "Crimson-Lotus", "Seven-Star",
            "Iron-Bell", "Cloud-Severing", "Autumn-Cicada", "Silent-River", "Thunder-Roar",
            "Emerald-Crane", "Ashen-Bone", "Gilded-Peak", "Drunken-Willow",
        ];
        let nouns = [
            "Swallow Form", "Gale Step", "Bone-Breaker", "Willow Breath", "Shadow Parry",
            "Shatter-Vein Art", "Mist Pivot", "Tide Circulation", "Lotus Edge", "Sky-Splitting Cadence",
        ];
        let pre = prefixes[rng.below(prefixes.len() as u32) as usize];
        let noun = nouns[rng.below(nouns.len() as u32) as usize];
        let cat = match rng.below(3) {
            0 => GeneratedSkillCategory::MartialStyle,
            1 => GeneratedSkillCategory::Footwork,
            _ => GeneratedSkillCategory::InnerHabit,
        };
        let rider = match cat {
            GeneratedSkillCategory::MartialStyle => [
                SkillRider::BleedFlurry,
                SkillRider::ArmorPierce,
                SkillRider::MeridianShock,
                SkillRider::LowHpFrenzy,
            ][rng.below(4) as usize],
            GeneratedSkillCategory::Footwork => [SkillRider::RiposteOnDodge, SkillRider::FreeSlipStep][rng.below(2) as usize],
            GeneratedSkillCategory::InnerHabit => [SkillRider::WeatherQiSurge, SkillRider::TribulationWard, SkillRider::LowHpFrenzy][rng.below(3) as usize],
        };
        let elements = [Element::Wood, Element::Fire, Element::Earth, Element::Metal, Element::Water];
        let element = if rng.chance(70) {
            Some(elements[rng.below(elements.len() as u32) as usize])
        } else {
            None
        };
        let daos = ["sword", "sabre", "fist", "flame", "water", "thunder", "earth", "wood", "void", "seal", "soul"];
        let dao = dao_hint
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| daos[rng.below(daos.len() as u32) as usize].to_string());
        let rarity = 1 + rng.below(3) as u8;
        let name = format!("{pre} {noun}");
        let description = format!(
            "{} founded by {creator_name}: {}.",
            cat.label(),
            rider.summary()
        );
        self.entries.insert(
            id,
            GeneratedSkillDef { id, name, category: cat, element, dao, rider, rarity, creator_name, description },
        );
        id
    }
}

/// Core skills, unique signature skills, XP booster pools, aptitude hooks, and Divine-Sense observations.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LearnedSkills {
    #[serde(alias = "0")]
    pub core: BTreeMap<SkillId, SkillProgress>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unique: BTreeMap<u32, SkillProgress>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub witnessed: BTreeMap<u32, u8>,
    #[serde(default)]
    pub inspiration_xp: u32,
    #[serde(default)]
    pub tea_incense_xp_turns: u16,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub aptitude_mods: BTreeMap<SkillId, i16>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub saint_milestones: BTreeSet<SkillId>,
}

impl LearnedSkills {
    pub fn is_empty(&self) -> bool {
        self.core.is_empty() && self.unique.is_empty()
    }

    pub fn level(&self, id: SkillId) -> u16 {
        self.core.get(&id).map_or(0, |p| p.level)
    }

    pub fn progress(&self, id: SkillId) -> SkillProgress {
        self.core.get(&id).copied().unwrap_or_default()
    }

    pub fn unique_level(&self, id: u32) -> u16 {
        self.unique.get(&id).map_or(0, |p| p.level)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum SkillRef {
    Core(SkillId),
    Unique(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeachableSkillView {
    pub skill_ref: SkillRef,
    pub name: String,
    pub category: String,
    pub teacher_level: u16,
    pub your_level: u16,
    pub cost_copper: u64,
    pub access_note: String,
    pub is_unique: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FortuitousTrigger {
    StormMeditation,
    NearDeathSurvival,
    SwordScarStele(u64),
    TabletDream,
}

pub fn ensure_skill_registry(world: &mut World) {
    if world.get_resource::<SkillRegistry>().is_none() {
        world.insert_resource(SkillRegistry::default());
    }
}

pub fn skill_level(world: &World, actor: Entity, id: SkillId) -> u16 {
    world.get::<LearnedSkills>(actor).map_or(0, |s| s.level(id))
}

pub fn unique_skill_level(world: &World, actor: Entity, id: u32) -> u16 {
    world.get::<LearnedSkills>(actor).map_or(0, |s| s.unique_level(id))
}

/// Highest level among known unique procedural skills carrying `rider` on `actor`.
pub fn max_rider_level(world: &World, actor: Entity, rider: SkillRider) -> u16 {
    let Some(reg) = world.get_resource::<SkillRegistry>() else { return 0 };
    let Some(learned) = world.get::<LearnedSkills>(actor) else { return 0 };
    learned
        .unique
        .iter()
        .filter(|(_, p)| p.level > 0)
        .filter_map(|(uid, p)| reg.get(*uid).filter(|d| d.rider == rider).map(|_| p.level))
        .max()
        .unwrap_or(0)
}

pub fn add_dao_points_for_skill(world: &mut World, actor: Entity, dao: &str, pts: u32) {
    if pts == 0 {
        return;
    }
    if let Some(mut dm) = world.get_mut::<DaoMastery>(actor) {
        *dm.daos.entry(dao.to_string()).or_insert(0) += pts;
    }
}

/// Grant pooled Skill Inspiration (`2x` XP while > 0).
pub fn grant_inspiration(world: &mut World, actor: Entity, amount: u32) {
    if amount == 0 {
        return;
    }
    if let Some(mut ls) = world.get_mut::<LearnedSkills>(actor) {
        ls.inspiration_xp = ls.inspiration_xp.saturating_add(amount).min(25_000);
    }
}

/// Activate the Tea / Aged Spirit Wine / Sandalwood Incense XP buff (`+40%` skill XP).
pub fn activate_tea_incense_buff(world: &mut World, actor: Entity, turns: u16) {
    if let Some(mut ls) = world.get_mut::<LearnedSkills>(actor) {
        ls.tea_incense_xp_turns = ls.tea_incense_xp_turns.max(turns);
    }
}

/// Decrement active Tea / Incense XP buff timers each player turn.
pub fn tick_skill_buffs(world: &mut World) {
    for mut ls in world.query_filtered::<&mut LearnedSkills, With<DirectPlayerControl>>().iter_mut(world) {
        ls.tea_incense_xp_turns = ls.tea_incense_xp_turns.saturating_sub(1);
    }
}

/// Combined XP multiplier percentage from all 8 stackable skill XP boosters (baseline `100`).
pub fn skill_xp_multiplier_pct(world: &World, actor: Entity, id: SkillId) -> u32 {
    let mut pct: i32 = 100;
    // 1. Wit Persona Stat (+0%..+50%).
    if let Some(ps) = world.get::<crate::persona_stats::PersonaStats>(actor) {
        let w = ps.wit as i32;
        if w > 40 {
            pct += ((w - 40) * 50 / 60).min(50);
        }
    }
    // 2. Spirit Root / Physique / Pure Rootless affinity (+30%..+35%).
    let rootless = crate::ascension_paths::is_pure_rootless(world, actor);
    if rootless
        && matches!(
            id,
            SkillId::IronFist | SkillId::ScarBody | SkillId::HeavyImpact | SkillId::Weightlifting | SkillId::MeridianTempering
        )
    {
        pct += 35;
    } else if let Some(sr) = world.get::<SpiritRoot>(actor) {
        let rl = sr.0.to_ascii_lowercase();
        if rl.contains("heaven") || (rl.contains("sword") && id == SkillId::Swordplay) || (rl.contains("wood") && matches!(id, SkillId::Herbalism | SkillId::Farming)) || (rl.contains("fire") && matches!(id, SkillId::FurnaceTamer | SkillId::SpiritForging)) || (rl.contains("water") && id == SkillId::Fishing) {
            pct += 30;
        }
    }
    // 3. Equipped tool / instrument or nearby workstation (`<= 2` tiles): +30%.
    let has_tool = |item_id: &str| {
        world.get::<Inventory>(actor).is_some_and(|inv| {
            inv.items.iter().any(|&e| world.get::<ItemKind>(e).is_some_and(|k| k.0 == item_id))
        }) || world.get::<Body>(actor).is_some_and(|b| {
            b.equipped().any(|e| world.get::<ItemKind>(e).is_some_and(|k| k.0 == item_id))
        })
    };
    let tool_hit = (id == SkillId::Fishing && has_tool("bamboo_fishing_rod"))
        || (id == SkillId::GuqinMusic && has_tool("jade_guqin_zither"))
        || (matches!(id, SkillId::Swordplay | SkillId::SabreCleaving | SkillId::SpearReach)
            && world.get::<Body>(actor).is_some_and(|b| b.equipped().next().is_some()));
    let mut near_station = false;
    let mut high_feng_shui = false;
    if let Some(apos) = world.get::<GridPos>(actor).copied() {
        let reg = world.resource::<crate::content::ContentRegistry>();
        for er in world.iter_entities() {
            if let (Some(fp), Some(pf)) = (er.get::<GridPos>(), er.get::<PlacedFurniture>())
                && fp.chebyshev(apos) <= 2
            {
                if reg.furniture.get(&pf.def_id).is_some_and(|d| d.feng_shui_score >= 12) {
                    high_feng_shui = true;
                }
                let sid = pf.def_id.as_str();
                let match_st = match id {
                    SkillId::SpiritForging => matches!(sid, "smithing_anvil" | "smelting_furnace"),
                    SkillId::FurnaceTamer | SkillId::Herbalism => matches!(sid, "alchemy_tripod" | "herb_drying_rack"),
                    SkillId::Cooking => sid == "cooking_hearth",
                    SkillId::ArrayComprehension | SkillId::TalismanInscription | SkillId::QiControl => matches!(sid, "inscription_desk" | "dao_bookshelf"),
                    SkillId::ShrineFaith => sid == "ancestral_altar",
                    SkillId::DreamCultivation => matches!(sid, "jade_meditation_bed" | "carved_bed" | "heated_kang_bed"),
                    SkillId::Weightlifting => sid == "stone_training_lock",
                    _ => false,
                };
                if match_st {
                    near_station = true;
                }
            }
        }
        // 5a. Spirit Vein / Spring ground tile.
        if let Some(surf) = world.get_resource::<crate::surfaces::SurfaceMap>()
            && surf.get(apos).is_some_and(|sc| matches!(sc.kind, crate::surfaces::SurfaceKind::SpiritVein | crate::surfaces::SurfaceKind::SpiritSpring))
        {
            high_feng_shui = true;
        }
    }
    if tool_hit || near_station {
        pct += 30;
    }
    // 4. Active Tea / Aged Spirit Wine / Sandalwood Incense buff (+40%).
    if world.get::<LearnedSkills>(actor).is_some_and(|ls| ls.tea_incense_xp_turns > 0) {
        pct += 40;
    }
    pct += crate::teahouse::active_drink_xp_bonus_pct(world, actor);
    // 5. Room Feng Shui & matching Sect Peak alignment (+25% each).
    if high_feng_shui {
        pct += 25;
    }
    if world.get::<DirectPlayerControl>(actor).is_some()
        && let Some(pol) = world.get_resource::<crate::sect_politics::SectPoliticsState>()
        && pol.enrolled_faction.is_some()
        && pol.peak.dao_focus().eq_ignore_ascii_case(id.dao_domain())
    {
        pct += 25;
    }
    // 6. Nearby Mentor / Companion "Guided Insight" aura within 5 tiles (+50%).
    if let Some(apos) = world.get::<GridPos>(actor).copied() {
        let my_lv = skill_level(world, actor, id);
        let mentored = world.iter_entities().any(|er| {
            er.id() != actor
                && er.get::<Dead>().is_none()
                && er.get::<HostileAi>().is_none()
                && er.get::<GridPos>().is_some_and(|p| p.chebyshev(apos) <= 5)
                && (er.get::<CreatureKind>().is_some_and(|k| matches!(k.0.as_str(), "sect_elder" | "monastic_abbot" | "vagrant_beggar_elder" | "village_elder"))
                    || er.get::<LearnedSkills>().is_some_and(|ls| ls.level(id) > my_lv))
        });
        if mentored {
            pct += 50;
        }
    }
    // 8. Aptitude Boon/Flaw modifier hook.
    if let Some(ls) = world.get::<LearnedSkills>(actor) {
        pct += ls.aptitude_mods.get(&id).copied().unwrap_or(0) as i32;
    }
    pct.max(50) as u32
}

/// Record practice for `id` on `actor`. Applies all 8 stackable XP boosters (incl. 2× Inspiration
/// pool), awakens (`Lv 1`) or levels up to `Lv 100`, and awards milestone perks at `Lv 25/50/75/100`.
pub fn practice(world: &mut World, actor: Entity, id: SkillId, amount: u32) -> Option<u16> {
    if amount == 0 || world.get::<StableId>(actor).is_none() {
        return None;
    }
    world.get::<LearnedSkills>(actor)?;
    let mult_pct = skill_xp_multiplier_pct(world, actor, id);
    let raw_gain = amount;
    let boosted = (raw_gain as u64 * mult_pct as u64 / 100).max(1) as u32;
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    let (old_lv, leveled_to, hit_midpoint_hint) = {
        let mut skills = world.get_mut::<LearnedSkills>(actor)?;
        let insp_avail = skills.inspiration_xp;
        let final_gain = if insp_avail > 0 {
            let take = boosted.min(insp_avail);
            skills.inspiration_xp = skills.inspiration_xp.saturating_sub(take);
            boosted.saturating_add(take)
        } else {
            boosted
        };
        let entry = skills.core.entry(id).or_default();
        if entry.level >= MAX_SKILL_LEVEL {
            return None;
        }
        let start_lv = entry.level;
        let mut next_lv = None;
        let mut midpoint = false;
        entry.xp = entry.xp.saturating_add(final_gain);
        while entry.level < MAX_SKILL_LEVEL {
            let need = id.xp_for_next(entry.level);
            if entry.xp < need {
                if entry.level == 0 && !entry.hinted && entry.xp * 2 >= need {
                    entry.hinted = true;
                    midpoint = true;
                }
                break;
            }
            entry.xp -= need;
            entry.level += 1;
            next_lv = Some(entry.level);
        }
        if entry.level >= MAX_SKILL_LEVEL {
            entry.xp = 0;
        }
        (start_lv, next_lv, midpoint)
    };
    if hit_midpoint_hint && leveled_to.is_none() && is_player {
        push_log_seen(
            world,
            &[actor],
            format!("Repeated practice stirs a first spark of {} comprehension...", id.name()),
        );
    }
    if let Some(new_lv) = leveled_to {
        add_dao_points_for_skill(world, actor, id.dao_domain(), 15 * new_lv.min(20) as u32);
        let (who, _) = label(world, actor);
        let m_tag = skill_milestone_tag(new_lv).map_or(String::new(), |t| format!(" [{t}]"));
        let msg = if new_lv == 1 {
            if is_player {
                format!("Through stubborn practice, you awaken {} (Lv 1)!", id.name())
            } else {
                format!("{} awakens {} (Lv 1)!", capitalize(&who), id.name())
            }
        } else if is_player {
            format!("Your mastery of {} rises to Lv {new_lv}{m_tag}!", id.name())
        } else {
            format!("{}'s mastery of {} rises to Lv {new_lv}{m_tag}!", capitalize(&who), id.name())
        };
        push_log_seen(world, &[actor], msg);
        if is_player {
            let attr = id.persona_attr();
            if old_lv < 50 && new_lv >= 50 {
                crate::persona_stats::grow_persona_stat(world, actor, attr, 1, &format!("Master of {}", id.name()));
            }
            if old_lv < 75 && new_lv >= 75 {
                crate::persona_stats::grow_persona_stat(world, actor, attr, 2, &format!("Grandmaster of {}", id.name()));
            }
            if old_lv < 100 && new_lv >= 100 {
                if let Some(mut ls) = world.get_mut::<LearnedSkills>(actor) {
                    ls.saint_milestones.insert(id);
                }
                add_dao_points_for_skill(world, actor, id.dao_domain(), 35);
                crate::persona_stats::grow_persona_stat(world, actor, attr, 3, &format!("Dao Saint of {}", id.name()));
                let pos = world.get::<GridPos>(actor).copied().unwrap_or(GridPos::new(0, 0));
                world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(
                    pos,
                    format!("[Saint: {}]", id.name()),
                    "persona",
                );
            }
        }
    }
    leveled_to
}

/// Immediately awaken (`Lv 1`) or advance a core/unique skill up to `cap_level`.
pub fn awaken_or_boost(world: &mut World, actor: Entity, skill: SkillRef, target_min_level: u16) -> u16 {
    ensure_skill_registry(world);
    if world.get::<LearnedSkills>(actor).is_none() {
        world.entity_mut(actor).insert(LearnedSkills::default());
    }
    let cap = target_min_level.clamp(1, MAX_SKILL_LEVEL);
    match skill {
        SkillRef::Core(sid) => {
            let new_lv = {
                let mut ls = world.get_mut::<LearnedSkills>(actor).expect("inserted");
                let e = ls.core.entry(sid).or_default();
                if e.level < cap {
                    e.level = (e.level + 1).min(cap);
                    e.xp = 0;
                }
                e.level
            };
            add_dao_points_for_skill(world, actor, sid.dao_domain(), 18);
            new_lv
        }
        SkillRef::Unique(uid) => {
            let new_lv = {
                let mut ls = world.get_mut::<LearnedSkills>(actor).expect("inserted");
                let e = ls.unique.entry(uid).or_default();
                if e.level < cap {
                    e.level = (e.level + 1).min(cap);
                    e.xp = 0;
                }
                e.level
            };
            if let Some(dao) = world.resource::<SkillRegistry>().get(uid).map(|d| d.dao.clone()) {
                add_dao_points_for_skill(world, actor, &dao, 22);
            }
            new_lv
        }
    }
}

/// Deterministically populate role skills & procedural signature skills on NPCs without touching gameplay RNG.
/// Deterministic `(pri_min, pri_max, sec_min, sec_max, sig_min, sig_max)` skill bands
/// across all 19 realms (`order = 0..=18`, `MAX_SKILL_LEVEL = 100`), with a subtle stage offset.
pub fn realm_skill_bands(realm_order: u8, stage: u8) -> (u16, u16, u16, u16, u16, u16) {
    let (p0, p1, s0, s1, u0, u1) = match realm_order {
        0 => (4u16, 8u16, 2u16, 5u16, 4u16, 7u16),
        1 => (9, 14, 5, 9, 8, 12),
        2 => (14, 20, 9, 14, 12, 17),
        3 => (21, 28, 14, 20, 18, 24),
        4 => (28, 36, 20, 27, 25, 32),
        5 => (36, 44, 26, 34, 32, 40),
        6 => (44, 52, 33, 41, 40, 48),
        7 => (51, 59, 40, 48, 47, 55),
        8 => (58, 66, 46, 54, 54, 62),
        9 => (64, 72, 52, 60, 60, 68),
        10 => (70, 77, 58, 66, 66, 74),
        11 => (75, 81, 63, 71, 71, 78),
        12 => (79, 85, 67, 75, 75, 82),
        13 => (83, 88, 71, 79, 79, 85),
        14 => (86, 91, 75, 82, 82, 88),
        15 => (89, 94, 79, 86, 86, 91),
        16 => (92, 96, 83, 90, 89, 94),
        17 => (95, 98, 87, 93, 93, 97),
        _ => (97, 100, 91, 96, 96, 100),
    };
    let st_off = (stage.min(6) / 2) as u16;
    (
        (p0 + st_off).min(MAX_SKILL_LEVEL),
        (p1 + st_off).min(MAX_SKILL_LEVEL),
        (s0 + st_off).min(MAX_SKILL_LEVEL),
        (s1 + st_off).min(MAX_SKILL_LEVEL),
        (u0 + st_off).min(MAX_SKILL_LEVEL),
        (u1 + st_off).min(MAX_SKILL_LEVEL),
    )
}

/// Re-sync an NPC's skills and signature art upward after a post-spawn realm promotion.
pub fn sync_npc_skills_to_realm(world: &mut World, entity: Entity) {
    if world.get::<DirectPlayerControl>(entity).is_some() {
        return;
    }
    let cid = world
        .get::<CreatureKind>(entity)
        .map(|k| k.0.clone())
        .unwrap_or_default();
    seed_npc_skills_and_signature(world, entity, &cid);
}

pub fn seed_npc_skills_and_signature(world: &mut World, entity: Entity, creature_id: &str) {
    ensure_skill_registry(world);
    let Some(sid) = world.get::<StableId>(entity).map(|s| s.0) else { return };
    if world.get::<DirectPlayerControl>(entity).is_some()
        || matches!(creature_id, "spirit_ox_caravan_cart" | "mirror_lotus_decoy" | "yin_soul_vessel")
    {
        return;
    }
    if world.get::<LearnedSkills>(entity).is_none() {
        world.entity_mut(entity).insert(LearnedSkills::default());
    }
    let (realm_order, stage) = {
        let reg = world.resource::<crate::content::ContentRegistry>();
        match world.get::<Cultivation>(entity) {
            Some(c) => (reg.realms.get(&c.realm).map_or(0, |r| r.order), c.stage),
            None => (0, 0),
        }
    };
    let (pri_min, pri_max, sec_min, sec_max, sig_min, sig_max) =
        realm_skill_bands(realm_order.min(u8::MAX as u32) as u8, stage);
    let seed = world.resource::<WorldSeed>().0;
    let name = world.get::<DisplayName>(entity).map_or_else(|| "Elder".to_string(), |n| n.0.clone());
    let mut rng = SimRng::derive(seed ^ sid.wrapping_mul(0x9E37_79B9_7F4A_7C15), streams::SKILLS);

    let roll_range = |rng: &mut SimRng, lo: u16, hi: u16| -> u16 {
        let span = hi.saturating_sub(lo) as u32;
        (lo + rng.below(span + 1) as u16).min(MAX_SKILL_LEVEL)
    };
    let grant_core = |world: &mut World, sid_skill: SkillId, lv: u16| {
        if let Some(mut ls) = world.get_mut::<LearnedSkills>(entity) {
            let e = ls.core.entry(sid_skill).or_default();
            if e.level < lv {
                e.level = lv.min(MAX_SKILL_LEVEL);
            }
        }
    };

    let (primary, secondary, artisan_bonus, dao_hint): (&[SkillId], &[SkillId], u16, Option<&'static str>) = match creature_id {
        "sect_elder" | "law_enforcement_elder" | "sealed_ancient_cultivator" | "sect_recruiter" => (
            &[SkillId::Swordplay, SkillId::QiControl, SkillId::HeartCalm],
            &[SkillId::ArrayComprehension, SkillId::SevenStarEvasion, SkillId::MeridianTempering, SkillId::DivineVigilance],
            0,
            Some("sword"),
        ),
        "sect_disciple" | "natal_soul_avatar" | "soul_fenshen_clone" => (
            &[SkillId::Swordplay, SkillId::QiControl],
            &[SkillId::QinggongLightness, SkillId::MeridianTempering, SkillId::HeartCalm],
            0,
            Some("sword"),
        ),
        "monastic_abbot" | "monastic_disciple" => (
            &[SkillId::IronFist, SkillId::ScarBody, SkillId::HeartCalm],
            &[SkillId::Weightlifting, SkillId::MeridianTempering, SkillId::ShrineFaith, SkillId::QiControl],
            0,
            Some("fist"),
        ),
        "vagrant_beggar_elder" | "beggar_disciple" => (
            &[SkillId::SpearReach, SkillId::DrunkenSway, SkillId::Pickpocketing],
            &[SkillId::SilverTongue, SkillId::BreathStealth, SkillId::QinggongLightness, SkillId::IronFist],
            0,
            Some("fist"),
        ),
        "jackal_bandit" => {
            if realm_order == 0 {
                (
                    &[SkillId::BreathStealth, SkillId::Pickpocketing],
                    &[SkillId::HiddenWeapons, SkillId::OrganButchery],
                    0,
                    Some("sabre"),
                )
            } else {
                (
                    &[SkillId::SabreCleaving, SkillId::BreathStealth],
                    &[SkillId::Pickpocketing, SkillId::HiddenWeapons, SkillId::OrganButchery],
                    0,
                    Some("sabre"),
                )
            }
        }
        "bandit_chief" | "masked_cutthroat" | "masked_elder_assassin" | "jianghu_impostor" => (
            &[SkillId::SabreCleaving, SkillId::BreathStealth],
            &[SkillId::ScarBody, SkillId::SevenStarEvasion, SkillId::HiddenWeapons, SkillId::Pickpocketing],
            0,
            Some("sabre"),
        ),
        "militia_watchman" | "iron_badge_constable" | "six_doors_catcher" | "imperial_guard" => (
            &[SkillId::SpearReach, SkillId::SabreCleaving, SkillId::DivineVigilance],
            &[SkillId::HeavyImpact, SkillId::QinggongLightness, SkillId::QiControl],
            0,
            Some("sabre"),
        ),
        "tianbing_guard"
        | "heavenly_enforcer"
        | "censorate_inquisitor"
        | "heavenly_marshal_warden"
        | "jade_sovereign_haotian"
        | "fallen_star_monarch"
        | "astral_fiend" => (
            &[SkillId::Swordplay, SkillId::SpearReach, SkillId::QiControl, SkillId::ThunderMarrow, SkillId::ArrayComprehension],
            &[SkillId::DivineVigilance, SkillId::SevenStarEvasion, SkillId::HeartCalm, SkillId::QinggongLightness, SkillId::ShrineFaith],
            0,
            Some("thunder"),
        ),
        "heart_demon_shadow" => (
            &[SkillId::HeartCalm, SkillId::QiControl, SkillId::DreamCultivation],
            &[SkillId::Swordplay, SkillId::DivineVigilance],
            0,
            Some("soul"),
        ),
        "sword_spirit_sentinel"
        | "tribulation_lightning_spirit"
        | "nine_plume_astral_roc"
        | "primordial_jade_horn_dragon"
        | "past_self_dao_shadow"
        | "weeping_memory_phantom"
        | "karma_chain_enforcer" => (
            &[SkillId::Swordplay, SkillId::ThunderMarrow, SkillId::QiControl],
            &[SkillId::QinggongLightness, SkillId::SevenStarEvasion, SkillId::HeartCalm],
            0,
            Some("thunder"),
        ),
        "lantern_moth"
        | "bronze_spider"
        | "elder_spirit_boar"
        | "bronze_puppet"
        | "jade_automaton_puppet"
        | "star_golem_puppet"
        | "sentient_pill" => (
            &[SkillId::BreathStealth, SkillId::BeastWhispering],
            &[SkillId::PoisonStomach, SkillId::DivineVigilance],
            0,
            Some("wood"),
        ),
        "moss_jiangshi" | "corpse_king" => (
            &[SkillId::PoisonStomach, SkillId::OrganButchery, SkillId::BreathStealth],
            &[SkillId::ThunderMarrow, SkillId::HeartCalm],
            0,
            Some("earth"),
        ),
        "star_iron_void_behemoth"
        | "abyssal_nether_qilin"
        | "diyu_yin_wraith"
        | "diyu_ox_head_warden"
        | "diyu_horse_face_warden"
        | "diyu_heibai_wuchang"
        | "diyu_yama_judge"
        | "three_corpse_phantom" => (
            &[SkillId::HeavyImpact, SkillId::IronFist, SkillId::ScarBody],
            &[SkillId::Weightlifting, SkillId::ThunderMarrow, SkillId::QinggongLightness],
            0,
            Some("earth"),
        ),
        "blacksmith" => (
            &[SkillId::SpiritForging, SkillId::FurnaceTamer, SkillId::Mining],
            &[SkillId::HeavyImpact, SkillId::Appraisal],
            3,
            Some("earth"),
        ),
        "herbalist" | "physician" => (
            &[SkillId::Herbalism, SkillId::FurnaceTamer, SkillId::MeridianTempering],
            &[SkillId::PoisonStomach, SkillId::Appraisal],
            3,
            Some("wood"),
        ),
        "merchant" | "roving_caravan" => (
            &[SkillId::SilverTongue, SkillId::Appraisal],
            &[SkillId::DivineVigilance, SkillId::QinggongLightness],
            3,
            Some("water"),
        ),
        "shadow_broker" => (
            &[SkillId::SilverTongue, SkillId::Appraisal, SkillId::BreathStealth],
            &[SkillId::DivineVigilance, SkillId::HiddenWeapons, SkillId::Pickpocketing],
            3,
            Some("void"),
        ),
        "innkeeper" => (
            &[SkillId::Cooking, SkillId::SilverTongue],
            &[SkillId::Farming, SkillId::Appraisal],
            3,
            Some("fire"),
        ),
        "village_elder" => (
            &[SkillId::HeartCalm, SkillId::Appraisal, SkillId::SilverTongue],
            &[SkillId::ShrineFaith, SkillId::GuqinMusic, SkillId::QiControl],
            3,
            Some("soul"),
        ),
        _ => {
            if realm_order == 0 {
                (
                    &[SkillId::Farming, SkillId::Logging, SkillId::Cooking],
                    &[SkillId::Fishing, SkillId::Herbalism, SkillId::IronFist],
                    0,
                    Some("wood"),
                )
            } else {
                (
                    &[SkillId::Swordplay, SkillId::QiControl, SkillId::HeartCalm],
                    &[SkillId::QinggongLightness, SkillId::ScarBody, SkillId::SevenStarEvasion],
                    0,
                    Some("sword"),
                )
            }
        }
    };

    for &sk in primary {
        let bonus = if realm_order <= 4 { artisan_bonus } else { 0 };
        let lv = (roll_range(&mut rng, pri_min, pri_max) + bonus).min(MAX_SKILL_LEVEL);
        grant_core(world, sk, lv);
    }
    for &sk in secondary {
        let lv = roll_range(&mut rng, sec_min, sec_max);
        grant_core(world, sk, lv);
    }

    if let Some(d_key) = dao_hint
        && realm_order > 0
        && let Some(mut dm) = world.get_mut::<DaoMastery>(entity)
    {
        let target_pts = realm_order * 18;
        let entry = dm.daos.entry(d_key.to_string()).or_insert(0);
        if *entry < target_pts {
            *entry = target_pts;
        }
    }

    let has_sig = matches!(
        creature_id,
        "sect_elder"
            | "bandit_chief"
            | "shadow_broker"
            | "heavenly_enforcer"
            | "sealed_ancient_cultivator"
            | "monastic_abbot"
            | "vagrant_beggar_elder"
            | "law_enforcement_elder"
            | "censorate_inquisitor"
            | "heavenly_marshal_warden"
            | "jade_sovereign_haotian"
            | "fallen_star_monarch"
            | "primordial_jade_horn_dragon"
            | "nine_plume_astral_roc"
            | "star_iron_void_behemoth"
            | "abyssal_nether_qilin"
    ) || realm_order >= 5
        || world.get::<crate::dungeon::RealmGuardian>(entity).is_some()
        || world.get::<crate::nemesis::NemesisMark>(entity).is_some();

    if has_sig {
        let sig_lv = roll_range(&mut rng, sig_min, sig_max);
        let existing_uid = world
            .get::<LearnedSkills>(entity)
            .and_then(|ls| ls.unique.keys().next().copied());
        if let Some(uid) = existing_uid {
            if let Some(mut ls) = world.get_mut::<LearnedSkills>(entity)
                && let Some(prog) = ls.unique.get_mut(&uid)
                && prog.level < sig_lv
            {
                prog.level = sig_lv;
            }
        } else {
            let uid = world
                .resource_mut::<SkillRegistry>()
                .insert_generated(seed ^ sid, name, dao_hint);
            if let Some(mut ls) = world.get_mut::<LearnedSkills>(entity) {
                ls.unique.insert(uid, SkillProgress { level: sig_lv, xp: 0, hinted: true });
            }
        }
    }
}

/// First active signature skill held by `actor` (if any), for combat flavor & Divine-Sense observation.
pub fn active_unique_skill(world: &World, actor: Entity) -> Option<(u32, SkillRider, String)> {
    let reg = world.get_resource::<SkillRegistry>()?;
    let ls = world.get::<LearnedSkills>(actor)?;
    let (uid, p) = ls.unique.iter().find(|(_, p)| p.level > 0)?;
    let def = reg.get(*uid)?;
    let _ = p;
    Some((*uid, def.rider, def.name.clone()))
}

/// Record Divine-Sense combat observation when an actor sees a rival deploy a procedural unique skill.
pub fn record_unique_combat_witness(world: &mut World, observer: Entity, _user: Entity, uid: u32) {
    ensure_skill_registry(world);
    let soul_stage = world.get::<ThreePaths>(observer).map_or(0, |p| p.soul_stage);
    let vig = skill_level(world, observer, SkillId::DivineVigilance);
    if soul_stage == 0 && vig < 3 {
        return;
    }
    let already = unique_skill_level(world, observer, uid) > 0;
    if already {
        return;
    }
    let need = (5u8).saturating_sub(soul_stage.min(3)).max(2);
    let count = {
        let Some(mut ls) = world.get_mut::<LearnedSkills>(observer) else { return };
        let c = ls.witnessed.entry(uid).or_insert(0);
        *c = c.saturating_add(1);
        *c
    };
    let sname = world.resource::<SkillRegistry>().get(uid).map_or_else(|| "Secret Form".to_string(), |d| d.name.clone());
    if count >= need {
        awaken_or_boost(world, observer, SkillRef::Unique(uid), 1);
        if world.get::<DirectPlayerControl>(observer).is_some() {
            push_log(
                world,
                format!("Your Divine Sense dissects {sname} after {count} bouts, you awaken it (Lv 1)!"),
            );
        }
    } else if count == 1 && world.get::<DirectPlayerControl>(observer).is_some() {
        push_log(
            world,
            format!("Your Divine Sense traces the cadence of {sname} ({count}/{need} observations)."),
        );
    }
}

/// Fortuitous Encounters (*Qiyu*) awakening core or procedural secret skills during fateful play.
pub fn trigger_fortuitous_encounter(world: &mut World, actor: Entity, trigger: FortuitousTrigger) -> Option<String> {
    ensure_skill_registry(world);
    let sid = world.get::<StableId>(actor).map_or(0, |s| s.0);
    let key = match trigger {
        FortuitousTrigger::StormMeditation => "storm_meditation".to_string(),
        FortuitousTrigger::NearDeathSurvival => "near_death_survival".to_string(),
        FortuitousTrigger::SwordScarStele(st_sid) => format!("stele_{st_sid}"),
        FortuitousTrigger::TabletDream => "tablet_dream".to_string(),
    };
    if world.resource::<SkillRegistry>().encounters_triggered.contains(&(sid, key.clone())) {
        return None;
    }
    world.resource_mut::<SkillRegistry>().encounters_triggered.insert((sid, key));

    let seed = world.resource::<WorldSeed>().0;
    let aname = world.get::<DisplayName>(actor).map_or_else(|| "Wanderer".to_string(), |n| n.0.clone());
    let (core_pick, dao_hint, story) = match trigger {
        FortuitousTrigger::StormMeditation => (
            SkillId::ThunderMarrow,
            "thunder",
            "A fork of sky-lightning illuminates your sea of consciousness! A Fortuitous Encounter awakens",
        ),
        FortuitousTrigger::NearDeathSurvival => (
            SkillId::ScarBody,
            "fist",
            "Walking the hairline between life and death triggers a sudden martial epiphany! You grasp",
        ),
        FortuitousTrigger::SwordScarStele(_) => (
            SkillId::Swordplay,
            "sword",
            "Tracing the ancient cleft across the stele unveils an immortal intent! You comprehend",
        ),
        FortuitousTrigger::TabletDream => (
            SkillId::HeartCalm,
            "soul",
            "Past ancestor remnant-qi merges with your incense trance! A Fortuitous Encounter bestows",
        ),
    };

    awaken_or_boost(world, actor, SkillRef::Core(core_pick), 1);
    let uid = world
        .resource_mut::<SkillRegistry>()
        .insert_generated(seed ^ sid ^ 0x7171_0001, format!("Ancient {aname} Epiphany"), Some(dao_hint));
    awaken_or_boost(world, actor, SkillRef::Unique(uid), 1);
    add_dao_points_for_skill(world, actor, dao_hint, 25);

    let uname = world.resource::<SkillRegistry>().get(uid).map_or_else(|| "Secret Style".to_string(), |d| d.name.clone());
    let msg = format!("{story} {} & secret art [{uname}] (+25 {dao_hint} Dao)!", core_pick.name());
    push_log_seen(world, &[actor], msg.clone());
    Some(msg)
}

pub fn teachable_skills_for(world: &World, viewer: Entity, teacher: Entity) -> Vec<TeachableSkillView> {
    let Some(t_skills) = world.get::<LearnedSkills>(teacher) else { return Vec::new() };
    let v_skills = world.get::<LearnedSkills>(viewer);
    let reg = world.get_resource::<SkillRegistry>();
    let graph = world.resource::<SocialGraph>();
    let (Some(vid), Some(tid)) = (world.get::<StableId>(viewer).copied(), world.get::<StableId>(teacher).copied()) else {
        return Vec::new();
    };
    let rel = graph.get(tid, vid);
    let now = world.resource::<crate::systems::GameTime>().ticks;
    let fade = world.resource::<crate::content::ContentRegistry>().rules.memory_fade_ticks;
    let opinion = rel.map_or(0, |r| r.opinion(now, fade));
    let bonded_free = rel.is_some_and(|r| {
        r.bonds
            .iter()
            .any(|b| matches!(b, Bond::Friend | Bond::SwornSibling | Bond::Partner | Bond::Spouse | Bond::Master | Bond::Disciple))
    });
    let captive_extort = world.get::<CagedCaptive>(teacher).is_some()
        || crate::sealing::is_entity_trapped_by(world, teacher, vid.0);

    let mut out = Vec::new();
    for (&sid, prog) in &t_skills.core {
        if prog.level == 0 {
            continue;
        }
        let your_lv = v_skills.map_or(0, |s| s.level(sid));
        if your_lv >= prog.level {
            continue;
        }
        let (cost, note) = if captive_extort {
            (0, "Extort (-8 Karma)".to_string())
        } else if bonded_free {
            (0, "Bond (Free)".to_string())
        } else {
            let fee = (25 + (your_lv as u64 + 1) * 16 + prog.level as u64 * 6).saturating_sub((opinion.max(0) as u64).min(25));
            (fee, format!("Tuition ({fee}c)"))
        };
        out.push(TeachableSkillView {
            skill_ref: SkillRef::Core(sid),
            name: sid.name().to_string(),
            category: sid.category().label().to_string(),
            teacher_level: prog.level,
            your_level: your_lv,
            cost_copper: cost,
            access_note: note,
            is_unique: false,
        });
    }
    for (&uid, prog) in &t_skills.unique {
        if prog.level == 0 {
            continue;
        }
        let Some(def) = reg.and_then(|r| r.get(uid)) else { continue };
        let your_lv = v_skills.map_or(0, |s| s.unique_level(uid));
        if your_lv >= prog.level {
            continue;
        }
        if !captive_extort && !bonded_free && opinion < 20 {
            continue;
        }
        let (cost, note) = if captive_extort {
            (0, "Extort secret (-8 Karma)".to_string())
        } else if bonded_free {
            (0, "Bond secret (Free)".to_string())
        } else {
            let fee = 120 + def.rarity as u64 * 60;
            (fee, format!("Secret tuition ({fee}c)"))
        };
        out.push(TeachableSkillView {
            skill_ref: SkillRef::Unique(uid),
            name: format!("[Signature] {}", def.name),
            category: def.category.label().to_string(),
            teacher_level: prog.level,
            your_level: your_lv,
            cost_copper: cost,
            access_note: note,
            is_unique: true,
        });
    }
    out
}

impl crate::sim::Simulation {
    pub fn teachable_skills(&mut self, npc: Entity) -> Vec<TeachableSkillView> {
        let Some(player) = self.player() else { return Vec::new() };
        teachable_skills_for(self.world(), player, npc)
    }

    pub fn learn_skill_from_npc(&mut self, npc: Entity, skill: SkillRef) -> Result<String, String> {
        ensure_skill_registry(self.world_mut());
        let player = self.player().ok_or("No active protagonist.")?;
        if self.world().get::<Dead>(npc).is_some() {
            return Err("The dead share no pointers.".to_string());
        }
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let npos = self.world().get::<GridPos>(npc).copied().ok_or("Target is not here.")?;
        if ppos.chebyshev(npos) > 1 {
            return Err("Stand beside them to ask for pointers.".to_string());
        }
        let options = teachable_skills_for(self.world(), player, npc);
        let offer = options
            .into_iter()
            .find(|o| o.skill_ref == skill)
            .ok_or("They will not teach that skill right now (build friendship or subdue them).")?;

        let npc_sid = self.world().get::<StableId>(npc).map_or(0, |s| s.0);
        let p_sid = self.world().get::<StableId>(player).map_or(0, |s| s.0);
        let extort = self.world().get::<CagedCaptive>(npc).is_some()
            || crate::sealing::is_entity_trapped_by(self.world(), npc, p_sid);

        if extort {
            crate::cultivation::add_heart_demon(self.world_mut(), player, 4, -8);
        } else if offer.cost_copper > 0 {
            let paid = self
                .world_mut()
                .get_mut::<Wallet>(player)
                .is_some_and(|mut w| w.pay_copper_value(offer.cost_copper));
            if !paid {
                return Err(format!("Need {}c to pay for instruction.", offer.cost_copper));
            }
            if let Some(mut nw) = self.world_mut().get_mut::<Wallet>(npc) {
                nw.receive_copper_value(offer.cost_copper);
            }
        }

        let new_lv = if offer.your_level < 15 {
            awaken_or_boost(self.world_mut(), player, skill, offer.teacher_level)
        } else {
            // Above Lv.15, tuition grants a scaled 35% level-XP chunk instead of skipping 47k XP per click.
            match skill {
                SkillRef::Core(sid) => {
                    let chunk = (sid.xp_for_next(offer.your_level) * 35 / 100).max(20);
                    practice(self.world_mut(), player, sid, chunk);
                    skill_level(self.world(), player, sid)
                }
                SkillRef::Unique(uid) => {
                    let chunk = (SkillId::Swordplay.xp_for_next(offer.your_level) * 35 / 100).max(20);
                    let mut lv_out = offer.your_level;
                    if let Some(mut ls) = self.world_mut().get_mut::<LearnedSkills>(player)
                        && let Some(e) = ls.unique.get_mut(&uid)
                        && e.level < offer.teacher_level
                    {
                        e.xp = e.xp.saturating_add(chunk);
                        let need = SkillId::Swordplay.xp_for_next(e.level);
                        if e.xp >= need {
                            e.xp -= need;
                            e.level = (e.level + 1).min(offer.teacher_level);
                        }
                        lv_out = e.level;
                    }
                    lv_out
                }
            }
        };
        self.push_replay(crate::save::ReplayCommand::LearnSkillFromNpc { npc: npc_sid, skill });
        let (tname, _) = label(self.world(), npc);
        let verb = if extort { "wrest" } else { "learn" };
        let msg = format!("You {verb} {} (Lv {new_lv}) from {tname}!", offer.name);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Ponder an adjacent Sword-Scar Stele to seek a Fortuitous Encounter epiphany.
    pub fn ponder_stele(&mut self, stele: Entity) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let spos = self.world().get::<GridPos>(stele).copied().ok_or("Stele is missing.")?;
        if ppos.chebyshev(spos) > 1 {
            return Err("Step beside the Sword-Scar Stele to trace its mark.".to_string());
        }
        let st_sid = self.world().get::<StableId>(stele).map_or(0, |s| s.0);
        let Some(msg) = trigger_fortuitous_encounter(self.world_mut(), player, FortuitousTrigger::SwordScarStele(st_sid)) else {
            return Err("You have already absorbed all insight left in this stele.".to_string());
        };
        grant_inspiration(self.world_mut(), player, 250);
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_CUSTOM_ART);
        self.push_replay(crate::save::ReplayCommand::PonderStele { stele: st_sid });
        Ok(msg)
    }

    /// Play a seven-string Guqin melody (requires holding `jade_guqin_zither` or standing near a `tea_table`).
    pub fn play_guqin_melody(&mut self) -> Result<String, String> {
        self.play_guqin_melody_inner(true)
    }

    pub(crate) fn play_guqin_melody_inner(&mut self, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to sit.")?;
        let has_guqin = self.world().get::<Inventory>(player).is_some_and(|inv| {
            inv.items.iter().any(|&e| self.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "jade_guqin_zither"))
        }) || self.world().get::<Body>(player).is_some_and(|b| {
            b.equipped().any(|e| self.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "jade_guqin_zither"))
        });
        let near_tea = self.world().iter_entities().any(|er| {
            er.get::<GridPos>().is_some_and(|p| p.chebyshev(ppos) <= 2)
                && er.get::<PlacedFurniture>().is_some_and(|pf| pf.def_id == "tea_table")
        });
        if !has_guqin && !near_tea {
            return Err("Carry a Seven-String Jade Guqin or sit beside a carved tea table to play.".to_string());
        }
        let msg = trigger_guqin_effect(self.world_mut(), player);
        if record {
            self.push_replay(crate::save::ReplayCommand::PlayGuqin);
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Attempt to pickpocket copper or a small carried item from an adjacent living non-hostile NPC.
    pub fn pickpocket_npc(&mut self, target: Entity) -> Result<String, String> {
        self.pickpocket_npc_inner(target, true)
    }

    pub(crate) fn pickpocket_npc_inner(&mut self, target: Entity, record: bool) -> Result<String, String> {
        let t_sid = self.world().get::<StableId>(target).map_or(0, |s| s.0);
        if t_sid == 0 {
            return Err("Target is not here.".to_string());
        }
        self.ensure_pockets_seeded_pub(t_sid);
        let item_sid = self
            .pocket_casing_view(t_sid)
            .ok()
            .and_then(|v| v.entries.first().map(|e| e.item_sid))
            .unwrap_or(0);
        self.pickpocket_target_inner(t_sid, item_sid, record)
    }
}

/// Core reusable effect of playing the Seven-String Guqin (*GuqinMusic* life skill).
pub fn trigger_guqin_effect(world: &mut World, actor: Entity) -> String {
    let lv = skill_level(world, actor, SkillId::GuqinMusic);
    let pwr = effective_skill_power(lv);
    if let Some(mut ps) = world.get_mut::<crate::persona_stats::PersonaStats>(actor) {
        ps.sanity = ps.sanity.saturating_add(8 + (pwr / 4).min(12) as u8).min(100);
    }
    if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
        cult.heart_demon = cult.heart_demon.saturating_sub(10 + (pwr / 2) as u32);
    }
    activate_tea_incense_buff(world, actor, 120);
    grant_inspiration(world, actor, 80 + pwr as u32 * 8);
    practice(world, actor, SkillId::GuqinMusic, 4);
    let mut sonic_note = String::new();
    if lv >= 10
        && let Some(apos) = world.get::<GridPos>(actor).copied()
    {
        let my_fac = world.get::<Faction>(actor).map(|f| f.0.clone()).unwrap_or_default();
        let foes: Vec<Entity> = {
            let mut q = world.query_filtered::<(Entity, &GridPos, &Faction), (With<HostileAi>, Without<Dead>)>();
            q.iter(world)
                .filter(|(e, p, f)| *e != actor && f.0 != my_fac && p.chebyshev(apos) <= 4)
                .map(|(e, _, _)| e)
                .collect()
        };
        if !foes.is_empty() {
            let dmg = 8 + pwr * 3;
            for f in &foes {
                world.resource_mut::<crate::events::EventQueue>().push(crate::events::SimEvent::Damage {
                    target: *f,
                    source: Some(actor),
                    amount: dmg,
                });
            }
            sonic_note = format!(" Seven-Kill Sonic Chords strike {} nearby foe(s) for {dmg} damage!", foes.len());
        }
    }
    format!("Clear seven-string Guqin notes calm your Dao-heart (+Sanity, -Heart Demon, +40% Skill XP buff).{sonic_note}")
}
