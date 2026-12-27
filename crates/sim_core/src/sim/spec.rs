use crate::components::*;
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub boons: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flaws: Vec<String>,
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

/// Cultivation / Fate tier for a custom starting family member (drives Destiny cost & spawn state).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FamilyMemberTier {
    #[default]
    Mortal,
    QiCondensation,
    Foundation,
    GoldenCore,
    Poisoned,
    BloodRival,
}

impl FamilyMemberTier {
    pub const ALL: [Self; 6] = [
        Self::Mortal,
        Self::QiCondensation,
        Self::Foundation,
        Self::GoldenCore,
        Self::Poisoned,
        Self::BloodRival,
    ];

    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "qi_condensation" | "qi" => Self::QiCondensation,
            "foundation" | "foundation_establishment" => Self::Foundation,
            "golden_core" | "core_formation" | "core" => Self::GoldenCore,
            "poisoned" | "bedridden" | "sick" => Self::Poisoned,
            "blood_rival" | "rival" => Self::BloodRival,
            _ => Self::Mortal,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Mortal => "mortal",
            Self::QiCondensation => "qi_condensation",
            Self::Foundation => "foundation",
            Self::GoldenCore => "golden_core",
            Self::Poisoned => "poisoned",
            Self::BloodRival => "blood_rival",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mortal => "Ordinary Mortal Kin",
            Self::QiCondensation => "Qi Condensation Disciple",
            Self::Foundation => "Foundation Protector",
            Self::GoldenCore => "Golden Core Elder",
            Self::Poisoned => "Bedridden / Poisoned Kin",
            Self::BloodRival => "Jealous Blood-Rival",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Mortal => "Unawakened mortal relative with loyal family ties.",
            Self::QiCondensation => "Cultivating relative at early Qi Condensation.",
            Self::Foundation => "Seasoned Foundation Establishment family defender.",
            Self::GoldenCore => "Pillar Core Formation ancestor shielding your clan.",
            Self::Poisoned => "Stricken kin starting at 35% HP with clogged meridians (+2 pts).",
            Self::BloodRival => "Envious relative starting hostile to your claim (+2 pts).",
        }
    }

    /// Destiny spent delta (`+4` costs 4 pts; `-2` refunds 2 pts).
    pub fn destiny_cost(self) -> i32 {
        match self {
            Self::Mortal => 0,
            Self::QiCondensation => 1,
            Self::Foundation => 2,
            Self::GoldenCore => 4,
            Self::Poisoned | Self::BloodRival => -2,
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
    #[serde(default)]
    pub tier: FamilyMemberTier,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_seed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_override: Option<crate::portrait::PortraitOverride>,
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
            tier: FamilyMemberTier::Mortal,
            portrait_seed: None,
            portrait_override: None,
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
    pub role_tag: &'static str,
    pub description: &'static str,
    pub replace_weapon: Option<&'static str>,
    pub equip_armor: &'static [&'static str],
    pub items: &'static [&'static str],
    pub method: Option<&'static str>,
    pub starting_skills: &'static [(crate::skills::SkillId, u16)],
    pub bonus_copper: u64,
    pub bonus_rep: Option<(&'static str, i32)>,
}

