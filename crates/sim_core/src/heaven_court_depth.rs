//! Phase 9A (`v0.5.30`): Full-Scale Immortal Continents, 16 Mystical Bloodline Clans,
//! Live Planar Laws, Immigrant Ascendant Quota & Pool Arrivals, 2x2 Apex Immortal Bosses,
//! Six-Ministry Lower-World Powers, 2-Stage Celestial Exam, Censorate Lord Dossiers,
//! Fengshen Kin Appointments, Grounded Mortal Faith Shrines (Xianghuo), Avatar vs True-Body
//! Descent, Yaochi/Bagua Heist Map, and 3-Stage Lingxiao Throne Usurpation Gauntlet.

use crate::components::*;
use crate::content::{ContentRegistry, FactionGoal};
use crate::diyu_celestial::{CelestialDiyuState, ImmortalPlaneLaw};
use crate::dungeon::Dungeon;
use crate::family::ClanState;
use crate::fov::TileSet;
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::immortal::{ImmortalState, PlaneSnapshot};
use crate::overworld_map;
use crate::rng::{SimRng, streams};
use crate::save::{EntitySave, ReplayCommand, save_entity, spawn_entities};
use crate::sim::{ActiveBiome, Simulation, ZoneName};
use crate::surfaces::SurfaceMap;
use crate::systems::{GameTime, PlayerVision, TICKS_PER_DAY, push_log};
use crate::world_sim::{
    BackgroundNpc, ChronicleEntry, FactionState, OverworldSite, SiteKind, SiteSnapshot, WorldState,
};
use crate::worldgen::{
    ContinentSize, OverworldGrid, OverworldTerrain, RoadPathScratch, carve_overworld_road,
    refresh_site_footprints,
};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Static template for one of the 16 Mystical Immortal Bloodline Clans & Sovereign Powers
/// (4 per Immortal plane). Stored in code rather than `mods/core/factions.toml` so they never
/// pollute the Mortal Jianghu worldgen roster.
#[derive(Debug, Clone, Copy)]
pub struct ImmortalClanTemplate {
    pub id: &'static str,
    pub name: &'static str,
    pub plane_id: &'static str,
    pub goal: FactionGoal,
    pub hq_name: &'static str,
    pub hq_biome: &'static str,
    pub satellite_name: Option<&'static str>,
    pub base_power: i32,
    pub base_wealth: i32,
    pub color: [u8; 3],
    pub heritage_id: &'static str,
    pub heritage_name: &'static str,
    pub heritage_desc: &'static str,
    pub hp_bonus: i32,
    pub dmg_bonus: i32,
    pub armor_bonus: i32,
    pub speed_bonus: i32,
}

pub const IMMORTAL_CLANS: &[ImmortalClanTemplate] = &[
    // --- Jade Cloud Lower Heaven (4) ---
    ImmortalClanTemplate {
        id: "imm_clan_phoenix_zhuque",
        name: "Vermilion Phoenix Clan (Zhuque)",
        plane_id: "jade_cloud_heaven",
        goal: FactionGoal::Dominate,
        hq_name: "Cinnabar Phoenix Caldera",
        hq_biome: "jade_cloud_terrace",
        satellite_name: Some("Ember-Plume Aerie"),
        base_power: 138,
        base_wealth: 145,
        color: [238, 94, 72],
        heritage_id: "phoenix_nirvana_flame",
        heritage_name: "Phoenix Nirvana Flame",
        heritage_desc: "+100 HP, +8 ATK, auto-revive once per 14 days at 45% HP.",
        hp_bonus: 100,
        dmg_bonus: 8,
        armor_bonus: 2,
        speed_bonus: 4,
    },
    ImmortalClanTemplate {
        id: "imm_clan_taiyi_sword",
        name: "Taiyi Primordial Sword Clan",
        plane_id: "jade_cloud_heaven",
        goal: FactionGoal::RighteousOrder,
        hq_name: "Taiyi Cloud-Edge Peak",
        hq_biome: "jade_cloud_terrace",
        satellite_name: Some("Sword-Wash Terrace"),
        base_power: 144,
        base_wealth: 120,
        color: [108, 212, 244],
        heritage_id: "taiyi_primordial_edge",
        heritage_name: "Taiyi Primordial Edge",
        heritage_desc: "+14 ATK, +6 Speed, sharpens immortal sword-qi.",
        hp_bonus: 40,
        dmg_bonus: 14,
        armor_bonus: 0,
        speed_bonus: 6,
    },
    ImmortalClanTemplate {
        id: "imm_clan_jade_crane_pill",
        name: "Jade-Crane Pill Sovereign Hall",
        plane_id: "jade_cloud_heaven",
        goal: FactionGoal::WealthAndTrade,
        hq_name: "White-Crane Alchemy Spire",
        hq_biome: "jade_cloud_terrace",
        satellite_name: Some("Dew-Drop Herb Garden"),
        base_power: 112,
        base_wealth: 178,
        color: [122, 224, 168],
        heritage_id: "crane_longevity_marrow",
        heritage_name: "Crane Longevity Marrow",
        heritage_desc: "+120 HP, +4 Armor, steadies pill furnaces and qi vessels.",
        hp_bonus: 120,
        dmg_bonus: 2,
        armor_bonus: 4,
        speed_bonus: 2,
    },
    ImmortalClanTemplate {
        id: "imm_clan_cloud_kirin_court",
        name: "Auspicious Cloud-Qilin House",
        plane_id: "jade_cloud_heaven",
        goal: FactionGoal::SecludedDao,
        hq_name: "Nine-Mist Qilin Sanctuary",
        hq_biome: "jade_cloud_terrace",
        satellite_name: Some("Rainbow-Ford Market"),
        base_power: 126,
        base_wealth: 138,
        color: [244, 212, 118],
        heritage_id: "qilin_auspicious_step",
        heritage_name: "Qilin Auspicious Step",
        heritage_desc: "+60 HP, +8 Speed, +3 Armor across cloud highways.",
        hp_bonus: 60,
        dmg_bonus: 4,
        armor_bonus: 3,
        speed_bonus: 8,
    },
    // --- Shattered Star Battlefield (4) ---
    ImmortalClanTemplate {
        id: "imm_clan_star_forger_titan",
        name: "Star-Forger Titan Clan",
        plane_id: "star_iron_battlefield",
        goal: FactionGoal::Dominate,
        hq_name: "Star-Anvil Titan Bastion",
        hq_biome: "star_iron_warfront",
        satellite_name: Some("Meteor-Ore Foundry"),
        base_power: 152,
        base_wealth: 132,
        color: [216, 152, 92],
        heritage_id: "titan_star_bone",
        heritage_name: "Titan Star-Bone Frame",
        heritage_desc: "+150 HP, +10 Armor against gravity and sky-thunder.",
        hp_bonus: 150,
        dmg_bonus: 6,
        armor_bonus: 10,
        speed_bonus: 0,
    },
    ImmortalClanTemplate {
        id: "imm_clan_white_tiger_slaughter",
        name: "White-Tiger Slaughter Hall",
        plane_id: "star_iron_battlefield",
        goal: FactionGoal::Plunder,
        hq_name: "Baihu Fang Citadel",
        hq_biome: "star_iron_warfront",
        satellite_name: Some("Iron-Gale Outpost"),
        base_power: 148,
        base_wealth: 118,
        color: [232, 224, 214],
        heritage_id: "baihu_metal_slaughter",
        heritage_name: "Baihu Slaughter Intent",
        heritage_desc: "+18 ATK, +4 Speed, sharpens metal-element killing edge.",
        hp_bonus: 40,
        dmg_bonus: 18,
        armor_bonus: 2,
        speed_bonus: 4,
    },
    ImmortalClanTemplate {
        id: "imm_clan_broken_dipper_swords",
        name: "Broken-Dipper Astral Order",
        plane_id: "star_iron_battlefield",
        goal: FactionGoal::RighteousOrder,
        hq_name: "Seventh-Star Sword Wall",
        hq_biome: "star_iron_warfront",
        satellite_name: Some("Astral-Vigil Watch"),
        base_power: 134,
        base_wealth: 110,
        color: [148, 168, 240],
        heritage_id: "dipper_starlight_ward",
        heritage_name: "Dipper Starlight Ward",
        heritage_desc: "+80 HP, +6 ATK, +6 Armor in starfield skirmishes.",
        hp_bonus: 80,
        dmg_bonus: 6,
        armor_bonus: 6,
        speed_bonus: 2,
    },
    ImmortalClanTemplate {
        id: "imm_clan_void_roc_raiders",
        name: "Void-Wing Roc Dominion",
        plane_id: "star_iron_battlefield",
        goal: FactionGoal::Plunder,
        hq_name: "Rift-Feather Roost",
        hq_biome: "star_iron_warfront",
        satellite_name: Some("Tempest-Salvage Dock"),
        base_power: 130,
        base_wealth: 142,
        color: [244, 184, 72],
        heritage_id: "roc_gale_wings",
        heritage_name: "Roc Gale Wings",
        heritage_desc: "+12 Speed, +8 ATK for overwhelming void-sea pursuit.",
        hp_bonus: 35,
        dmg_bonus: 8,
        armor_bonus: 1,
        speed_bonus: 12,
    },
    // --- Eternal-Night Nether Heaven (4) ---
    ImmortalClanTemplate {
        id: "imm_clan_nine_tail_fox",
        name: "Nine-Tailed Mirage Fox Court",
        plane_id: "eternal_night_nether_heaven",
        goal: FactionGoal::WealthAndTrade,
        hq_name: "Moon-Veil Fox Palace",
        hq_biome: "nether_moon_dominion",
        satellite_name: Some("Phantom-Lantern Bazaar"),
        base_power: 132,
        base_wealth: 168,
        color: [222, 128, 206],
        heritage_id: "mirage_fox_soul_charm",
        heritage_name: "Mirage Fox Soul-Charm",
        heritage_desc: "+70 HP, +10 Speed, +6 ATK with lunar illusion art.",
        hp_bonus: 70,
        dmg_bonus: 6,
        armor_bonus: 2,
        speed_bonus: 10,
    },
    ImmortalClanTemplate {
        id: "imm_clan_abyssal_kunpeng",
        name: "Abyssal Kunpeng & Gu Cult",
        plane_id: "eternal_night_nether_heaven",
        goal: FactionGoal::Dominate,
        hq_name: "North-Sea Kunpeng Trench",
        hq_biome: "nether_moon_dominion",
        satellite_name: Some("Myriad-Venom Quay"),
        base_power: 150,
        base_wealth: 140,
        color: [86, 178, 198],
        heritage_id: "kunpeng_abyss_swallow",
        heritage_name: "Kunpeng Abyssal Maw",
        heritage_desc: "+130 HP, +10 ATK, +5 Armor from northern sea qi.",
        hp_bonus: 130,
        dmg_bonus: 10,
        armor_bonus: 5,
        speed_bonus: 3,
    },
    ImmortalClanTemplate {
        id: "imm_clan_eclipse_yao_kingdom",
        name: "Ten-Thousand-Yao Eclipse Throne",
        plane_id: "eternal_night_nether_heaven",
        goal: FactionGoal::Dominate,
        hq_name: "Black-Sun Demon Capital",
        hq_biome: "nether_moon_dominion",
        satellite_name: Some("Bone-Scroll Archive"),
        base_power: 154,
        base_wealth: 136,
        color: [168, 86, 152],
        heritage_id: "eclipse_yao_sovereignty",
        heritage_name: "Eclipse Yao Sovereignty",
        heritage_desc: "+90 HP, +12 ATK, +4 Armor beneath perpetual night.",
        hp_bonus: 90,
        dmg_bonus: 12,
        armor_bonus: 4,
        speed_bonus: 2,
    },
    ImmortalClanTemplate {
        id: "imm_clan_black_tortoise_house",
        name: "Black-Tortoise Longevity House",
        plane_id: "eternal_night_nether_heaven",
        goal: FactionGoal::SecludedDao,
        hq_name: "Xuanwu Stillwater Citadel",
        hq_biome: "nether_moon_dominion",
        satellite_name: Some("Cold-Spring Crypt"),
        base_power: 128,
        base_wealth: 124,
        color: [98, 138, 186],
        heritage_id: "xuanwu_iron_shell",
        heritage_name: "Xuanwu Iron Shell",
        heritage_desc: "+180 HP, +12 Armor of unyielding dark water.",
        hp_bonus: 180,
        dmg_bonus: 0,
        armor_bonus: 12,
        speed_bonus: 0,
    },
    // --- Empyrean Jade Capital (4) ---
    ImmortalClanTemplate {
        id: "imm_clan_azure_dragon_imperial",
        name: "Azure Dragon Imperial Lineage",
        plane_id: "empyrean_court_capital",
        goal: FactionGoal::RighteousOrder,
        hq_name: "Qinglong Zenith Citadel",
        hq_biome: "empyrean_palace",
        satellite_name: Some("Dragon-Gate Pier"),
        base_power: 162,
        base_wealth: 175,
        color: [68, 206, 198],
        heritage_id: "qinglong_imperial_scale",
        heritage_name: "Qinglong Imperial Scale",
        heritage_desc: "+140 HP, +12 ATK, +8 Armor of dragon royalty.",
        hp_bonus: 140,
        dmg_bonus: 12,
        armor_bonus: 8,
        speed_bonus: 4,
    },
    ImmortalClanTemplate {
        id: "imm_clan_golden_crow_solar",
        name: "Golden-Crow Solar Dynasty",
        plane_id: "empyrean_court_capital",
        goal: FactionGoal::Dominate,
        hq_name: "Fusang Nine-Sun Hall",
        hq_biome: "empyrean_palace",
        satellite_name: Some("Dawn-Mirror Observatory"),
        base_power: 158,
        base_wealth: 162,
        color: [250, 204, 78],
        heritage_id: "golden_crow_solar_flare",
        heritage_name: "Golden-Crow Solar Flare",
        heritage_desc: "+16 ATK, +80 HP, +6 Speed of zenith solar flame.",
        hp_bonus: 80,
        dmg_bonus: 16,
        armor_bonus: 2,
        speed_bonus: 6,
    },
    ImmortalClanTemplate {
        id: "imm_clan_yaochi_immortal_court",
        name: "Yaochi Lotus Matriarchate",
        plane_id: "empyrean_court_capital",
        goal: FactionGoal::SecludedDao,
        hq_name: "Jade-Pond Peach Pavilion",
        hq_biome: "empyrean_palace",
        satellite_name: Some("Nectar-Cloud Vineyard"),
        base_power: 136,
        base_wealth: 184,
        color: [242, 168, 188],
        heritage_id: "yaochi_peach_vitality",
        heritage_name: "Yaochi Peach Vitality",
        heritage_desc: "+160 HP, +6 Armor, +4 Speed of orchard grace.",
        hp_bonus: 160,
        dmg_bonus: 4,
        armor_bonus: 6,
        speed_bonus: 4,
    },
    ImmortalClanTemplate {
        id: "imm_clan_violet_thunder_house",
        name: "Violet-Thunder Heavenly House",
        plane_id: "empyrean_court_capital",
        goal: FactionGoal::RighteousOrder,
        hq_name: "Ziwei Thunder Keep",
        hq_biome: "empyrean_palace",
        satellite_name: Some("Tribulation-Drum Tower"),
        base_power: 146,
        base_wealth: 144,
        color: [176, 124, 240],
        heritage_id: "ziwei_decree_thunder",
        heritage_name: "Ziwei Decree Thunder",
        heritage_desc: "+14 ATK, +6 Armor, +60 HP of imperial lightning.",
        hp_bonus: 60,
        dmg_bonus: 14,
        armor_bonus: 6,
        speed_bonus: 2,
    },
];