pub(super) const BACKGROUNDS: [BackgroundPreset; 16] = [
    BackgroundPreset {
        id: "river_wanderer",
        name: "River Wanderer",
        role_tag: "Balanced Drifter",
        description: "A humble mortal setting out with a rusted jian, copper cash, and a warm meat bun.",
        replace_weapon: None,
        equip_armor: &[],
        items: &["copper_cash", "meat_bun"],
        method: None,
        starting_skills: &[(crate::skills::SkillId::Fishing, 2)],
        bonus_copper: 20,
        bonus_rep: None,
    },
    BackgroundPreset {
        id: "fallen_clan",
        name: "Fallen Clan Scion",
        role_tag: "Sword Lineage",
        description: "Carries a family spirit-iron jian, the Weeping Jade Sutra, and a treasured spirit stone.",
        replace_weapon: Some("spirit_iron_jian"),
        equip_armor: &[],
        items: &["weeping_jade_sutra", "spirit_stone"],
        method: None,
        starting_skills: &[(crate::skills::SkillId::Swordplay, 3)],
        bonus_copper: 0,
        bonus_rep: None,
    },
    BackgroundPreset {
        id: "herbalist_disciple",
        name: "Valley Apothecary",
        role_tag: "Alchemy & Medicine",
        description: "Wears a padded robe and packs healing pills, qi pills, meridian balm, and Breath of Renewal.",
        replace_weapon: None,
        equip_armor: &["padded_robe"],
        items: &["minor_healing_pill", "qi_gathering_pill", "meridian_mending_pill", "renewal_scroll"],
        method: None,
        starting_skills: &[(crate::skills::SkillId::Herbalism, 3), (crate::skills::SkillId::FurnaceTamer, 2)],
        bonus_copper: 15,
        bonus_rep: None,
    },
    BackgroundPreset {
        id: "rogue_swordsman",
        name: "Sword-Sect Dropout",
        role_tag: "Agile Duelist",
        description: "Wears a bamboo hat and carries scrolls of Sword Qi and Cloud Step plus a whetstone.",
        replace_weapon: None,
        equip_armor: &["bamboo_hat"],
        items: &["sword_qi_scroll", "cloud_step_scroll", "whetstone"],
        method: None,
        starting_skills: &[(crate::skills::SkillId::Swordplay, 2), (crate::skills::SkillId::QinggongLightness, 3)],
        bonus_copper: 0,
        bonus_rep: None,
    },
    BackgroundPreset {
        id: "blood_cult_escapee",
        name: "Demonic Cult Escapee",
        role_tag: "Forbidden Arts",
        description: "Trained in the forbidden Blood Furnace Art; carries flying needles and a heaven-opening pill.",
        replace_weapon: None,
        equip_armor: &[],
        items: &["blood_furnace_manual", "flying_needle", "heaven_opening_pill"],
        method: Some("blood_furnace_art"),
        starting_skills: &[(crate::skills::SkillId::HiddenWeapons, 3)],
        bonus_copper: 0,
        bonus_rep: Some(("black_wind_bandits", -15)),
    },
    BackgroundPreset {
        id: "sect_founder_heir",
        name: "Wandering Banner-Bearer",
        role_tag: "Sect Leadership",
        description: "Prepares for sect building with a padded robe, spirit stones, copper cash, and healing pills.",
        replace_weapon: None,
        equip_armor: &["padded_robe"],
        items: &["spirit_stone", "spirit_stone", "copper_cash", "minor_healing_pill"],
        method: None,
        starting_skills: &[(crate::skills::SkillId::SilverTongue, 3)],
        bonus_copper: 40,
        bonus_rep: None,
    },
    BackgroundPreset {
        id: "master_artisan",
        name: "Feng Shui Joiner",
        role_tag: "Builder & Crafter",
        description: "Seasoned town carpenter carrying seasoned planks, cut stone, forged ingots, and a workshop ticket.",
        replace_weapon: None,
        equip_armor: &["padded_robe"],
        items: &["timber_plank", "cut_stone_block", "metal_ingot", "town_furniture_ticket"],
        method: None,
        starting_skills: &[(crate::skills::SkillId::Logging, 3), (crate::skills::SkillId::Mining, 2)],
        bonus_copper: 35,
        bonus_rep: None,
    },
    BackgroundPreset {
        id: "court_scholar",
        name: "Disgraced Hanlin Scholar",
        role_tag: "Music & Intrigue",
        description: "Carries a carved guqin, silk veil, ink slips, and soul-cleansing incense from capital courts.",
        replace_weapon: None,
        equip_armor: &["silk_face_veil"],
        items: &["jade_guqin_zither", "blank_jade_slip", "soul_cleansing_incense", "copper_cash"],
        method: None,
        starting_skills: &[(crate::skills::SkillId::GuqinMusic, 3), (crate::skills::SkillId::Appraisal, 2)],
        bonus_copper: 25,
        bonus_rep: None,
    },
    BackgroundPreset {
        id: "canal_smuggler",
        name: "Night-Ferry Smuggler",
        role_tag: "Stealth & Trade",
        description: "Crosses guarded rivers by skiff with a notched dao, spirit wine, and throwing stones.",
        replace_weapon: Some("notched_dao"),
        equip_armor: &["bamboo_hat"],
        items: &["folding_spirit_skiff", "aged_spirit_wine", "throwing_stone", "copper_cash"],
        method: None,
        starting_skills: &[(crate::skills::SkillId::BreathStealth, 3), (crate::skills::SkillId::Pickpocketing, 2)],
        bonus_copper: 35,
        bonus_rep: None,
    },
    BackgroundPreset {
        id: "tomb_delver",
        name: "Grave-Ward Seeker",
        role_tag: "Arrays & Ruins",
        description: "Dares trapped basements with defensive ward flags, whetstones, and bone-knitting salve.",
        replace_weapon: None,
        equip_armor: &[],
        items: &["ward_array_flag", "bone_knitting_salve", "whetstone", "minor_healing_pill"],
        method: None,
        starting_skills: &[(crate::skills::SkillId::ArrayComprehension, 3)],
        bonus_copper: 15,
        bonus_rep: None,
    },
    BackgroundPreset {
        id: "yao_valley_orphan",
        name: "Yao-Valley Foundling",
        role_tag: "Yao Enclave Tie",
        description: "Raised by mountain spirit-beasts beneath misted bamboo; speaks softly to beasts and knows hidden trails to the Yao Court.",
        replace_weapon: None,
        equip_armor: &[],
        items: &["beast_core", "huaxing_veil_pill", "lingzhi"],
        method: None,
        starting_skills: &[(crate::skills::SkillId::BeastWhispering, 3)],
        bonus_copper: 15,
        bonus_rep: Some(("enclave_yao_court", 12)),
    },
    BackgroundPreset {
        id: "ghost_lantern_ferryman",
        name: "Yellow-Springs Ferryman",
        role_tag: "Ghost Town Tie",
        description: "Poled midnight paper-lantern skiffs past Nine-Springs Ghost Town; comfortable amid spirits, corpses, and veils.",
        replace_weapon: None,
        equip_armor: &["bamboo_hat"],
        items: &["veil_cloak_talisman", "soul_cleansing_incense", "aged_spirit_wine"],
        method: None,
        starting_skills: &[(crate::skills::SkillId::BreathStealth, 3), (crate::skills::SkillId::HeartCalm, 2)],
        bonus_copper: 20,
        bonus_rep: Some(("enclave_ghost_town", 12)),
    },
    BackgroundPreset {
        id: "mohist_tinker",
        name: "Mohist Gear-Tinker",
        role_tag: "Gear-Vault Tie",
        description: "Apprenticed beside bronze puppet-smiths in the western salt dunes; knows rune-welding and reactor ores.",
        replace_weapon: None,
        equip_armor: &[],
        items: &["spirit_iron_ore", "spirit_stone", "whetstone"],
        method: None,
        starting_skills: &[(crate::skills::SkillId::SpiritForging, 3)],
        bonus_copper: 25,
        bonus_rep: Some(("enclave_mohist_vault", 12)),
    },
    BackgroundPreset {
        id: "sword_tomb_sweeper",
        name: "Sword-Mound Caretaker",
        role_tag: "Sword Mound Tie",
        description: "Swept fallen blades along the humming Sword-Mound ridge; attuned to ancient Qi Ling sword intents.",
        replace_weapon: Some("spirit_iron_jian"),
        equip_armor: &[],
        items: &["whetstone", "spirit_iron_ore"],
        method: None,
        starting_skills: &[(crate::skills::SkillId::Swordplay, 3), (crate::skills::SkillId::Appraisal, 2)],
        bonus_copper: 10,
        bonus_rep: Some(("enclave_sword_mound", 12)),
    },
    BackgroundPreset {
        id: "shrine_incense_acolyte",
        name: "Mountain-Shrine Acolyte",
        role_tag: "Banyan Grove Tie",
        description: "Tended morning incense and spirit herbs beneath an ancient banyan deity; favored by benevolent flora spirits.",
        replace_weapon: None,
        equip_armor: &["padded_robe"],
        items: &["lingzhi", "soul_cleansing_incense", "minor_healing_pill"],
        method: None,
        starting_skills: &[(crate::skills::SkillId::ShrineFaith, 3), (crate::skills::SkillId::Herbalism, 2)],
        bonus_copper: 20,
        bonus_rep: Some(("enclave_banyan_grove", 12)),
    },
    BackgroundPreset {
        id: "frontier_biaoju_rider",
        name: "Iron-Tally Escort Rider",
        role_tag: "Road Veteran",
        description: "Guarded merchant salt trains through outlaw ridges; starts with saber mastery, guild rapport, and honest silver.",
        replace_weapon: Some("notched_dao"),
        equip_armor: &["padded_robe"],
        items: &["minor_healing_pill", "meat_bun", "whetstone"],
        method: None,
        starting_skills: &[(crate::skills::SkillId::SabreCleaving, 3)],
        bonus_copper: 60,
        bonus_rep: Some(("emerald_market", 15)),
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
    /// Optional world-density multipliers (`60..=220%`; `100/100/100` preserves exact default RNG).
    #[serde(default)]
    pub density: crate::worldgen::WorldGenDensity,
    /// Optional custom player-designed Year-0 / scheduled sects woven through pre-game history.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_sects: Vec<crate::world_history::CustomSectSpec>,
    /// Optional Overworld `(x, y)` chosen in Stage 5 World Forge for a raw Sect Mode frontier start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sect_start_xy: Option<(i32, i32)>,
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
            density: crate::worldgen::WorldGenDensity::default(),
            custom_sects: Vec::new(),
            sect_start_xy: None,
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