pub fn immortal_clan_template(fid: &str) -> Option<&'static ImmortalClanTemplate> {
    IMMORTAL_CLANS.iter().find(|t| t.id == fid)
}

pub fn clans_for_plane(world_id: &str) -> Vec<&'static ImmortalClanTemplate> {
    IMMORTAL_CLANS.iter().filter(|t| t.plane_id == world_id).collect()
}

pub const CELESTIAL_DISPUTATIONS: &[(&str, [&str; 3], u8)] = &[
    (
        "What binds a True Immortal's aperture against the Void?",
        [
            "Pure Dao-heart harmony and living karma",
            "Hoarded mortal copper coins alone",
            "Forgetting all cultivation scriptures",
        ],
        0,
    ),
    (
        "When mortal incense fails a celestial fiefdom, what should the Ministry weigh first?",
        [
            "Abandoning the lower world to drought",
            "Restoring the earth vein and answering prayers",
            "Doubling the Feisheng jade tax immediately",
        ],
        1,
    ),
    (
        "Which force crowns the Thirty-Third Empyrean Decree?",
        [
            "Unchecked pill toxicity",
            "Silent fear of mortal kings",
            "Unity of Heaven, Earth, and Sovereign Mandate",
        ],
        2,
    ),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoolArrivalEntry {
    pub id: u64,
    pub name: String,
    pub relation: String,
    pub is_nemesis: bool,
    pub resolved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CourtLordDossier {
    pub lord_name: String,
    pub office_id: String,
    pub ministry: String,
    pub scandal: String,
    pub inspected: bool,
    pub extorted: bool,
    pub impeached: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FengshenAppointment {
    pub office_id: String,
    pub appointee_name: String,
    pub relation: String,
    pub daily_merit_bonus: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MortalFaithShrine {
    pub site_id: u16,
    pub site_name: String,
    pub devotees: u32,
    pub crisis: Option<String>,
    pub consecrated_day: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MortalDescentMode {
    #[default]
    None,
    LowerRealmAvatar {
        saved_realm: String,
        saved_stage: u8,
        saved_method: Option<String>,
    },
    TrueBodyUnsuppressed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CelestialRaidKind {
    YaochiBaguaHeist,
    LingxiaoThroneGauntlet,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CelestialRaidState {
    pub kind: CelestialRaidKind,
    pub stage: u8,
    pub loot_taken: u32,
    pub return_world: String,
    #[serde(default)]
    pub return_pos: Option<GridPos>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClanTrialState {
    pub clan_id: String,
    pub guardian_sid: Option<u64>,
    pub started_day: u32,
    pub completed: bool,
}

#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HeavenCourtDepthState {
    pub mortal_continent_size: ContinentSize,
    pub planar_quota_due_day: u32,
    pub planar_quota_paid: u32,
    pub planar_quota_defied: u32,
    pub quota_enforcer_heat: i32,
    pub claimed_heritages: Vec<String>,
    pub phoenix_nirvana_ready: bool,
    pub phoenix_nirvana_cd_day: u32,
    pub apex_bosses_slain: Vec<String>,
    pub pool_arrivals: Vec<PoolArrivalEntry>,
    pub exam_stage: u8,
    pub exam_question_idx: u8,
    pub exam_score: u8,
    pub exam_duel_sid: Option<u64>,
    pub lord_dossiers: Vec<CourtLordDossier>,
    pub fengshen_appointments: Vec<FengshenAppointment>,
    pub faith_shrines: Vec<MortalFaithShrine>,
    pub faith_shield_hp: i32,
    pub faith_shield_max: i32,
    pub descent_mode: MortalDescentMode,
    pub rejection_lightning_day: u32,
    pub rejection_strikes: u32,
    pub active_raid: Option<CelestialRaidState>,
    pub raid_return_snap: Option<PlaneSnapshot>,
    pub last_law_tick_day: u32,
    pub yaochi_heists_won: u32,
    pub lingxiao_gauntlet_stage: u8,
    pub sovereign_crowned: bool,
    pub active_clan_trial: Option<ClanTrialState>,
    pub completed_clan_trials: Vec<String>,
    pub immortal_branch_sect_plane: Option<String>,
    pub relayed_mortal_roster: Vec<String>,
    pub field_ledger_raids_done: Vec<u8>,
}

impl Default for HeavenCourtDepthState {
    fn default() -> Self {
        Self {
            mortal_continent_size: ContinentSize::Continental,
            planar_quota_due_day: 30,
            planar_quota_paid: 0,
            planar_quota_defied: 0,
            quota_enforcer_heat: 0,
            claimed_heritages: Vec::new(),
            phoenix_nirvana_ready: false,
            phoenix_nirvana_cd_day: 0,
            apex_bosses_slain: Vec::new(),
            pool_arrivals: Vec::new(),
            exam_stage: 0,
            exam_question_idx: 0,
            exam_score: 0,
            exam_duel_sid: None,
            lord_dossiers: vec![
                CourtLordDossier {
                    lord_name: "Star-Ledger Lord Cui".to_string(),
                    office_id: "jade_ledger_scribe".to_string(),
                    ministry: "Ministry of Celestial Works".to_string(),
                    scandal: "Skims Feisheng jade tribute from outer Ascension Pools.".to_string(),
                    inspected: false,
                    extorted: false,
                    impeached: false,
                },
                CourtLordDossier {
                    lord_name: "General Bo of the West Gate".to_string(),
                    office_id: "astral_banner_captain".to_string(),
                    ministry: "Ministry of Punishments & War".to_string(),
                    scandal: "Sells imperial thunder-spears to Void Rebel brokers.".to_string(),
                    inspected: false,
                    extorted: false,
                    impeached: false,
                },
                CourtLordDossier {
                    lord_name: "Thunder Lord Wen".to_string(),
                    office_id: "thunder_ministry_lord".to_string(),
                    ministry: "Ministry of Thunder".to_string(),
                    scandal: "Rigs mortal tribulation lightning for wealthy lower-world clans.".to_string(),
                    inspected: false,
                    extorted: false,
                    impeached: false,
                },
            ],
            fengshen_appointments: Vec::new(),
            faith_shrines: Vec::new(),
            faith_shield_hp: 0,
            faith_shield_max: 0,
            descent_mode: MortalDescentMode::None,
            rejection_lightning_day: 0,
            rejection_strikes: 0,
            active_raid: None,
            raid_return_snap: None,
            last_law_tick_day: 0,
            yaochi_heists_won: 0,
            lingxiao_gauntlet_stage: 0,
            sovereign_crowned: false,
            active_clan_trial: None,
            completed_clan_trials: Vec::new(),
            immortal_branch_sect_plane: None,
            relayed_mortal_roster: Vec::new(),
            field_ledger_raids_done: Vec::new(),
        }
    }
}

/// Plane-flavored Clan Treasury catalog priced in Immortal Spirit Jade.
/// Each tuple is `(item_id, display_label, jade_cost)`.
pub fn clan_treasury_catalog(clan_id: &str) -> &'static [(&'static str, &'static str, u64)] {
    match clan_id {
        "imm_clan_phoenix_zhuque" | "imm_clan_jade_crane_pill" => &[
            ("phoenix_nirvana_manual", "Zhuque Nirvana Scripture", 2),
            ("phoenix_plume_reagent", "Immortal Phoenix Plume", 1),
            ("phoenix_plume_fan", "Vermilion Phoenix-Plume Fan", 3),
        ],
        "imm_clan_taiyi_sword" | "imm_clan_cloud_kirin_court" => &[
            ("taiyi_sword_manual", "Taiyi Primordial Sword Slips", 2),
            ("celestial_dao_fruit", "Celestial Dao Fruit", 1),
            ("nine_heavens_immortal_jian", "Nine-Heavens Immortal Jian", 3),
        ],
        "imm_clan_star_forger_titan" | "imm_clan_broken_dipper_swords" => &[
            ("star_titan_manual", "Star-Forger Titan Sutra", 2),
            ("heavenfall_star_iron", "Heavenfall Star Iron", 1),
            ("empyrean_cloud_armor", "Empyrean Cloud Armor", 3),
        ],
        "imm_clan_white_tiger_slaughter" | "imm_clan_void_roc_raiders" => &[
            ("baihu_slaughter_manual", "Baihu Astral Slaughter Slips", 2),
            ("heavenfall_star_iron", "Heavenfall Star Iron", 1),
            ("marshal_heaven_halberd", "Marshal Heaven Halberd", 3),
        ],
        "imm_clan_nine_tail_fox"
        | "imm_clan_abyssal_kunpeng"
        | "imm_clan_eclipse_yao_kingdom"
        | "imm_clan_black_tortoise_house" => &[
            ("nether_moon_manual", "Nether-Moon Mirage Canon", 2),
            ("nether_jade_shard", "Nether Moon Jade Shard", 1),
            ("nether_shatter_dao", "Nether-Shatter Dao", 3),
        ],
        _ => &[
            ("qinglong_empyrean_manual", "Qinglong Empyrean Scroll", 2),
            ("celestial_dao_fruit", "Celestial Dao Fruit", 1),
            ("nine_turn_celestial_elixir", "Nine-Turn Celestial Elixir", 3),
        ],
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeavenCourtAction {
    PayFeishengJadeQuota,
    DefyFeishengQuota,
    SpawnAscensionPoolArrivals,
    RecruitPoolKin(u64),
    ConfrontPoolNemesis(u64),
    SpawnPlanarApexBoss,
    ClaimClanHeritage(String),
    StartClanBloodlineTrial(String),
    CompleteClanBloodlineTrial,
    BuyClanTreasuryItem { clan_id: String, item_idx: u8 },
    StartTwoStageCelestialExam,
    AnswerCelestialDisputation(u8),
    CompleteExamDuel,
    MinistryExtinctionThunder(String),
    MinistryAlterMortalVein { province_idx: u8, bless: bool },
    MinistrySummonTianbing,
    CensorInspectDossier(u8),
    CensorExtortLord(u8),
    CensorImpeachAndSeizeOffice(u8),
    StartCensorateFieldRaid(u8),
    AppointFengshenKin { office_id: String, kin_idx: usize },
    ConsecrateMortalSiteShrine(u16),
    CastShrineMiracle { site_id: u16, kind: u8 },
    SpendXianghuoPower(u8),
    DescendToMortalJianghu { as_avatar: bool },
    AscendBackFromMortalVisit,
    EnterYaochiBaguaHeistMap,
    LootCelestialVaultFixture,
    EnterLingxiaoThroneGauntlet,
    ExitCelestialRaidMap,
    FoundImmortalBranchSect { name: Option<String> },
    PullMortalRosterUpward,
}

pub fn infer_continent_size(grid: &OverworldGrid) -> ContinentSize {
    match grid.width() {
        0..=120 => ContinentSize::Compact,
        121..=250 => ContinentSize::Continental,
        251..=350 => ContinentSize::Grand,
        _ => ContinentSize::Mythic,
    }
}

pub fn apex_boss_id_for_world(world_id: &str) -> &'static str {
    match world_id {
        "star_iron_battlefield" => "star_iron_void_behemoth",
        "eternal_night_nether_heaven" => "abyssal_nether_qilin",
        "empyrean_court_capital" => "primordial_jade_horn_dragon",
        _ => "nine_plume_astral_roc",
    }
}

fn terrain_for_plane(world_id: &str, x: i32, y: i32, w: i32, h: i32, seed: u64) -> OverworldTerrain {
    use OverworldTerrain as T;
    if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
        return T::HighPeaks;
    }
    let nx = x as f32 / w.max(1) as f32;
    let ny = y as f32 / h.max(1) as f32;
    let edge = nx.min(1.0 - nx).min(ny.min(1.0 - ny));
    let mut hv = seed
        ^ (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    hv = (hv ^ (hv >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    hv ^= hv >> 27;
    let wave = ((x as f32 * 0.08 + y as f32 * 0.05 + (seed % 17) as f32).sin()
        + (y as f32 * 0.09 - x as f32 * 0.04).cos())
        * 0.5;
    let r = (hv & 1023) as i32;
    if edge < 0.045 && r < 420 {
        return T::DeepWater;
    }
    match world_id {
        "jade_cloud_heaven" => {
            if wave > 0.58 {
                T::SpiritValley
            } else if wave < -0.62 {
                if r < 300 { T::SnowPeaks } else { T::HighPeaks }
            } else if wave > 0.25 && r < 260 {
                T::BambooForest
            } else if r < 65 {
                T::River
            } else if r < 180 {
                T::Hills
            } else {
                T::Plains
            }
        }
        "star_iron_battlefield" => {
            if wave > 0.52 {
                T::Hills
            } else if wave < -0.58 {
                T::HighPeaks
            } else if r < 80 {
                T::DeepWater
            } else if r < 190 {
                T::SpiritValley
            } else {
                T::Plains
            }
        }
        "eternal_night_nether_heaven" => {
            if wave > 0.45 {
                T::SpiritMarsh
            } else if wave < -0.55 {
                T::BambooForest
            } else if r < 95 {
                T::River
            } else if r < 170 {
                T::HighPeaks
            } else {
                T::Plains
            }
        }
        _ => {
            if wave > 0.52 {
                T::SpiritValley
            } else if wave < -0.66 {
                T::SnowPeaks
            } else if r < 90 {
                T::River
            } else if r < 210 {
                T::Hills
            } else {
                T::Plains
            }
        }
    }
}

/// Build a full `ContinentSize`-matched Immortal Overworld with 1 primary Citadel,
/// 4 multi-tile Mystical Clan HQs + satellites, connected spirit-highways, 24+ Immortal NPCs,
/// and seeded roving parties. Generated lazily on first arrival so New Game cost stays 0 ms.
pub fn build_full_immortal_continent(
    seed: u64,
    world_id: &str,
    reg: &ContentRegistry,
    size: ContinentSize,
) -> WorldState {
    let wdef = &reg.worlds[world_id];
    let plane_seed = seed ^ ((wdef.time_ratio as u64 + 19).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let mut rng = SimRng::derive(plane_seed, streams::WORLD_SIM + 901);
    let (w, h) = size.dimensions();

    let mut rows = Vec::with_capacity(h as usize);
    for y in 0..h {
        let mut row = String::with_capacity(w as usize);
        for x in 0..w {
            row.push(terrain_for_plane(world_id, x, y, w, h, plane_seed).code());
        }
        rows.push(row);
    }
    let mut grid = OverworldGrid { rows };

    // Register base court factions + 4 mystical clans for this plane.
    let mut factions = BTreeMap::new();
    for fid in &wdef.factions {
        if let Some(f) = reg.factions.get(fid) {
            let mut grudges = BTreeMap::new();
            for r in &f.rivals {
                grudges.insert(r.clone(), 45);
            }
            factions.insert(
                f.id.clone(),
                FactionState {
                    id: f.id.clone(),
                    name: f.name.clone(),
                    goal: f.goal,
                    power: f.initial_power,
                    wealth: f.initial_wealth,
                    grudges,
                    wars: BTreeSet::new(),
                },
            );
        }
    }
    let plane_clans = clans_for_plane(world_id);
    for tpl in &plane_clans {
        factions.insert(
            tpl.id.to_string(),
            FactionState {
                id: tpl.id.to_string(),
                name: tpl.name.to_string(),
                goal: tpl.goal,
                power: tpl.base_power,
                wealth: tpl.base_wealth,
                grudges: BTreeMap::new(),
                wars: BTreeSet::new(),
            },
        );
    }

    let cx = w / 2;
    let cy = h / 2;
    let mut sites = Vec::new();
    let mut next_site_id = 0u16;

    // 1. Central primary citadel / Ascension Hub.
    let primary_biome = wdef
        .biomes
        .first()
        .cloned()
        .unwrap_or_else(|| "jade_cloud_terrace".to_string());
    let primary_name = reg
        .biomes
        .get(&primary_biome)
        .map_or_else(|| wdef.name.clone(), |b| b.name.clone());
    let primary_fac = wdef
        .factions
        .first()
        .cloned()
        .unwrap_or_else(|| "orthodox_court".to_string());
    sites.push(OverworldSite {
        id: next_site_id,
        name: primary_name,
        kind: SiteKind::ImperialCapital,
        faction: primary_fac,
        biome_id: primary_biome.clone(),
        realm_biome: wdef.biomes.get(1).cloned(),
        x: cx,
        y: cy,
        danger: 5,
        prosperity: 140,
        cleared: false,
        active_event: None,
        snapshot: None,
        discovered: true,
        procedural_tag: None,
        gate_rung_cleared: 0,
        footprint: Vec::new(),
    });
    next_site_id += 1;
    grid.set(cx, cy, OverworldTerrain::Road);

    // 2. Four quadrant Mystical Clan seats + satellites.
    let anchors = [
        (w / 4, h / 4),
        (w * 3 / 4, h / 4),
        (w / 4, h * 3 / 4),
        (w * 3 / 4, h * 3 / 4),
    ];
    for (idx, tpl) in plane_clans.iter().enumerate() {
        let (ax, ay) = anchors[idx % anchors.len()];
        let jx = rng.range_inclusive(-((w / 14).max(2)), (w / 14).max(2));
        let jy = rng.range_inclusive(-((h / 14).max(2)), (h / 14).max(2));
        let sx = (ax + jx).clamp(4, w - 5);
        let sy = (ay + jy).clamp(4, h - 5);
        grid.set(sx, sy, OverworldTerrain::Road);
        let hq_id = next_site_id;
        sites.push(OverworldSite {
            id: hq_id,
            name: tpl.hq_name.to_string(),
            kind: SiteKind::Sect,
            faction: tpl.id.to_string(),
            biome_id: tpl.hq_biome.to_string(),
            realm_biome: None,
            x: sx,
            y: sy,
            danger: 6 + (idx as u8),
            prosperity: 115,
            cleared: false,
            active_event: None,
            snapshot: None,
            discovered: true,
            procedural_tag: Some("immortal_clan".to_string()),
            gate_rung_cleared: 0,
            footprint: Vec::new(),
        });
        next_site_id += 1;

        if let Some(sat_name) = tpl.satellite_name {
            let ox = if sx < cx { 8.min(w / 8).max(3) } else { -(8.min(w / 8).max(3)) };
            let oy = if sy < cy { 5.min(h / 9).max(3) } else { -(5.min(h / 9).max(3)) };
            let sat_x = (sx + ox).clamp(4, w - 5);
            let sat_y = (sy + oy).clamp(4, h - 5);
            grid.set(sat_x, sat_y, OverworldTerrain::Road);
            sites.push(OverworldSite {
                id: next_site_id,
                name: sat_name.to_string(),
                kind: SiteKind::MarketTown,
                faction: tpl.id.to_string(),
                biome_id: tpl.hq_biome.to_string(),
                realm_biome: None,
                x: sat_x,
                y: sat_y,
                danger: 4,
                prosperity: 90,
                cleared: false,
                active_event: None,
                snapshot: None,
                discovered: true,
                procedural_tag: None,
                gate_rung_cleared: 0,
                footprint: Vec::new(),
            });
            next_site_id += 1;
        }
    }

    // 3. Add a planar Apex Secret Realm ruin.
    let rx = (cx + w / 5).clamp(5, w - 6);
    let ry = (cy - h / 6).clamp(5, h - 6);
    grid.set(rx, ry, OverworldTerrain::SpiritValley);
    sites.push(OverworldSite {
        id: next_site_id,
        name: format!("{} Lair", ImmortalPlaneLaw::from_world_id(world_id).apex_beast()),
        kind: SiteKind::SecretRealm,
        faction: "void_rebel_host".to_string(),
        biome_id: "star_ruin_abyss".to_string(),
        realm_biome: None,
        x: rx,
        y: ry,
        danger: 10,
        prosperity: 80,
        cleared: false,
        active_event: None,
        snapshot: None,
        discovered: true,
        procedural_tag: Some("apex_boss".to_string()),
        gate_rung_cleared: 0,
        footprint: Vec::new(),
    });
    next_site_id += 1;

    // 3b. Phase 14: 12 Minor Immortal Houses + 26 procedural Immortal landmarks -> 48 total sites.
    let minor_house_prefixes = [
        "Cloud-Mist", "Star-Chime", "Moon-Dew", "Golden-Reed", "Iron-Plume", "Frost-Bell",
        "Azure-Vane", "Cinnabar", "Silver-Lantern", "Jade-Oar", "Thunder-Pine", "Violet-Crest",
    ];
    let minor_house_suffixes = ["Pavilion", "Manor", "Terrace", "Hermitage", "Hall", "Court"];
    let mut occupied: Vec<(i32, i32)> = Vec::with_capacity(48);
    occupied.extend(sites.iter().map(|s| (s.x, s.y)));
    let pick_open_coord = |rng: &mut SimRng, occupied: &mut Vec<(i32, i32)>, w: i32, h: i32| -> (i32, i32) {
        for _ in 0..80 {
            let tx = rng.range_inclusive(5, (w - 6).max(5));
            let ty = rng.range_inclusive(5, (h - 6).max(5));
            if occupied.iter().all(|&(ox, oy)| (ox - tx).abs() + (oy - ty).abs() >= 6) {
                occupied.push((tx, ty));
                return (tx, ty);
            }
        }
        let fallback_x = rng.range_inclusive(4, (w - 5).max(4));
        let fallback_y = rng.range_inclusive(4, (h - 5).max(4));
        occupied.push((fallback_x, fallback_y));
        (fallback_x, fallback_y)
    };
    let fac_cycle: Vec<String> = plane_clans.iter().map(|t| t.id.to_string()).collect();
    for i in 0..12 {
        let (mx, my) = pick_open_coord(&mut rng, &mut occupied, w, h);
        grid.set(mx, my, OverworldTerrain::Road);
        let hname = format!(
            "{} {}",
            minor_house_prefixes[i % minor_house_prefixes.len()],
            minor_house_suffixes[(i + (plane_seed as usize)) % minor_house_suffixes.len()]
        );
        let fac = fac_cycle
            .get(i % fac_cycle.len().max(1))
            .cloned()
            .unwrap_or_else(|| "orthodox_court".to_string());
        sites.push(OverworldSite {
            id: next_site_id,
            name: hname,
            kind: if i % 3 == 0 { SiteKind::MarketTown } else { SiteKind::Village },
            faction: fac,
            biome_id: primary_biome.clone(),
            realm_biome: None,
            x: mx,
            y: my,
            danger: 4 + ((i as u8) % 4),
            prosperity: 75 + ((i as i32) * 3),
            cleared: false,
            active_event: None,
            snapshot: None,
            discovered: i < 4,
            procedural_tag: Some("immortal_minor_house".to_string()),
            gate_rung_cleared: 0,
            footprint: Vec::new(),
        });
        next_site_id += 1;
    }

    let landmark_specs: &[(&str, &str, SiteKind, u8)] = &[
        ("imm_ascension_pool", "Ascension Spirit Pool", SiteKind::Wilds, 5),
        ("imm_ascension_pool", "Cloud-Step Baptism Pool", SiteKind::Wilds, 5),
        ("imm_ascension_pool", "Golden-Gate Receiving Pool", SiteKind::Wilds, 6),
        ("imm_ascension_pool", "Jade-Wash Arrival Spring", SiteKind::Wilds, 5),
        ("imm_jade_mine", "Celestial Jade Seam", SiteKind::SecretRealm, 6),
        ("imm_jade_mine", "Astral-Vein Quarry", SiteKind::SecretRealm, 7),
        ("imm_jade_mine", "Star-Iron Excavation", SiteKind::SecretRealm, 7),
        ("imm_jade_mine", "White-Jade Hollow", SiteKind::SecretRealm, 6),
        ("imm_jade_mine", "Thunder-Ore Shaft", SiteKind::SecretRealm, 8),
        ("imm_medicine_garden", "Cloud-Dew Herb Garden", SiteKind::Wilds, 5),
        ("imm_medicine_garden", "Nine-Leaf Spirit Terrace", SiteKind::Wilds, 6),
        ("imm_medicine_garden", "Crane-Song Apothecary Vale", SiteKind::Wilds, 5),
        ("imm_medicine_garden", "Frost-Lotus Pool Garden", SiteKind::Wilds, 6),
        ("imm_medicine_garden", "Immortal Ginseng Slope", SiteKind::Wilds, 7),
        ("imm_fallen_grotto", "Shattered Daoist Grotto", SiteKind::SecretRealm, 7),
        ("imm_fallen_grotto", "Forgotten Monarch Cave", SiteKind::SecretRealm, 8),
        ("imm_fallen_grotto", "Cracked Sword Hermitage", SiteKind::SecretRealm, 7),
        ("imm_fallen_grotto", "Star-Buried Study", SiteKind::SecretRealm, 8),
        ("imm_fallen_grotto", "Dusty Pill Chamber", SiteKind::SecretRealm, 6),
        ("imm_planar_bazaar", "Drifting Planar Bazaar", SiteKind::MarketTown, 4),
        ("imm_planar_bazaar", "Cross-Heaven Auction Post", SiteKind::MarketTown, 5),
        ("imm_planar_bazaar", "Lantern-Cloud Exchange", SiteKind::MarketTown, 4),
        ("imm_planar_bazaar", "Loose-Immortal Trading Pier", SiteKind::MarketTown, 5),
        ("imm_astral_rift", "Bleeding Astral Rift", SiteKind::SecretRealm, 9),
        ("imm_astral_rift", "Void-Storm Tear", SiteKind::SecretRealm, 9),
        ("imm_astral_rift", "Fractured Sky Seam", SiteKind::SecretRealm, 10),
    ];
    for (i, &(tag, name, kind, danger)) in landmark_specs.iter().enumerate() {
        let (lx, ly) = pick_open_coord(&mut rng, &mut occupied, w, h);
        let lm_biome = if matches!(tag, "imm_fallen_grotto" | "imm_astral_rift") {
            "star_ruin_abyss".to_string()
        } else {
            primary_biome.clone()
        };
        let lm_fac = if matches!(tag, "imm_fallen_grotto" | "imm_astral_rift") {
            "void_rebel_host".to_string()
        } else {
            fac_cycle
                .get(i % fac_cycle.len().max(1))
                .cloned()
                .unwrap_or_else(|| "orthodox_court".to_string())
        };
        sites.push(OverworldSite {
            id: next_site_id,
            name: name.to_string(),
            kind,
            faction: lm_fac,
            biome_id: lm_biome,
            realm_biome: None,
            x: lx,
            y: ly,
            danger,
            prosperity: 60 + ((i as i32) % 4) * 15,
            cleared: false,
            active_event: None,
            snapshot: None,
            discovered: tag == "imm_ascension_pool" || tag == "imm_planar_bazaar",
            procedural_tag: Some(tag.to_string()),
            gate_rung_cleared: 0,
            footprint: Vec::new(),
        });
        next_site_id += 1;
    }

    // 4. Refresh multi-tile footprints and carve connected spirit-highways.
    refresh_site_footprints(&mut grid, &mut sites, Some(&factions), size, Some(reg));
    let mut sc = RoadPathScratch::new(w, h);
    for site in sites.iter().skip(1).take(14) {
        carve_overworld_road(&mut grid, (cx, cy), (site.x, site.y), &mut sc);
    }
    if sites.len() >= 10 {
        for pair in sites.windows(2).skip(1).step_by(3).take(10) {
            carve_overworld_road(&mut grid, (pair[0].x, pair[0].y), (pair[1].x, pair[1].y), &mut sc);
        }
    }

    // 5. Populate 48 Immortal NPCs across the citadel, Mystical Clans, minor houses, and landmarks.
    let mut npcs = Vec::new();
    let pool = reg.name_pools.get("jianghu_person");
    let fac_ids: Vec<String> = factions.keys().cloned().collect();
    for i in 0..48 {
        let nid = 2_100_000u64 + i as u64;
        let fac = fac_ids
            .get(i % fac_ids.len().max(1))
            .cloned()
            .unwrap_or_else(|| "orthodox_court".to_string());
        let site_id = sites
            .get(i % sites.len().max(1))
            .map_or(0, |s| s.id);
        let name = pool.map_or_else(|| format!("Immortal Elder #{}", i + 1), |p| crate::names::generate(p, &mut rng));
        let title = if i < 4 {
            "Clan Patriarch"
        } else if i < 16 {
            "Immortal Elder"
        } else if i < 32 {
            "Court Disciple"
        } else if i < 40 {
            "Planar Merchant"
        } else {
            "Loose Immortal"
        };
        npcs.push(BackgroundNpc {
            id: nid,
            name,
            faction: fac,
            site_id,
            realm_idx: 11 + (i % 7),
            age: 600 + (i as u32) * 180,
            lifespan: 80000,
            spouse: None,
            children: Vec::new(),
            rival: None,
            alive: true,
            titles: vec![title.to_string()],
        });
    }

    let roving_parties = overworld_map::seed_roving_parties(&grid, &sites, &mut rng);
    let explored = grid.initial_explored(&sites);
    WorldState {
        rng: rng.state(),
        current_site: 0,
        overland_active: true,
        overworld_pos: Some((cx, cy)),
        wilderness_snapshots: Vec::new(),
        last_simulated_day: 0,
        next_npc_id: 2_100_100,
        day_age_accum: 0,
        sites,
        factions,
        npcs,
        roving_parties,
        chronicles: vec![ChronicleEntry {
            day: 1,
            category: "Heaven".to_string(),
            text: format!(
                "Entered {} ({}x{} continent) with {} sovereign clans.",
                wdef.name,
                w,
                h,
                plane_clans.len()
            ),
        }],
        legends: Vec::new(),
        pending_heavenfall_site: None,
        grid,
        overworld_explored: explored,
        ..WorldState::default()
    }
}

/// Spawn key Heaven floor landmarks (Ascension Pool & Fengshen Stele) on first floor-0 arrival.
pub fn spawn_heaven_floor_landmarks(sim: &mut Simulation, world_id: &str) {
    if world_id == "mortal_jianghu" {
        return;
    }
    if sim
        .world()
        .iter_entities()
        .any(|e| e.get::<PlacedFurniture>().is_some_and(|pf| pf.def_id == "immortal_ascension_pool"))
    {
        return;
    }
    let ppos = sim.player_pos().unwrap_or(GridPos::new(10, 10));
    let mut open_spots = Vec::new();
    for d in Direction::ALL {
        let p = ppos.step(d);
        if sim.tile_map().is_walkable(p) {
            open_spots.push(p);
            if open_spots.len() >= 4 {
                break;
            }
        }
    }
    let fixtures = [
        ("immortal_ascension_pool", "spirit_jade"),
        ("fengshen_investiture_stele", "spirit_jade"),
        ("heavenly_bulletin_board", "spirit_jade"),
        ("clan_bloodline_trial_altar", "spirit_jade"),
    ];
    for (idx, (def_id, mat)) in fixtures.iter().enumerate() {
        if let Some(&spot) = open_spots.get(idx)
            && sim.content().furniture.contains_key(*def_id)
        {
            let _ = crate::furniture::spawn_furniture(
                sim.world_mut(),
                def_id,
                Some(mat),
                spot,
                None,
                false,
                None,
            );
        }
    }
}

/// Sum stat bonuses from all claimed Mystical Clan heritages.
pub fn heaven_heritage_bonuses(world: &World, entity: Entity) -> (i32, i32, i32, i32) {
    if world.get::<DirectPlayerControl>(entity).is_none() {
        return (0, 0, 0, 0);
    }
    let Some(hd) = world.get_resource::<HeavenCourtDepthState>() else {
        return (0, 0, 0, 0);
    };
    let (mut hp, mut dmg, mut arm, mut spd) = (0, 0, 0, 0);
    for hid in &hd.claimed_heritages {
        if let Some(tpl) = IMMORTAL_CLANS.iter().find(|t| t.heritage_id == hid.as_str()) {
            hp += tpl.hp_bonus;
            dmg += tpl.dmg_bonus;
            arm += tpl.armor_bonus;
            spd += tpl.speed_bonus;
        }
    }
    (hp, dmg, arm, spd)
}

/// Absorb incoming damage with the player's Faith Golden-Body Shield. Returns remaining damage.
pub fn absorb_faith_shield(world: &mut World, target: Entity, amount: i32) -> i32 {
    if amount <= 0 || world.get::<DirectPlayerControl>(target).is_none() {
        return amount;
    }
    let Some(mut hd) = world.get_resource_mut::<HeavenCourtDepthState>() else {
        return amount;
    };
    if hd.faith_shield_hp <= 0 {
        return amount;
    }
    let absorbed = amount.min(hd.faith_shield_hp);
    hd.faith_shield_hp -= absorbed;
    let left = hd.faith_shield_hp;
    push_log(world, format!("Faith Golden-Body Shield absorbs {absorbed} damage ({left} shield left)."));
    amount - absorbed
}

/// Phoenix Nirvana Flame lethal-blow auto-revive (once per 14 days when heritage is claimed).
pub fn try_phoenix_nirvana_revive(world: &mut World, target: Entity) -> bool {
    if world.get::<DirectPlayerControl>(target).is_none() {
        return false;
    }
    let cur_day = (world.resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;
    let can_revive = {
        let Some(hd) = world.get_resource::<HeavenCourtDepthState>() else {
            return false;
        };
        hd.claimed_heritages.iter().any(|h| h == "phoenix_nirvana_flame")
            && (hd.phoenix_nirvana_ready || cur_day >= hd.phoenix_nirvana_cd_day)
    };
    if !can_revive {
        return false;
    }
    {
        let mut hd = world.resource_mut::<HeavenCourtDepthState>();
        hd.phoenix_nirvana_ready = false;
        hd.phoenix_nirvana_cd_day = cur_day + 14;
    }
    if let Some(mut hp) = world.get_mut::<Health>(target) {
        hp.current = (hp.max * 45 / 100).max(1);
    }
    push_log(world, "Phoenix Nirvana Flame erupts! You rise from ember-ash at 45% HP!");
    true
}

/// Per-turn planar law effects while roaming Immortal planes.
pub fn tick_heaven_planar_laws(world: &mut World) {
    let cur_day = (world.resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;
    let cur_world = world.resource::<ImmortalState>().current_world.clone();
    if cur_world == "mortal_jianghu" {
        return;
    }
    let do_tick = {
        let Some(mut hd) = world.get_resource_mut::<HeavenCourtDepthState>() else {
            return;
        };
        if cur_day > hd.last_law_tick_day {
            hd.last_law_tick_day = cur_day;
            true
        } else {
            false
        }
    };
    if !do_tick {
        return;
    }
    let player = world
        .query_filtered::<Entity, With<DirectPlayerControl>>()
        .iter(world)
        .next();
    let Some(player) = player else { return };
    match cur_world.as_str() {
        "star_iron_battlefield" => {
            if let Some(mut ap) = world.get_resource_mut::<crate::ascension_paths::AscensionPathsState>() {
                ap.tixiu.crucible_progress += 15;
            }
            push_log(world, "10x Titan-Gravity compresses your marrow (+15 Ti Xiu Crucible).");
        }
        "eternal_night_nether_heaven" => {
            if let Some(mut ap) = world.get_resource_mut::<crate::ascension_paths::AscensionPathsState>() {
                ap.soul.soul_force = (ap.soul.soul_force + 6).min(ap.soul.max_soul_force.max(6));
            }
        }
        "empyrean_court_capital" => {
            if let Some(mut cult) = world.get_mut::<Cultivation>(player) {
                cult.progress += 10;
            }
        }
        _ => {}
    }
    // Check Feisheng Quota deadline & Fengshen daily merit.
    let feng_bonus: i32 = world
        .resource::<HeavenCourtDepthState>()
        .fengshen_appointments
        .iter()
        .map(|a| a.daily_merit_bonus)
        .sum();
    if feng_bonus > 0 {
        world.resource_mut::<ImmortalState>().merit += feng_bonus;
    }
    let overdue = {
        let mut hd = world.resource_mut::<HeavenCourtDepthState>();
        if cur_day >= hd.planar_quota_due_day && hd.quota_enforcer_heat < 100 {
            hd.quota_enforcer_heat = (hd.quota_enforcer_heat + 15).min(100);
            hd.planar_quota_due_day = cur_day + 30;
            true
        } else {
            false
        }
    };
    if overdue {
        push_log(world, "Feisheng Jade Quota overdue! Celestial tax enforcers take note (+15 Quota Heat).");
    }
}

/// Daily tick for grounded Mortal Faith Shrines (Xianghuo) and True-Body Rejection Lightning.
pub fn tick_faith_shrines_and_rejection_day(world: &mut World, next_day: u32) {
    let mut total_gain = 0i32;
    let mut new_crisis = None;
    let mut rejection_hit = false;
    {
        let Some(mut hd) = world.get_resource_mut::<HeavenCourtDepthState>() else {
            return;
        };
        for (idx, shrine) in hd.faith_shrines.iter_mut().enumerate() {
            let mult = if shrine.crisis.is_some() { 1 } else { 3 };
            total_gain += (shrine.devotees as i32 / 10).max(2) * mult;
            if shrine.crisis.is_none() && (next_day + idx as u32).is_multiple_of(12) {
                let kind = match (next_day + idx as u32) % 3 {
                    0 => "Drought & River Drying",
                    1 => "Bandit Tribute Raid",
                    _ => "False-God Heresy",
                };
                shrine.crisis = Some(kind.to_string());
                new_crisis = Some((shrine.site_name.clone(), kind.to_string()));
            }
        }
        if matches!(hd.descent_mode, MortalDescentMode::TrueBodyUnsuppressed)
            && next_day > hd.rejection_lightning_day
        {
            hd.rejection_lightning_day = next_day;
            hd.rejection_strikes += 1;
            rejection_hit = true;
        }
    }
    if total_gain > 0
        && let Some(mut cd) = world.get_resource_mut::<CelestialDiyuState>()
    {
        cd.incense_power += total_gain;
    }
    if let Some((site, kind)) = new_crisis {
        push_log(world, format!("Faith Shrine Crisis at {site}: {kind}!"));
    }
    if rejection_hit {
        let player = world
            .query_filtered::<Entity, With<DirectPlayerControl>>()
            .iter(world)
            .next();
        if let Some(p) = player {
            let strikes = world.resource::<HeavenCourtDepthState>().rejection_strikes as i32;
            let dmg = 12 + strikes * 8;
            if let Some(mut hp) = world.get_mut::<Health>(p) {
                hp.current = (hp.current - dmg).max(1);
            }
            push_log(world, format!("Planar Rejection Lightning strikes your unsuppressed True Body (-{dmg} HP)!"));
        }
    }
}

/// Record slain 2x2 Apex Bosses or advance Lingxiao Gauntlet when defenders fall.
pub fn on_celestial_boss_or_raid_slain(world: &mut World, victim: Entity, killer: Option<Entity>) {
    let from_player = killer.is_some_and(|k| {
        world.get::<DirectPlayerControl>(k).is_some()
            || world.get::<Companion>(k).is_some()
    });
    if !from_player {
        return;
    }
    let Some(ckind) = world.get::<CreatureKind>(victim).map(|k| k.0.clone()) else {
        return;
    };
    if matches!(
        ckind.as_str(),
        "nine_plume_astral_roc"
            | "star_iron_void_behemoth"
            | "abyssal_nether_qilin"
            | "primordial_jade_horn_dragon"
    ) {
        let mut hd = world.resource_mut::<HeavenCourtDepthState>();
        if !hd.apex_bosses_slain.contains(&ckind) {
            hd.apex_bosses_slain.push(ckind.clone());
        }
        push_log(world, format!("Apex Immortal Boss [{ckind}] slain! Planar Trophy recorded!"));
        world.resource_mut::<ImmortalState>().merit += 120;
    }
    if ckind == "jade_sovereign_haotian" {
        let mut hd = world.resource_mut::<HeavenCourtDepthState>();
        hd.sovereign_crowned = true;
        hd.lingxiao_gauntlet_stage = 3;
        world.resource_mut::<CelestialDiyuState>().is_celestial_emperor = true;
        world.resource_mut::<ImmortalState>().merit += 300;
        world.resource_mut::<ImmortalState>().office = Some("empyrean_grand_regent".to_string());
        world.resource_mut::<ImmortalState>().purge_heat = 0;
        push_log(world, "Jade Sovereign Haotian falls! You claim the Thirty-Third Empyrean Throne (+300 Merit)!");
    }
}

/// Restore suppressed Lower-Realm Avatar cultivation when ascending back from Mortal Jianghu.
pub fn restore_avatar_if_ascending(world: &mut World) {
    let saved = {
        let mut hd = world.resource_mut::<HeavenCourtDepthState>();
        match std::mem::take(&mut hd.descent_mode) {
            MortalDescentMode::LowerRealmAvatar {
                saved_realm,
                saved_stage,
                saved_method,
            } => Some((saved_realm, saved_stage, saved_method)),
            MortalDescentMode::TrueBodyUnsuppressed | MortalDescentMode::None => None,
        }
    };
    if let Some((realm, stage, method)) = saved {
        let player = world
            .query_filtered::<Entity, With<DirectPlayerControl>>()
            .iter(world)
            .next();
        if let Some(p) = player {
            if let Some(mut cult) = world.get_mut::<Cultivation>(p) {
                cult.realm = realm;
                cult.stage = stage;
                cult.method = method;
            }
            crate::cultivation::recompute_stats(world, p);
            push_log(world, "Your Mortal Avatar dissolves back into Immortal Essence; full cultivation restored!");
        }
    }
}

pub fn handle_heaven_furniture(
    sim: &mut Simulation,
    _player: Entity,
    _fe: Entity,
    def_id: &str,
    _act: crate::furniture::FurnitureAction,
) -> Result<String, String> {
    match def_id {
        "yaochi_peach_tree" | "bagua_pill_furnace" => {
            sim.heaven_court_action_inner(HeavenCourtAction::LootCelestialVaultFixture, false)
        }
        "immortal_ascension_pool" => {
            sim.heaven_court_action_inner(HeavenCourtAction::SpawnAscensionPoolArrivals, false)
        }
        "fengshen_investiture_stele" => {
            let cnt = sim.world().resource::<HeavenCourtDepthState>().fengshen_appointments.len();
            Ok(format!("Fengshen Investiture Stele glows ({cnt} mortal kin appointed to Court posts)."))
        }
        "clan_bloodline_trial_altar" => {
            let hd = sim.world().resource::<HeavenCourtDepthState>();
            if hd.active_clan_trial.as_ref().is_some_and(|t| !t.completed) {
                sim.heaven_court_action_inner(HeavenCourtAction::CompleteClanBloodlineTrial, false)
            } else {
                let plane = sim.immortal_state().current_world.clone();
                let first_clan = clans_for_plane(&plane)
                    .into_iter()
                    .find(|c| !hd.completed_clan_trials.iter().any(|x| x == c.id))
                    .map(|c| c.id.to_string())
                    .unwrap_or_else(|| "imm_clan_phoenix_zhuque".to_string());
                sim.heaven_court_action_inner(HeavenCourtAction::StartClanBloodlineTrial(first_clan), false)
            }
        }
        "censorate_field_ledger" => {
            sim.heaven_court_action_inner(HeavenCourtAction::CensorInspectDossier(0), false)
        }
        "ascension_relay_altar" => {
            sim.heaven_court_action_inner(HeavenCourtAction::PullMortalRosterUpward, false)
        }
        _ => Err("Not a celestial landmark fixture.".to_string()),
    }
}

impl Simulation {
    pub fn heaven_depth(&self) -> &HeavenCourtDepthState {
        self.world().resource::<HeavenCourtDepthState>()
    }

    pub fn heaven_court_action(&mut self, act: HeavenCourtAction) -> Result<String, String> {
        self.heaven_court_action_inner(act, true)
    }

    pub(crate) fn heaven_court_action_inner(
        &mut self,
        act: HeavenCourtAction,
        record: bool,
    ) -> Result<String, String> {
        let player = self.controlled_creature().ok_or("No living cultivator in control.")?;
        let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
        let cur_day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;
        let cur_world = self.immortal_state().current_world.clone();

        let msg = match &act {
            HeavenCourtAction::PayFeishengJadeQuota => {
                let paid_item = self.world_mut().get_mut::<Wallet>(player).is_some_and(|mut w| {
                    w.spend(CurrencyKind::ImmortalSpiritJade, 1)
                        || w.spend(CurrencyKind::SpiritStone, 5)
                });
                if !paid_item {
                    if self.immortal_state().merit < 20 {
                        return Err("Need 1 Immortal Jade, 5 Spirit Stones, or 20 Court Merit to pay the Feisheng Quota.".to_string());
                    }
                    self.world_mut().resource_mut::<ImmortalState>().merit -= 20;
                }
                let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                hd.planar_quota_paid += 1;
                hd.planar_quota_due_day = cur_day + 30;
                hd.quota_enforcer_heat = hd.quota_enforcer_heat.saturating_sub(25);
                "Paid the Feisheng Immigrant Jade Quota (next due in 30 days, -25 Quota Heat).".to_string()
            }
            HeavenCourtAction::DefyFeishengQuota => {
                let spot = self.nearest_walkable_offset(ppos, 3);
                let _ = self.spawn_creature("tianbing_guard", spot, false);
                let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                hd.planar_quota_defied += 1;
                hd.quota_enforcer_heat = (hd.quota_enforcer_heat + 35).min(100);
                "Defied the Feisheng Jade tax! A Tianbing Guard descends to collect by force!".to_string()
            }
            HeavenCourtAction::SpawnAscensionPoolArrivals => {
                let mut arrivals = Vec::new();
                let kin = self.immortal_state().ascended_kin.clone();
                if let Some(k) = kin.first() {
                    arrivals.push(PoolArrivalEntry {
                        id: 90_001 + cur_day as u64,
                        name: k.name.clone(),
                        relation: k.relation.clone(),
                        is_nemesis: false,
                        resolved: false,
                    });
                } else {
                    arrivals.push(PoolArrivalEntry {
                        id: 90_001 + cur_day as u64,
                        name: "Lin Qinghe".to_string(),
                        relation: "Mortal Lineage Junior".to_string(),
                        is_nemesis: false,
                        resolved: false,
                    });
                }
                arrivals.push(PoolArrivalEntry {
                    id: 90_101 + cur_day as u64,
                    name: "Blood-Saber Rival".to_string(),
                    relation: "Ascended Jianghu Enemy".to_string(),
                    is_nemesis: true,
                    resolved: false,
                });
                let cnt = arrivals.len();
                self.world_mut().resource_mut::<HeavenCourtDepthState>().pool_arrivals = arrivals;
                self.world_mut().resource_mut::<CelestialDiyuState>().ascension_pool_spawns += cnt as u32;
                format!("The Ascension Pool shimmers! {cnt} fresh mortal ascendants surface in golden mist.")
            }
            HeavenCourtAction::RecruitPoolKin(id) => {
                let name = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    let entry = hd
                        .pool_arrivals
                        .iter_mut()
                        .find(|a| a.id == *id && !a.resolved && !a.is_nemesis)
                        .ok_or("No unresolved mortal kin arrival with that ID.")?;
                    entry.resolved = true;
                    entry.name.clone()
                };
                let spot = self.nearest_walkable_offset(ppos, 2);
                if let Ok(ce) = self.spawn_creature("sect_disciple", spot, false) {
                    if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(ce) {
                        dn.0 = name.clone();
                    }
                    if let Some(mut fac) = self.world_mut().get_mut::<Faction>(ce) {
                        fac.0 = "jianghu".to_string();
                    }
                    let leader = self.world().get::<StableId>(player).map_or(1, |s| s.0);
                    self.world_mut().entity_mut(ce).insert(Companion {
                        leader,
                    });
                }
                format!("Welcomed {name} from the Ascension Pool into your immortal retinue!")
            }
            HeavenCourtAction::ConfrontPoolNemesis(id) => {
                let name = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    let entry = hd
                        .pool_arrivals
                        .iter_mut()
                        .find(|a| a.id == *id && !a.resolved && a.is_nemesis)
                        .ok_or("No unresolved rival arrival with that ID.")?;
                    entry.resolved = true;
                    entry.name.clone()
                };
                let spot = self.nearest_walkable_offset(ppos, 3);
                if let Ok(fe) = self.spawn_creature("censorate_inquisitor", spot, false)
                    && let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(fe)
                {
                    dn.0 = name.clone();
                }
                format!("Confronted {name} beside the Ascension Pool! Steel flashes!")
            }
            HeavenCourtAction::SpawnPlanarApexBoss => {
                let boss_id = apex_boss_id_for_world(&cur_world);
                let spot = self.nearest_walkable_2x2_offset(ppos, 4);
                let be = self.spawn_creature(boss_id, spot, false).map_err(|e| format!("{e}"))?;
                self.world_mut()
                    .entity_mut(be)
                    .insert(MultiTileFootprint::TWO_BY_TWO);
                let bname = self
                    .content()
                    .creatures
                    .get(boss_id)
                    .map_or(boss_id, |c| c.name.as_str());
                format!("The sky splits! 2x2 Apex Boss [{bname}] descends onto the battlefield!")
            }
            HeavenCourtAction::ClaimClanHeritage(clan_id) => {
                let tpl = immortal_clan_template(clan_id)
                    .ok_or_else(|| format!("Unknown immortal clan `{clan_id}`."))?;
                let added = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    if hd.claimed_heritages.iter().any(|h| h == tpl.heritage_id) {
                        false
                    } else {
                        hd.claimed_heritages.push(tpl.heritage_id.to_string());
                        if tpl.heritage_id == "phoenix_nirvana_flame" {
                            hd.phoenix_nirvana_ready = true;
                        }
                        true
                    }
                };
                if !added {
                    return Err(format!("Already mastered {}.", tpl.heritage_name));
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                format!("Mastered {} heritage: {} ({})", tpl.name, tpl.heritage_name, tpl.heritage_desc)
            }
            HeavenCourtAction::StartClanBloodlineTrial(clan_id) => {
                let tpl = immortal_clan_template(clan_id)
                    .ok_or_else(|| format!("Unknown immortal clan `{clan_id}`."))?;
                let guardian_id = match tpl.plane_id {
                    "star_iron_battlefield" => "imm_star_titan",
                    "eternal_night_nether_heaven" => "imm_nether_ghost_lord",
                    "empyrean_court_capital" => "imm_astral_sentinel",
                    _ => "imm_phoenix_guard",
                };
                let spot = self.nearest_walkable_offset(ppos, 3);
                let ge = self.spawn_creature(guardian_id, spot, false).map_err(|e| format!("{e}"))?;
                self.world_mut().entity_mut(ge).remove::<NeutralAi>();
                self.world_mut().entity_mut(ge).insert(HostileAi);
                let gsid = self.world().get::<StableId>(ge).map(|s| s.0);
                self.world_mut().resource_mut::<HeavenCourtDepthState>().active_clan_trial =
                    Some(ClanTrialState {
                        clan_id: tpl.id.to_string(),
                        guardian_sid: gsid,
                        started_day: cur_day,
                        completed: false,
                    });
                format!(
                    "Bloodline Trial begun for {}: defeat the summoned {} ({guardian_id}) to claim {}!",
                    tpl.name, tpl.hq_name, tpl.heritage_name
                )
            }
            HeavenCourtAction::CompleteClanBloodlineTrial => {
                let (clan_id, gsid) = {
                    let hd = self.world().resource::<HeavenCourtDepthState>();
                    let tr = hd
                        .active_clan_trial
                        .as_ref()
                        .filter(|t| !t.completed)
                        .ok_or("No active clan bloodline trial to complete.")?;
                    (tr.clan_id.clone(), tr.guardian_sid)
                };
                let tpl = immortal_clan_template(&clan_id)
                    .ok_or_else(|| format!("Unknown immortal clan `{clan_id}`."))?;
                if let Some(sid) = gsid {
                    let target = self
                        .world()
                        .iter_entities()
                        .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == sid))
                        .map(|e| e.id());
                    if let Some(te) = target {
                        self.world_mut().entity_mut(te).insert(Dead);
                    }
                }
                {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    if let Some(ref mut tr) = hd.active_clan_trial {
                        tr.completed = true;
                    }
                    if !hd.completed_clan_trials.iter().any(|c| c == &clan_id) {
                        hd.completed_clan_trials.push(clan_id.clone());
                    }
                    if !hd.claimed_heritages.iter().any(|h| h == tpl.heritage_id) {
                        hd.claimed_heritages.push(tpl.heritage_id.to_string());
                        if tpl.heritage_id == "phoenix_nirvana_flame" {
                            hd.phoenix_nirvana_ready = true;
                        }
                    }
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.add(CurrencyKind::ImmortalSpiritJade, 1);
                }
                self.world_mut().resource_mut::<ImmortalState>().merit += 30;
                crate::cultivation::recompute_stats(self.world_mut(), player);
                format!(
                    "Passed {} Bloodline Trial! Earned {}, +1 Immortal Spirit Jade, and +30 Merit!",
                    tpl.name, tpl.heritage_name
                )
            }
            HeavenCourtAction::BuyClanTreasuryItem { clan_id, item_idx } => {
                let _ = immortal_clan_template(clan_id)
                    .ok_or_else(|| format!("Unknown immortal clan `{clan_id}`."))?;
                let catalog = clan_treasury_catalog(clan_id);
                let &(item_id, label, cost) = catalog
                    .get(*item_idx as usize)
                    .ok_or("Invalid clan treasury item index.")?;
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.spend(CurrencyKind::ImmortalSpiritJade, cost as u32));
                if !paid {
                    return Err(format!("Need {cost} Immortal Spirit Jade to purchase {label}."));
                }
                let ent = self.spawn_item(item_id, ppos).map_err(|e| format!("{e}"))?;
                self.world_mut().entity_mut(ent).remove::<GridPos>();
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(ent);
                }
                format!("Acquired {label} from clan treasury for {cost} Immortal Spirit Jade!")
            }
            HeavenCourtAction::StartTwoStageCelestialExam => {
                let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                hd.exam_stage = 1;
                hd.exam_question_idx = 0;
                hd.exam_score = 0;
                hd.exam_duel_sid = None;
                "Stage 1 Celestial Exam begun: Answer the 3 Cosmic Dao Disputations!".to_string()
            }
            HeavenCourtAction::AnswerCelestialDisputation(choice) => {
                let (q_idx, correct, stage_now, score) = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    if hd.exam_stage != 1 {
                        return Err("Start the 2-Stage Celestial Exam first.".to_string());
                    }
                    let qi = hd.exam_question_idx as usize % CELESTIAL_DISPUTATIONS.len();
                    let ok = CELESTIAL_DISPUTATIONS[qi].2 == *choice;
                    if ok {
                        hd.exam_score += 1;
                    }
                    hd.exam_question_idx += 1;
                    if hd.exam_question_idx as usize >= CELESTIAL_DISPUTATIONS.len() {
                        hd.exam_stage = 2;
                    }
                    (qi, ok, hd.exam_stage, hd.exam_score)
                };
                if stage_now == 2 {
                    let spot = self.nearest_walkable_offset(ppos, 3);
                    let de = self.spawn_creature("tianbing_guard", spot, false).map_err(|e| format!("{e}"))?;
                    let dsid = self.world().get::<StableId>(de).map(|s| s.0);
                    self.world_mut().resource_mut::<HeavenCourtDepthState>().exam_duel_sid = dsid;
                    format!(
                        "Disputation #{} {}: Score {score}/3! Stage 2 Duel summoned: defeat the Examiner Guard!",
                        q_idx + 1,
                        if correct { "CORRECT" } else { "flawed" }
                    )
                } else {
                    format!(
                        "Disputation #{} {}: Score {score}/3. Proceed to next question.",
                        q_idx + 1,
                        if correct { "CORRECT" } else { "flawed" }
                    )
                }
            }
            HeavenCourtAction::CompleteExamDuel => {
                let (score, duelist) = {
                    let hd = self.world().resource::<HeavenCourtDepthState>();
                    if hd.exam_stage != 2 {
                        return Err("Reach Stage 2 of the Celestial Exam first.".to_string());
                    }
                    (hd.exam_score, hd.exam_duel_sid)
                };
                if let Some(sid) = duelist {
                    let target = self
                        .world()
                        .iter_entities()
                        .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == sid))
                        .map(|e| e.id());
                    if let Some(te) = target {
                        self.world_mut().entity_mut(te).insert(Dead);
                    }
                }
                let merit = 40 + score as i32 * 20;
                self.world_mut().resource_mut::<ImmortalState>().merit += merit;
                let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                hd.exam_stage = 3;
                hd.exam_duel_sid = None;
                format!("2-Stage Celestial Exam PASSED! ({score}/3 Dao thesis + Duel Victory, +{merit} Merit!)")
            }
            HeavenCourtAction::MinistryExtinctionThunder(target_name) => {
                if self.immortal_state().merit < 30 && self.immortal_state().office.is_none() {
                    return Err("Hold a Court Office or 30 Merit to call down Extinction Thunder.".to_string());
                }
                let day = cur_day + 1;
                if let Some(mortal) = self
                    .world_mut()
                    .resource_mut::<ImmortalState>()
                    .stored_planes
                    .get_mut("mortal_jianghu")
                {
                    mortal.world_state.chronicles.push(ChronicleEntry {
                        day,
                        category: "Thunder".to_string(),
                        text: format!("Ministry of Thunder struck {target_name} with Extinction Lightning!"),
                    });
                }
                self.world_mut().resource_mut::<ImmortalState>().corruption_evidence =
                    (self.world().resource::<ImmortalState>().corruption_evidence + 12).min(100);
                format!("Ministry Extinction Thunder scorches {target_name} in the Lower World (+12 Evidence).")
            }
            HeavenCourtAction::MinistryAlterMortalVein { province_idx, bless } => {
                let mut hd_merit = self.immortal_state().merit;
                if hd_merit < 15 && self.immortal_state().office.is_none() {
                    return Err("Hold a Court Office or 15 Merit to alter a mortal province's spirit vein.".to_string());
                }
                if self.immortal_state().office.is_none() {
                    hd_merit -= 15;
                    self.world_mut().resource_mut::<ImmortalState>().merit = hd_merit;
                }
                let prov_name = match province_idx % 6 {
                    0 => "Central Jade Plains",
                    1 => "Northern Frozen Peaks",
                    2 => "Eastern Misty Coast",
                    3 => "Western Sands Basin",
                    4 => "Southern Hundred Mountains",
                    _ => "Cloud-Border Frontier",
                };
                if let Some(mortal) = self
                    .world_mut()
                    .resource_mut::<ImmortalState>()
                    .stored_planes
                    .get_mut("mortal_jianghu")
                {
                    for s in &mut mortal.world_state.sites {
                        if *bless {
                            s.prosperity = (s.prosperity + 4).min(200);
                        } else {
                            s.prosperity = (s.prosperity - 4).max(10);
                        }
                    }
                }
                if *bless {
                    format!("Blessed {prov_name}'s earth-veins with Immortal Rain (+prosperity).")
                } else {
                    format!("Withered {prov_name}'s spirit-veins under dry celestial seal (-prosperity).")
                }
            }
            HeavenCourtAction::MinistrySummonTianbing => {
                let spot = self.nearest_walkable_offset(ppos, 2);
                if let Ok(ge) = self.spawn_creature("tianbing_guard", spot, false) {
                    let leader = self.world().get::<StableId>(player).map_or(1, |s| s.0);
                    let mut em = self.world_mut().entity_mut(ge);
                    em.remove::<HostileAi>();
                    em.insert((
                        NeutralAi,
                        Faction("jianghu".to_string()),
                        Companion {
                            leader,
                        },
                    ));
                }
                "Summoned a gilded Tianbing Celestial Halberdier to escort you!".to_string()
            }
            HeavenCourtAction::CensorInspectDossier(idx) => {
                let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                if hd.lord_dossiers.is_empty() {
                    return Err("No Censorate dossiers available.".to_string());
                }
                let len = hd.lord_dossiers.len();
                let d = &mut hd.lord_dossiers[(*idx as usize) % len];
                d.inspected = true;
                format!("Dossier unsealed on {}: {}", d.lord_name, d.scandal)
            }
            HeavenCourtAction::CensorExtortLord(idx) => {
                let (name, already) = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    if hd.lord_dossiers.is_empty() {
                        return Err("No Censorate dossiers available.".to_string());
                    }
                    let len = hd.lord_dossiers.len();
                    let d = &mut hd.lord_dossiers[(*idx as usize) % len];
                    if !d.inspected {
                        return Err("Inspect this lord's dossier first.".to_string());
                    }
                    let was = d.extorted;
                    d.extorted = true;
                    (d.lord_name.clone(), was)
                };
                if already {
                    return Err(format!("Already extorted {name}."));
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.add(CurrencyKind::ImmortalSpiritJade, 2);
                }
                self.world_mut().resource_mut::<ImmortalState>().merit += 25;
                format!("Extorted {name} for silence money (+2 Immortal Spirit Jade, +25 Merit).")
            }
            HeavenCourtAction::CensorImpeachAndSeizeOffice(idx) => {
                let (name, office_id) = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    if hd.lord_dossiers.is_empty() {
                        return Err("No Censorate dossiers available.".to_string());
                    }
                    let len = hd.lord_dossiers.len();
                    let d = &mut hd.lord_dossiers[(*idx as usize) % len];
                    if !d.inspected {
                        return Err("Inspect this lord's dossier before filing impeachment.".to_string());
                    }
                    d.impeached = true;
                    (d.lord_name.clone(), d.office_id.clone())
                };
                let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                imm.office = Some(office_id.clone());
                imm.merit += 45;
                imm.purge_heat = imm.purge_heat.saturating_sub(20);
                format!("Impeached {name}! Seized office [{office_id}] (+45 Merit, -20 Heat).")
            }
            HeavenCourtAction::StartCensorateFieldRaid(idx) => {
                let (d_idx, lord_name) = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    if hd.lord_dossiers.is_empty() {
                        return Err("No Censorate dossiers available.".to_string());
                    }
                    let len = hd.lord_dossiers.len();
                    let di = (*idx as usize) % len;
                    let d = &mut hd.lord_dossiers[di];
                    d.inspected = true;
                    let ln = d.lord_name.clone();
                    if !hd.field_ledger_raids_done.contains(&(di as u8)) {
                        hd.field_ledger_raids_done.push(di as u8);
                    }
                    (di, ln)
                };
                let spot_ret = self.nearest_walkable_offset(ppos, 3);
                let retainer_id = if d_idx % 2 == 0 { "imm_baihu_marshal" } else { "heavenly_enforcer" };
                if let Ok(re) = self.spawn_creature(retainer_id, spot_ret, false) {
                    self.world_mut().entity_mut(re).remove::<NeutralAi>();
                    self.world_mut().entity_mut(re).insert(HostileAi);
                }
                let spot_ledger = self.nearest_walkable_offset(ppos, 2);
                if self.content().furniture.contains_key("censorate_field_ledger") {
                    let _ = crate::furniture::spawn_furniture(
                        self.world_mut(),
                        "censorate_field_ledger",
                        Some("spirit_jade"),
                        spot_ledger,
                        None,
                        false,
                        None,
                    );
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.add(CurrencyKind::ImmortalSpiritJade, 2);
                }
                let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                imm.corruption_evidence = (imm.corruption_evidence + 25).min(100);
                format!(
                    "Field Ledger Raid struck {lord_name}'s vault! Retainer ambushes you; ledger unsealed (+25 Evidence, +2 Immortal Spirit Jade)!"
                )
            }
            HeavenCourtAction::AppointFengshenKin { office_id, kin_idx } => {
                let kin = self.immortal_state().ascended_kin.clone();
                let (app_name, rel) = kin
                    .get(*kin_idx)
                    .map(|k| (k.name.clone(), k.relation.clone()))
                    .unwrap_or_else(|| (format!("Clan Heir #{}", kin_idx + 1), "Trusted Mortal Kin".to_string()));
                let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                hd.fengshen_appointments.retain(|a| a.office_id != *office_id);
                hd.fengshen_appointments.push(FengshenAppointment {
                    office_id: office_id.clone(),
                    appointee_name: app_name.clone(),
                    relation: rel,
                    daily_merit_bonus: 5,
                });
                format!("Fengshen Investiture sealed: appointed {app_name} to [{office_id}] (+5 Merit/day)!")
            }
            HeavenCourtAction::ConsecrateMortalSiteShrine(site_id) => {
                let site_name = self
                    .world()
                    .resource::<WorldState>()
                    .sites
                    .iter()
                    .find(|s| s.id == *site_id)
                    .map_or_else(|| format!("Mortal Town #{}", site_id + 1), |s| s.name.clone());
                let count = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    if !hd.faith_shrines.iter().any(|s| s.site_id == *site_id) {
                        hd.faith_shrines.push(MortalFaithShrine {
                            site_id: *site_id,
                            site_name: site_name.clone(),
                            devotees: 120,
                            crisis: None,
                            consecrated_day: cur_day,
                        });
                    }
                    hd.faith_shrines.len() as u32
                };
                let mut cd = self.world_mut().resource_mut::<CelestialDiyuState>();
                cd.faith_fiefdoms = count;
                cd.incense_power += 20;
                format!("Consecrated Xianghuo Faith Shrine in {site_name} (+120 devotees, +20 Incense)!")
            }
            HeavenCourtAction::CastShrineMiracle { site_id, kind } => {
                let cost = 10;
                if self.world().resource::<CelestialDiyuState>().incense_power < cost {
                    return Err("Need 10 Incense Power (Xianghuo) to cast a Shrine Miracle.".to_string());
                }
                let sname = {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    let shrine = hd
                        .faith_shrines
                        .iter_mut()
                        .find(|s| s.site_id == *site_id)
                        .ok_or("No consecrated shrine at that site ID.")?;
                    shrine.crisis = None;
                    shrine.devotees += if *kind == 0 { 60 } else { 40 };
                    shrine.site_name.clone()
                };
                self.world_mut().resource_mut::<CelestialDiyuState>().incense_power -= cost;
                format!("Miracle descended upon {sname}! Crisis cleared and worshippers surged.")
            }
            HeavenCourtAction::SpendXianghuoPower(kind) => {
                let cost = 20;
                if self.world().resource::<CelestialDiyuState>().incense_power < cost {
                    return Err("Need 20 Incense Power (Xianghuo).".to_string());
                }
                self.world_mut().resource_mut::<CelestialDiyuState>().incense_power -= cost;
                match kind {
                    0 => {
                        let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                        hd.faith_shield_max = 180;
                        hd.faith_shield_hp = 180;
                        "Condensed Faith Golden-Body Shield (180 damage absorbed)!".to_string()
                    }
                    1 => {
                        if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                            cult.breakthrough_aid = (cult.breakthrough_aid + 25).min(100);
                        }
                        "Channeled Xianghuo incense into breakthrough clarity (+25% Breakthrough Aid)!".to_string()
                    }
                    _ => {
                        self.world_mut().resource_mut::<ClanState>().reputation += 35;
                        "Showered mortal bloodline shrines with Xianghuo light (+35 Clan Reputation)!".to_string()
                    }
                }
            }
            HeavenCourtAction::DescendToMortalJianghu { as_avatar } => {
                if !self.immortal_state().ascended {
                    return Err("Ascend to the Immortal Realm before descending to the Mortal Jianghu.".to_string());
                }
                if cur_world == "mortal_jianghu" {
                    return Err("You are already in the Mortal Jianghu.".to_string());
                }
                let saved = {
                    let c = self.world().get::<Cultivation>(player).ok_or("No cultivation root.")?;
                    (c.realm.clone(), c.stage, c.method.clone())
                };
                self.switch_plane("mortal_jianghu")?;
                if *as_avatar {
                    if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                        c.realm = "tribulation_transcendence".to_string();
                        c.stage = 0;
                    }
                    crate::cultivation::recompute_stats(self.world_mut(), player);
                    self.world_mut().resource_mut::<HeavenCourtDepthState>().descent_mode =
                        MortalDescentMode::LowerRealmAvatar {
                            saved_realm: saved.0,
                            saved_stage: saved.1,
                            saved_method: saved.2,
                        };
                    "Descended as a suppressed Lower-Realm Avatar (capped at Tribulation Transcendence, safe from Rejection Lightning).".to_string()
                } else {
                    self.world_mut().resource_mut::<HeavenCourtDepthState>().descent_mode =
                        MortalDescentMode::TrueBodyUnsuppressed;
                    self.world_mut().resource_mut::<HeavenCourtDepthState>().rejection_lightning_day = cur_day;
                    "Descended in your UNSUPPRESSED True Body! Full Immortal power, but Planar Rejection Lightning gathers above!".to_string()
                }
            }
            HeavenCourtAction::AscendBackFromMortalVisit => {
                if !self.immortal_state().ascended {
                    return Err("Ascend to the Immortal Realm first.".to_string());
                }
                self.switch_plane("jade_cloud_heaven")?;
                "Ascended back through the Astral Gate to Jade Cloud Lower Heaven!".to_string()
            }
            HeavenCourtAction::EnterYaochiBaguaHeistMap => {
                self.enter_celestial_raid_map(CelestialRaidKind::YaochiBaguaHeist)?
            }
            HeavenCourtAction::LootCelestialVaultFixture => {
                {
                    let hd = self.world().resource::<HeavenCourtDepthState>();
                    let Some(r) = hd.active_raid.as_ref() else {
                        return Err("Enter the Yaochi Peach Orchard & Bagua Vault heist map first.".to_string());
                    };
                    if r.kind != CelestialRaidKind::YaochiBaguaHeist {
                        return Err("No Yaochi/Bagua vault fixtures inside this gauntlet.".to_string());
                    }
                    if r.loot_taken >= 4 {
                        return Err("The Yaochi & Bagua vaults have already been plundered clean during this raid!".to_string());
                    }
                }
                let (peach, elixir) = (
                    self.spawn_item("yaochi_peach_9k", ppos).ok(),
                    self.spawn_item("nine_turn_celestial_elixir", ppos).ok(),
                );
                for opt in [peach, elixir].into_iter().flatten() {
                    self.world_mut().entity_mut(opt).remove::<GridPos>();
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(opt);
                    }
                }
                let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                hd.yaochi_heists_won += 1;
                if let Some(ref mut r) = hd.active_raid {
                    r.loot_taken += 2;
                }
                self.world_mut().resource_mut::<ImmortalState>().purge_heat = 100;
                self.world_mut().resource_mut::<ImmortalState>().celestial_war_active = true;
                "Plundered Nine-Millennium Yaochi Peach & Nine-Turn Celestial Elixir! Heavenly Alarm raised (Heat 100%)!".to_string()
            }
            HeavenCourtAction::EnterLingxiaoThroneGauntlet => {
                self.enter_celestial_raid_map(CelestialRaidKind::LingxiaoThroneGauntlet)?
            }
            HeavenCourtAction::ExitCelestialRaidMap => {
                self.exit_celestial_raid_map()?
            }
            HeavenCourtAction::FoundImmortalBranchSect { name } => {
                if cur_world == "mortal_jianghu" {
                    return Err("Ascend to an Immortal plane to establish an Immortal Branch Sect.".to_string());
                }
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.spend(CurrencyKind::ImmortalSpiritJade, 2));
                if !paid {
                    return Err("Need 2 Immortal Spirit Jade to found an Immortal Branch Sect.".to_string());
                }
                let sect_name = if !self.sect_founded() {
                    let _ = self.found_sect_inner(name.clone(), false)?;
                    self.world().resource::<crate::sect::SectState>().name.clone()
                } else {
                    if let Some(n) = name.clone()
                        && !n.trim().is_empty()
                    {
                        self.world_mut().resource_mut::<crate::sect::SectState>().name = n;
                    }
                    self.world().resource::<crate::sect::SectState>().name.clone()
                };
                self.world_mut()
                    .resource_mut::<HeavenCourtDepthState>()
                    .immortal_branch_sect_plane = Some(cur_world.clone());
                let altar_spot = self.nearest_walkable_offset(ppos, 2);
                if self.content().furniture.contains_key("ascension_relay_altar") {
                    let _ = crate::furniture::spawn_furniture(
                        self.world_mut(),
                        "ascension_relay_altar",
                        Some("spirit_jade"),
                        altar_spot,
                        None,
                        false,
                        None,
                    );
                }
                format!("Immortal Branch Sect [{sect_name}] established in {cur_world} with Ascension Relay Altar!")
            }
            HeavenCourtAction::PullMortalRosterUpward => {
                if cur_world == "mortal_jianghu" {
                    return Err("Ascend to an Immortal plane to operate the Ascension Relay Altar.".to_string());
                }
                if !self.sect_founded() {
                    return Err("Found an Immortal Branch Sect first before relaying mortal disciples upward.".to_string());
                }
                let candidates: Vec<(String, String, Option<u64>)> = {
                    let already = &self
                        .world()
                        .resource::<HeavenCourtDepthState>()
                        .relayed_mortal_roster;
                    let mut out: Vec<(String, String, Option<u64>)> = Vec::new();
                    // 1. Roaming adult heirs from LivingBondsState.
                    for h in &self.world().resource::<crate::living_bonds::LivingBondsState>().roaming_heirs {
                        if !already.iter().any(|n| n == &h.name) && out.iter().all(|(n, _, _)| n != &h.name) {
                            out.push((h.name.clone(), "Roaming Heir".to_string(), Some(h.npc_id)));
                        }
                    }
                    // 2. Ascended kin already registered with the Court.
                    for k in &self.immortal_state().ascended_kin {
                        if !already.iter().any(|n| n == &k.name) && out.iter().all(|(n, _, _)| n != &k.name) {
                            out.push((k.name.clone(), k.relation.clone(), None));
                        }
                    }
                    // 3. Top living mortal disciples/NPCs stored in `mortal_jianghu`.
                    if let Some(mortal) = self.immortal_state().stored_planes.get("mortal_jianghu") {
                        let mut top: Vec<&BackgroundNpc> = mortal.world_state.npcs.iter().filter(|n| n.alive).collect();
                        top.sort_by_key(|n| std::cmp::Reverse(n.realm_idx));
                        for npc in top.into_iter().take(6) {
                            if !already.iter().any(|n| n == &npc.name) && out.iter().all(|(n, _, _)| n != &npc.name) {
                                out.push((npc.name.clone(), "Mortal Disciple".to_string(), None));
                            }
                        }
                    }
                    out.truncate(3);
                    out
                };
                if candidates.is_empty() {
                    return Err("No eligible mortal disciples, spouses, or heirs remain to pull upward.".to_string());
                }
                let mut pulled_names = Vec::new();
                for (i, (cname, _rel, heir_npc_id)) in candidates.into_iter().enumerate() {
                    let spot = self.nearest_walkable_offset(ppos, 2 + (i as i32));
                    if let Ok(de) = self.spawn_creature("imm_fresh_ascendant", spot, false) {
                        let mut em = self.world_mut().entity_mut(de);
                        em.remove::<HostileAi>();
                        em.insert((
                            DisplayName(cname.clone()),
                            ProperName,
                            NeutralAi,
                            Faction("player_sect".to_string()),
                            crate::sect::ColonistAi {
                                job: crate::sect::SectJob::Cultivate,
                                rank: crate::sect::SectRank::InnerDisciple,
                                loyalty: 90,
                            },
                        ));
                    }
                    if let Some(hnid) = heir_npc_id {
                        let mut lb = self.world_mut().resource_mut::<crate::living_bonds::LivingBondsState>();
                        if let Some(rec) = lb.roaming_heirs.iter_mut().find(|r| r.npc_id == hnid) {
                            rec.ascended_to_heaven = true;
                        }
                    }
                    self.world_mut()
                        .resource_mut::<HeavenCourtDepthState>()
                        .relayed_mortal_roster
                        .push(cname.clone());
                    pulled_names.push(cname);
                }
                format!(
                    "Ascension Relay Altar pulled {} mortal disciple(s)/kin upward: {}!",
                    pulled_names.len(),
                    pulled_names.join(", ")
                )
            }
        };

        if record {
            self.push_replay(ReplayCommand::HeavenCourtAct(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    fn nearest_walkable_offset(&self, origin: GridPos, radius: i32) -> GridPos {
        let map = self.tile_map();
        for r in 1..=radius.max(2) {
            for dx in -r..=r {
                for dy in -r..=r {
                    if dx.abs().max(dy.abs()) != r {
                        continue;
                    }
                    let p = GridPos::new(origin.x + dx, origin.y + dy);
                    if map.in_bounds(p) && map.is_walkable(p) {
                        return p;
                    }
                }
            }
        }
        origin
    }

    fn nearest_walkable_2x2_offset(&self, origin: GridPos, radius: i32) -> GridPos {
        let map = self.tile_map();
        for r in 2..=radius.max(4) {
            for dx in -r..=r {
                for dy in -r..=r {
                    if dx.abs().max(dy.abs()) != r {
                        continue;
                    }
                    let p = GridPos::new(origin.x + dx, origin.y + dy);
                    let mut ok = true;
                    for oy in 0..=1 {
                        for ox in 0..=1 {
                            let c = GridPos::new(p.x + ox, p.y + oy);
                            if c == origin || !map.in_bounds(c) || !map.is_walkable(c) {
                                ok = false;
                            }
                        }
                    }
                    if ok {
                        return p;
                    }
                }
            }
        }
        self.nearest_walkable_offset(origin, radius)
    }

    fn enter_celestial_raid_map(&mut self, kind: CelestialRaidKind) -> Result<String, String> {
        let player = self.controlled_creature().ok_or("No embodied entity.")?;
        if self.world().resource::<HeavenCourtDepthState>().active_raid.is_some() {
            return Err("Already inside a Celestial Raid map; exit first.".to_string());
        }
        let return_world = self.immortal_state().current_world.clone();
        let return_pos = self.world().get::<GridPos>(player).copied();
        let companions: Vec<Entity> = {
            let leader_id = self.world().get::<StableId>(player).map(|s| s.0);
            self.world()
                .iter_entities()
                .filter(|e| !e.contains::<Dead>() && e.get::<Companion>().is_some_and(|c| Some(c.leader) == leader_id))
                .map(|e| e.id())
                .collect()
        };
        let mut travellers = BTreeSet::from([player]);
        for m in std::iter::once(player).chain(companions.iter().copied()) {
            if let Some(inv) = self.world().get::<Inventory>(m) {
                travellers.extend(inv.items.iter().copied());
            }
            if let Some(body) = self.world().get::<Body>(m) {
                travellers.extend(body.equipped());
            }
        }
        let w = self.world_mut();
        let mut staying: Vec<(u64, Entity)> = w
            .query::<(Entity, &StableId)>()
            .iter(w)
            .filter(|(e, _)| !travellers.contains(e))
            .map(|(e, s)| (s.0, e))
            .collect();
        staying.sort();
        let active_entities: Vec<EntitySave> = staying.iter().map(|(id, e)| save_entity(w, *id, *e)).collect();
        for (_, e) in &staying {
            w.despawn(*e);
        }
        let old_map = w.resource::<TileMap>().clone();
        let explored = crate::dungeon::tileset_rows(&w.resource::<PlayerVision>().explored, &old_map);
        let snap = PlaneSnapshot {
            world_state: w.resource::<WorldState>().clone(),
            active_site: SiteSnapshot {
                biome: w.resource::<ActiveBiome>().0.clone(),
                zone_name: w.resource::<ZoneName>().0.clone(),
                dungeon: w.resource::<Dungeon>().clone(),
                active_map: old_map.to_ascii(),
                active_explored: explored,
                active_entities,
                active_surfaces: std::mem::take(&mut *w.resource_mut::<SurfaceMap>()),
            },
        };
        {
            let mut hd = w.resource_mut::<HeavenCourtDepthState>();
            hd.raid_return_snap = Some(snap);
            hd.active_raid = Some(CelestialRaidState {
                kind,
                stage: 1,
                loot_taken: 0,
                return_world,
                return_pos,
            });
        }

        let (mw, mh) = (36, 22);
        let mut map = TileMap::new(mw, mh, Tile::Wall);
        for y in 2..mh - 2 {
            for x in 2..mw - 2 {
                map.set(GridPos::new(x, y), Tile::Floor);
            }
        }
        let start = GridPos::new(5, mh / 2);
        map.set(start, Tile::StairsUp);
        let title = match kind {
            CelestialRaidKind::YaochiBaguaHeist => "Yaochi Peach Orchard & Bagua Vault",
            CelestialRaidKind::LingxiaoThroneGauntlet => "Lingxiao Throne Usurpation Gauntlet",
        };
        {
            let w = self.world_mut();
            w.insert_resource(ZoneName(title.to_string()));
            w.insert_resource(map.clone());
            w.insert_resource(SurfaceMap::default());
            w.resource_mut::<PlayerVision>().explored = TileSet::for_map(&map);
            for &te in &travellers {
                if (w.get::<DirectPlayerControl>(te).is_some() || w.get::<Companion>(te).is_some())
                    && let Some(mut gp) = w.get_mut::<GridPos>(te)
                {
                    *gp = start;
                }
            }
        }

        match kind {
            CelestialRaidKind::YaochiBaguaHeist => {
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "yaochi_peach_tree",
                    Some("spirit_jade"),
                    GridPos::new(14, 7),
                    Some("orthodox_court"),
                    false,
                    None,
                );
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "yaochi_peach_tree",
                    Some("spirit_jade"),
                    GridPos::new(14, 14),
                    Some("orthodox_court"),
                    false,
                    None,
                );
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "bagua_pill_furnace",
                    Some("bronze"),
                    GridPos::new(26, mh / 2),
                    Some("orthodox_court"),
                    false,
                    None,
                );
                let _ = self.spawn_creature("tianbing_guard", GridPos::new(18, 9), false);
                let _ = self.spawn_creature("tianbing_guard", GridPos::new(18, 12), false);
            }
            CelestialRaidKind::LingxiaoThroneGauntlet => {
                // Stage 1: Nantianmen Guards; Stage 2: Four Marshals; Stage 3: Jade Sovereign Haotian.
                let _ = self.spawn_creature("tianbing_guard", GridPos::new(11, 8), false);
                let _ = self.spawn_creature("tianbing_guard", GridPos::new(11, 13), false);
                let _ = self.spawn_creature("heavenly_marshal_warden", GridPos::new(20, 7), false);
                let _ = self.spawn_creature("heavenly_marshal_warden", GridPos::new(20, 14), false);
                let _ = self.spawn_creature("jade_sovereign_haotian", GridPos::new(29, mh / 2), false);
            }
        }
        self.refresh_vision();
        Ok(format!("Entered [{title}]!"))
    }

    pub(crate) fn exit_celestial_raid_map(&mut self) -> Result<String, String> {
        let player = self.controlled_creature().ok_or("No embodied entity.")?;
        let (saved_pos, snap) = {
            let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
            let sp = hd.active_raid.as_ref().and_then(|r| r.return_pos);
            hd.active_raid = None;
            (
                sp,
                hd.raid_return_snap.take().ok_or("No active Celestial Raid map to leave.")?,
            )
        };
        let companions: Vec<Entity> = {
            let leader_id = self.world().get::<StableId>(player).map(|s| s.0);
            self.world()
                .iter_entities()
                .filter(|e| !e.contains::<Dead>() && e.get::<Companion>().is_some_and(|c| Some(c.leader) == leader_id))
                .map(|e| e.id())
                .collect()
        };
        let mut travellers = BTreeSet::from([player]);
        for m in std::iter::once(player).chain(companions.iter().copied()) {
            if let Some(inv) = self.world().get::<Inventory>(m) {
                travellers.extend(inv.items.iter().copied());
            }
            if let Some(body) = self.world().get::<Body>(m) {
                travellers.extend(body.equipped());
            }
        }
        let w = self.world_mut();
        let all_non_trav: Vec<Entity> = w
            .query::<(Entity, &StableId)>()
            .iter(w)
            .filter(|(e, _)| !travellers.contains(e))
            .map(|(e, _)| e)
            .collect();
        for e in all_non_trav {
            w.despawn(e);
        }
        let s = snap.active_site;
        let rows: Vec<&str> = s.active_map.iter().map(String::as_str).collect();
        let map = TileMap::from_ascii(&rows);
        let explored = crate::dungeon::rows_to_tileset(&s.active_explored, &map);
        let landing = saved_pos
            .filter(|&p| map.in_bounds(p) && map.is_walkable(p))
            .or_else(|| map.iter().find(|(_, t)| t.is_walkable()).map(|(p, _)| p))
            .unwrap_or(GridPos::new(2, 2));
        w.insert_resource(snap.world_state);
        w.insert_resource(ActiveBiome(s.biome));
        w.insert_resource(ZoneName(s.zone_name));
        w.insert_resource(s.dungeon);
        w.insert_resource(map);
        w.insert_resource(s.active_surfaces);
        w.resource_mut::<PlayerVision>().explored = explored;
        spawn_entities(w, &s.active_entities);
        for &te in &travellers {
            if (w.get::<DirectPlayerControl>(te).is_some() || w.get::<Companion>(te).is_some())
                && let Some(mut gp) = w.get_mut::<GridPos>(te)
            {
                *gp = landing;
            }
        }
        self.refresh_vision();
        Ok("Returned safely from the Celestial Raid!".to_string())
    }
}
