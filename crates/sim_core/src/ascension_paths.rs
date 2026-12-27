//! V3.6 Rootless Body-Tempering Ascension (*Ti Xiu*), Pure Soul Sovereign & Playable Heart Demon (*Xinmo*).

use crate::components::*;
use crate::content::ContentRegistry;
use crate::dungeon::{Dungeon, floor_layout, rows_to_tileset, tileset_rows};
use crate::fov::TileSet;
use crate::grid::{GridPos, Tile, TileMap};
use crate::save::{EntitySave, ReplayCommand, save_entity, spawn_entities};
use crate::sim::{ActiveBiome, Simulation, ZoneName};
use crate::species::{NonHumanState, PlayableSpecies, species_of};
use crate::surfaces::SurfaceMap;
use crate::systems::{GameTime, PlayerVision, TICKS_PER_DAY, push_log};
use crate::world_sim::{SiteSnapshot, WorldState};
use bevy_ecs::prelude::{Entity, Resource, With, Without, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Full 9-Realm Body-Tempering Ascension Path (*Ti Xiu*), executable with `0` Spirit Root or shattered Dantian.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyTemperingRealm {
    #[default]
    Untempered,
    SinewAndSkin,
    BronzeBones,
    IronViscera,
    VisceralBloodFurnace,
    GoldenJadeMarrow,
    DiamondVajraSovereign,
    DragonElephantSaint,
    UndyingMartialSaint,
    ShatterVoidBodyGod,
}

impl BodyTemperingRealm {
    pub const fn tier(self) -> u8 {
        match self {
            Self::Untempered => 0,
            Self::SinewAndSkin => 1,
            Self::BronzeBones => 2,
            Self::IronViscera => 3,
            Self::VisceralBloodFurnace => 4,
            Self::GoldenJadeMarrow => 5,
            Self::DiamondVajraSovereign => 6,
            Self::DragonElephantSaint => 7,
            Self::UndyingMartialSaint => 8,
            Self::ShatterVoidBodyGod => 9,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Untempered => "Mortal Frame (Untempered)",
            Self::SinewAndSkin => "1. Sinew & Skin",
            Self::BronzeBones => "2. Bronze Bones",
            Self::IronViscera => "3. Iron-Clad Viscera",
            Self::VisceralBloodFurnace => "4. Visceral Blood-Furnace",
            Self::GoldenJadeMarrow => "5. Golden Jade Marrow",
            Self::DiamondVajraSovereign => "6. Diamond Vajra Sovereign",
            Self::DragonElephantSaint => "7. Dragon-Elephant Body Saint",
            Self::UndyingMartialSaint => "8. Undying Martial Saint",
            Self::ShatterVoidBodyGod => "9. Shatter-Void Body God (Ascended)",
        }
    }

    pub const fn next(self) -> Option<Self> {
        match self {
            Self::Untempered => Some(Self::SinewAndSkin),
            Self::SinewAndSkin => Some(Self::BronzeBones),
            Self::BronzeBones => Some(Self::IronViscera),
            Self::IronViscera => Some(Self::VisceralBloodFurnace),
            Self::VisceralBloodFurnace => Some(Self::GoldenJadeMarrow),
            Self::GoldenJadeMarrow => Some(Self::DiamondVajraSovereign),
            Self::DiamondVajraSovereign => Some(Self::DragonElephantSaint),
            Self::DragonElephantSaint => Some(Self::UndyingMartialSaint),
            Self::UndyingMartialSaint => Some(Self::ShatterVoidBodyGod),
            Self::ShatterVoidBodyGod => None,
        }
    }

    pub const fn required_crucible(self) -> i32 {
        match self {
            Self::Untempered => 60,
            Self::SinewAndSkin => 120,
            Self::BronzeBones => 220,
            Self::IronViscera => 380,
            Self::VisceralBloodFurnace => 620,
            Self::GoldenJadeMarrow => 920,
            Self::DiamondVajraSovereign => 1350,
            Self::DragonElephantSaint => 1950,
            Self::UndyingMartialSaint => 2800,
            Self::ShatterVoidBodyGod => 0,
        }
    }
}

/// Natural crucible hazard choices for flesh-forging (*Ti Xiu*).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrucibleHazard {
    LavaCrucible,
    GlacierAbyss,
    TitanGravity,
}

impl CrucibleHazard {
    pub const fn label(self) -> &'static str {
        match self {
            Self::LavaCrucible => "Earth-Fire Lava Crucible",
            Self::GlacierAbyss => "Extreme-Yin Glacier Abyss",
            Self::TitanGravity => "Nine-Earth Titan Gravity Chamber",
        }
    }
}

/// Interactive V3.6 actions across *Ti Xiu* Body-Tempering, Pure Soul Sovereign, and *Xinmo* Mind-Sea.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AscensionPathAction {
    FeastBeastMeat,
    BoilingYaoBloodBath,
    ToggleWeightedShackles,
    TemperInHazard(CrucibleHazard),
    BreakthroughBodyRealm,
    ShatterRootlessCeiling,
    EmbraceShatteredDantianTiXiu,
    PatronMiracleDantianRestore,
    PunchAscensionThunder,
    RefineSoulSense,
    BreakthroughSoulTier,
    AstralNightProjection,
    CastIllusionDomain,
    FormTelekineticBladeArray,
    WhisperHostFlaw,
    EnterMindSea,
    ConquerOrExitMindSea,
    MaintainMasquerade,
    PlantDemonSeed,
    BodyHopDemonSeed,
    ContinueAsHeartDemon,
}

pub const UNBOUND_MAX_TIER: u8 = 4;

pub const ZERO_QI_MARTIAL_ARTS: [&str; 6] = [
    "eight_extremities_collapse",
    "dragon_elephant_fist",
    "vajra_meteor_step",
    "blood_furnace_breath",
    "star_plucking_suplex",
    "indestructible_vajra_bell",
];

pub const fn unbound_tier_roman(tier: u8) -> &'static str {
    match tier {
        1 => "I",
        2 => "II",
        3 => "III",
        4 => "IV",
        _ => "",
    }
}

pub const fn unbound_tier_label(tier: u8) -> &'static str {
    match tier {
        1 => "10. Shackles-Shattered Sovereign (Unbound I)",
        2 => "11. Calamity-Blood Asura (Unbound II)",
        3 => "12. Star-Crushing Flesh Saint (Unbound III)",
        4 => "13. Eternal World-Breaker Titan (Unbound IV)",
        _ => "None",
    }
}

pub const fn unbound_required_crucible(cur_unbound_tier: u8) -> i32 {
    match cur_unbound_tier {
        0 => 7_500,
        1 => 12_000,
        2 => 19_000,
        3 => 30_000,
        _ => 0,
    }
}

pub fn is_pure_rootless(world: &World, actor: Entity) -> bool {
    world.get::<SpiritRoot>(actor).is_some_and(|r| r.0 == "no_root")
        && world.get::<GraftedOrgans>(actor).is_none_or(|g| g.chimera_root.is_none())
}

pub fn unbound_flesh_tier_of(world: &World, actor: Entity) -> u8 {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return 0;
    }
    world
        .get_resource::<AscensionPathsState>()
        .map_or(0, |ap| ap.tixiu.unbound_flesh_tier.min(UNBOUND_MAX_TIER))
}

pub fn has_hybrid_graft_scar(world: &World, actor: Entity) -> bool {
    world.get::<DirectPlayerControl>(actor).is_some()
        && world
            .get_resource::<AscensionPathsState>()
            .is_some_and(|ap| ap.tixiu.hybrid_graft_scar)
}

pub fn unbound_anti_qi_reduction_pct(world: &World, defender: Entity) -> i32 {
    let tier = unbound_flesh_tier_of(world, defender);
    if tier == 0 {
        return 0;
    }
    let raw = 30 + (tier as i32) * 10;
    if has_hybrid_graft_scar(world, defender) { raw / 2 } else { raw }
}

pub fn body_path_lifespan_floor(world: &World, actor: Entity) -> u32 {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return 0;
    }
    let Some(ap) = world.get_resource::<AscensionPathsState>() else { return 0 };
    if ap.tixiu.unbound_flesh_tier >= 1 {
        return match ap.tixiu.unbound_flesh_tier {
            1 => 1_500,
            2 => 4_200,
            3 => 12_000,
            _ => 99_999,
        };
    }
    match ap.tixiu.realm.tier() {
        6 => 300,
        7 => 600,
        8 => 1_200,
        9 => 1_800,
        _ => 0,
    }
}

fn shattered_dantian_vow_multiplier(world: &World, actor: Entity, base_gain: i32) -> i32 {
    let boosted = world
        .get_resource::<AscensionPathsState>()
        .is_some_and(|ap| ap.tixiu.shattered_dantian_vow)
        && crate::meridians::is_dantian_shattered(world, actor);
    if boosted { (base_gain * 5 / 4).max(base_gain + 1) } else { base_gain }
}

fn learn_zero_qi_arts(world: &mut World, actor: Entity) -> usize {
    if world.get::<Techniques>(actor).is_none() {
        world.entity_mut(actor).insert(Techniques(Vec::new()));
    }
    let reg_ids: Vec<String> = {
        let reg = world.resource::<crate::content::ContentRegistry>();
        ZERO_QI_MARTIAL_ARTS
            .iter()
            .filter(|id| reg.techniques.contains_key(**id))
            .map(|id| (*id).to_string())
            .collect()
    };
    let mut learned = 0usize;
    if let Some(mut tech) = world.get_mut::<Techniques>(actor) {
        for id in reg_ids {
            if !tech.0.contains(&id) && tech.0.len() < 8 {
                tech.0.push(id);
                learned += 1;
            }
        }
    }
    learned
}

/// 5 anatomical regions forged independently on the *Ti Xiu* scroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyRegion {
    Crown,
    Arms,
    Spine,
    BloodFurnace,
    Legs,
}

impl BodyRegion {
    pub const ALL: [Self; 5] = [
        Self::Crown,
        Self::Arms,
        Self::Spine,
        Self::BloodFurnace,
        Self::Legs,
    ];

    pub const fn idx(self) -> usize {
        match self {
            Self::Crown => 0,
            Self::Arms => 1,
            Self::Spine => 2,
            Self::BloodFurnace => 3,
            Self::Legs => 4,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Crown => "Crown (Will)",
            Self::Arms => "Arms (Smash)",
            Self::Spine => "Spine (Balance)",
            Self::BloodFurnace => "Blood-Furnace (Core)",
            Self::Legs => "Legs (Unroot)",
        }
    }

    pub const fn short(self) -> &'static str {
        match self {
            Self::Crown => "Crown",
            Self::Arms => "Arms",
            Self::Spine => "Spine",
            Self::BloodFurnace => "Furnace",
            Self::Legs => "Legs",
        }
    }
}

/// Yao-King Dharma Totem imprinted into a Body-Tempering cultivator's bloodline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum YaoDharmaTotem {
    #[default]
    None,
    DragonElephant,
    VajraApe,
    WhiteTiger,
    BasaltTortoise,
}

impl YaoDharmaTotem {
    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::DragonElephant => "Dragon-Elephant (Titan Might)",
            Self::VajraApe => "Vajra Ape (Leap & Shock)",
            Self::WhiteTiger => "White Tiger (Rend & Crit)",
            Self::BasaltTortoise => "Basalt Tortoise (Thunder Bastion)",
        }
    }
}

/// Second Soul-Severing Dao choice: ruthless severing vs defiant passionate preservation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoulSeveringChoice {
    RuthlessWangQing,
    PassionateYouQing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TiXiuTrack {
    pub realm: BodyTemperingRealm,
    pub blood_vitality: i32,
    pub max_blood_vitality: i32,
    pub crucible_progress: i32,
    pub shackles_worn: bool,
    pub unlatched_burst_turns: u16,
    #[serde(default)]
    pub last_temper_tick: u64,
    #[serde(default)]
    pub unbound_flesh_tier: u8,
    #[serde(default)]
    pub hybrid_graft_scar: bool,
    #[serde(default)]
    pub shattered_dantian_vow: bool,
    #[serde(default)]
    pub vajra_bell_turns: u16,
    // Phase 8 anatomical forging, overdrive & Yao-King totem:
    #[serde(default)]
    pub region_tiers: [u8; 5],
    #[serde(default)]
    pub region_exp: [i32; 5],
    #[serde(default)]
    pub over_temper_streak: u8,
    #[serde(default)]
    pub overdrive_turns: u16,
    #[serde(default)]
    pub exhaustion_turns: u16,
    #[serde(default)]
    pub dharma_totem: YaoDharmaTotem,
    #[serde(default)]
    pub body_stance_ticks: u8,
}

impl Default for TiXiuTrack {
    fn default() -> Self {
        Self {
            realm: BodyTemperingRealm::Untempered,
            blood_vitality: 25,
            max_blood_vitality: 35,
            crucible_progress: 0,
            shackles_worn: false,
            unlatched_burst_turns: 0,
            last_temper_tick: 0,
            unbound_flesh_tier: 0,
            hybrid_graft_scar: false,
            shattered_dantian_vow: false,
            vajra_bell_turns: 0,
            region_tiers: [0; 5],
            region_exp: [0; 5],
            over_temper_streak: 0,
            overdrive_turns: 0,
            exhaustion_turns: 0,
            dharma_totem: YaoDharmaTotem::None,
            body_stance_ticks: 0,
        }
    }
}

/// Active turns remaining on the Zero-Qi *Iron-Bell / Indestructible Vajra Bell* defensive counter stance.
pub fn active_vajra_bell_turns(world: &World, entity: Entity) -> u16 {
    if world.get::<DirectPlayerControl>(entity).is_none() {
        return 0;
    }
    world
        .get_resource::<AscensionPathsState>()
        .map_or(0, |ap| ap.tixiu.vajra_bell_turns)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoulSovereignTrack {
    pub soul_tier: u8,
    pub soul_force: i32,
    pub max_soul_force: i32,
    pub astral_projection_turns: u16,
    pub illusion_domain_turns: u16,
    pub telekinetic_blades: u8,
    #[serde(default)]
    pub soul_exp: i32,
    #[serde(default)]
    pub last_refine_tick: u64,
    // Phase 8 Three Soul-Severings (San Zhan) & Grid-Real Soul Arts:
    #[serde(default)]
    pub severings: [bool; 3],
    #[serde(default)]
    pub active_severing_trial: Option<u8>,
    #[serde(default)]
    pub active_severing_choice: Option<SoulSeveringChoice>,
    #[serde(default)]
    pub severed_bond_sid: Option<u64>,
    #[serde(default)]
    pub fenshen_sid: Option<u64>,
    #[serde(default)]
    pub fenshen_guard_mode: bool,
    #[serde(default)]
    pub bound_blade_sids: Vec<u64>,
    #[serde(default)]
    pub yin_soul_anchor_sid: Option<u64>,
    #[serde(default)]
    pub yin_soul_anchor_pos: Option<GridPos>,
    #[serde(default)]
    pub yin_soul_turns: u16,
    #[serde(default)]
    pub decoy_sids: Vec<u64>,
    #[serde(default)]
    pub soul_stance_ticks: u8,
}

impl Default for SoulSovereignTrack {
    fn default() -> Self {
        Self {
            soul_tier: 0,
            soul_force: 20,
            max_soul_force: 30,
            astral_projection_turns: 0,
            illusion_domain_turns: 0,
            telekinetic_blades: 0,
            soul_exp: 0,
            last_refine_tick: 0,
            severings: [false; 3],
            active_severing_trial: None,
            active_severing_choice: None,
            severed_bond_sid: None,
            fenshen_sid: None,
            fenshen_guard_mode: false,
            bound_blade_sids: Vec::new(),
            yin_soul_anchor_sid: None,
            yin_soul_anchor_pos: None,
            yin_soul_turns: 0,
            decoy_sids: Vec::new(),
            soul_stance_ticks: 0,
        }
    }
}

pub const fn soul_tier_required_exp(tier: u8) -> i32 {
    match tier {
        0 => 70,
        1 => 160,
        2 => 320,
        3 => 600,
        4 => 1050,
        5 => 1750,
        _ => 0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum XinmoHostImpulse {
    #[default]
    Observe,
    ProvokeRival,
    SeekSolitude,
    HoardGreed,
}

impl XinmoHostImpulse {
    pub const ALL: [Self; 4] = [
        Self::Observe,
        Self::ProvokeRival,
        Self::SeekSolitude,
        Self::HoardGreed,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Observe => "observe",
            Self::ProvokeRival => "provoke_rival",
            Self::SeekSolitude => "seek_solitude",
            Self::HoardGreed => "hoard_greed",
        }
    }

    pub fn from_id(s: &str) -> Self {
        match s {
            "provoke_rival" => Self::ProvokeRival,
            "seek_solitude" => Self::SeekSolitude,
            "hoard_greed" => Self::HoardGreed,
            _ => Self::Observe,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Observe => "Observe Silently",
            Self::ProvokeRival => "Provoke Wrath",
            Self::SeekSolitude => "Seek Solitude",
            Self::HoardGreed => "Feed Greed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct XinmoDemonSeed {
    pub sid: u64,
    pub name: String,
    pub realm: String,
    pub faction: String,
    pub site_id: u32,
    pub site_name: String,
    pub sprite: String,
    pub portrait: Option<Portrait>,
    pub planted_day: u32,
    pub ripeness: u8,
    pub is_synthetic: bool,
}

impl Default for XinmoDemonSeed {
    fn default() -> Self {
        Self {
            sid: 0,
            name: "Dormant Vessel".to_string(),
            realm: "qi_condensation".to_string(),
            faction: "willow_ford".to_string(),
            site_id: 0,
            site_name: "Unknown".to_string(),
            sprite: "wanderer".to_string(),
            portrait: None,
            planted_day: 1,
            ripeness: 10,
            is_synthetic: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct XinmoTrack {
    pub host_name: String,
    pub host_realm: String,
    pub host_obsession: u8,
    pub erosion: i32,
    pub seized_body: bool,
    pub masquerade: i32,
    pub demon_seeds: u8,
    pub in_mind_sea: bool,
    pub return_pos: Option<GridPos>,
    pub saved_outer_snapshot: Option<Box<SiteSnapshot>>,
    // Phase 20D: True Parasitic Heart Demon state
    pub riding_host: bool,
    pub host_sid: Option<u64>,
    pub host_faction: String,
    pub host_sprite: Option<String>,
    pub true_demon_name: String,
    pub stolen_identity_active: bool,
    pub whisper_impulse: XinmoHostImpulse,
    pub seeded_hosts: Vec<XinmoDemonSeed>,
    pub vessels_claimed: u32,
    pub suspicion_warnings: u8,
}

impl Default for XinmoTrack {
    fn default() -> Self {
        Self {
            host_name: "Senior Disciple Lin Xuan".to_string(),
            host_realm: "foundation_establishment".to_string(),
            host_obsession: 64,
            erosion: 25,
            seized_body: false,
            masquerade: 85,
            demon_seeds: 0,
            in_mind_sea: false,
            return_pos: None,
            saved_outer_snapshot: None,
            riding_host: false,
            host_sid: None,
            host_faction: String::new(),
            host_sprite: None,
            true_demon_name: String::new(),
            stolen_identity_active: false,
            whisper_impulse: XinmoHostImpulse::Observe,
            seeded_hosts: Vec::new(),
            vessels_claimed: 0,
            suspicion_warnings: 0,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Resource, Serialize, Deserialize)]
#[serde(default)]
pub struct AscensionPathsState {
    pub tixiu: TiXiuTrack,
    pub soul: SoulSovereignTrack,
    pub xinmo: XinmoTrack,
}

/// `(max_hp_bonus, melee_dmg_bonus, armor_bonus, speed_delta)` from active V3.6 Body-Tempering & Pure Soul paths.
pub fn tixiu_and_soul_bonuses(world: &World, actor: Entity) -> (i32, i32, i32, i32) {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return (0, 0, 0, 0);
    }
    let Some(ap) = world.get_resource::<AscensionPathsState>() else {
        return (0, 0, 0, 0);
    };
    let tier = (ap.tixiu.realm.tier() as usize).min(9);
    let soul_tier = (ap.soul.soul_tier as usize).min(6);
    const TIXIU_HP: [i32; 10] = [0, 24, 70, 180, 480, 1300, 3500, 9500, 25000, 65000];
    const TIXIU_DMG: [i32; 10] = [0, 4, 10, 24, 56, 135, 320, 780, 1900, 4600];
    const TIXIU_ARM: [i32; 10] = [0, 2, 6, 14, 34, 82, 195, 480, 1180, 2900];
    const UNBOUND_ADD_HP: [i32; 5] = [0, 145_000, 560_000, 2_050_000, 6_750_000];
    const UNBOUND_ADD_DMG: [i32; 5] = [0, 9_500, 34_000, 112_000, 340_000];
    const UNBOUND_ADD_ARM: [i32; 5] = [0, 5_600, 21_500, 70_000, 202_000];
    const UNBOUND_ADD_SPD: [i32; 5] = [0, 15, 25, 35, 50];
    const SOUL_BLADE_DMG: [i32; 7] = [2, 4, 10, 28, 80, 240, 700];
    let ut = (ap.tixiu.unbound_flesh_tier as usize).min(UNBOUND_MAX_TIER as usize);
    let scar_pct: i64 = if ap.tixiu.hybrid_graft_scar { 50 } else { 100 };
    let add_hp = ((UNBOUND_ADD_HP[ut] as i64) * scar_pct / 100) as i32;
    let add_dmg = ((UNBOUND_ADD_DMG[ut] as i64) * scar_pct / 100) as i32;
    let add_arm = ((UNBOUND_ADD_ARM[ut] as i64) * scar_pct / 100) as i32;
    let add_spd = ((UNBOUND_ADD_SPD[ut] as i64) * scar_pct / 100) as i32;
    let burst = if ap.tixiu.unlatched_burst_turns > 0 {
        ((TIXIU_DMG[tier] + add_dmg) / 3).max(4)
    } else {
        0
    };
    let region_sum: i32 = ap.tixiu.region_tiers.iter().map(|t| *t as i32).sum();
    let totem_hp = match ap.tixiu.dharma_totem {
        YaoDharmaTotem::DragonElephant => 35,
        YaoDharmaTotem::BasaltTortoise => 25,
        _ => 0,
    };
    let totem_dmg = match ap.tixiu.dharma_totem {
        YaoDharmaTotem::DragonElephant => 12,
        YaoDharmaTotem::WhiteTiger => 16,
        YaoDharmaTotem::VajraApe => 8,
        _ => 0,
    };
    let totem_arm = match ap.tixiu.dharma_totem {
        YaoDharmaTotem::BasaltTortoise => 18,
        YaoDharmaTotem::DragonElephant => 6,
        _ => 0,
    };
    let hp_bonus = TIXIU_HP[tier]
        .saturating_add(add_hp)
        .saturating_add(ap.tixiu.region_tiers[BodyRegion::BloodFurnace.idx()] as i32 * 18)
        .saturating_add(totem_hp);
    let mut dmg_bonus = TIXIU_DMG[tier]
        .saturating_add(add_dmg)
        .saturating_add(burst)
        .saturating_add(ap.tixiu.region_tiers[BodyRegion::Arms.idx()] as i32 * 5)
        .saturating_add(totem_dmg)
        .saturating_add((ap.soul.telekinetic_blades as i32) * SOUL_BLADE_DMG[soul_tier]);
    if ap.tixiu.overdrive_turns > 0 {
        dmg_bonus = dmg_bonus.saturating_add((dmg_bonus * 45 / 100).max(12));
    } else if ap.tixiu.exhaustion_turns > 0 {
        dmg_bonus = (dmg_bonus * 80 / 100).max(0);
    }
    let armor_bonus = TIXIU_ARM[tier]
        .saturating_add(add_arm)
        .saturating_add(region_sum * 2)
        .saturating_add(ap.tixiu.region_tiers[BodyRegion::Spine.idx()] as i32 * 4)
        .saturating_add(totem_arm);
    let od_spd = if ap.tixiu.overdrive_turns > 0 {
        20
    } else if ap.tixiu.exhaustion_turns > 0 {
        -15
    } else {
        0
    };
    let totem_spd = if ap.tixiu.dharma_totem == YaoDharmaTotem::VajraApe { 10 } else { 0 };
    let speed_delta = if ap.tixiu.shackles_worn {
        -20
    } else if burst > 0 {
        25
    } else {
        0
    } + add_spd
        + od_spd
        + totem_spd
        + (ap.tixiu.region_tiers[BodyRegion::Legs.idx()] as i32 * 3)
        + (ap.soul.soul_tier as i32) * 2;
    (hp_bonus, dmg_bonus, armor_bonus, speed_delta)
}

/// True when *Ti Xiu* Blood-Qi furnace (Realm 4+: Visceral Blood-Furnace) incinerates pill toxins, poison mist & hostile soul seizure.
pub fn tixiu_incinerates_poison_and_possession(world: &World, actor: Entity) -> bool {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return false;
    }
    world
        .get_resource::<AscensionPathsState>()
        .is_some_and(|ap| ap.tixiu.realm >= BodyTemperingRealm::VisceralBloodFurnace)
}

/// Gain crucible progress while training or fighting wearing 500 kg Black-Iron Shackles.
pub fn on_shackled_exertion(world: &mut World, attacker: Entity) {
    if world.get::<DirectPlayerControl>(attacker).is_none() {
        return;
    }
    let carried = crate::items::carried_weight(world, attacker);
    let cap = crate::items::effective_capacity(world, attacker).max(1.0);
    if carried > cap * 0.75 {
        crate::skills::practice(world, attacker, crate::skills::SkillId::Weightlifting, 1);
    }
    let gain = shattered_dantian_vow_multiplier(world, attacker, 3);
    let worn = {
        let Some(mut ap) = world.get_resource_mut::<AscensionPathsState>() else { return };
        if ap.tixiu.shackles_worn {
            ap.tixiu.crucible_progress += gain;
            ap.tixiu.blood_vitality = (ap.tixiu.blood_vitality + 1).min(ap.tixiu.max_blood_vitality);
            true
        } else {
            false
        }
    };
    if worn {
        crate::skills::practice(world, attacker, crate::skills::SkillId::Weightlifting, 2);
    }
}

/// Phase 20D: Physically seize a target NPC vessel (stealing name, portrait, sprite,
/// realm if higher, faction, wallet, gear, and social bonds, despawning the original NPC).
#[allow(clippy::too_many_arguments)]
pub(crate) fn steal_npc_vessel_body(
    world: &mut World,
    content: &ContentRegistry,
    player: Entity,
    target_sid: Option<u64>,
    fallback_name: &str,
    fallback_realm: &str,
    fallback_faction: &str,
    fallback_sprite: Option<&str>,
    fallback_portrait: Option<Portrait>,
    initial_masquerade: i32,
) -> String {
    let player_sid = world.get::<StableId>(player).map_or(0, |s| s.0);
    let player_ord = world
        .get::<Cultivation>(player)
        .and_then(|c| content.realms.get(&c.realm))
        .map_or(0, |r| r.order);

    let live_host = target_sid.and_then(|ts| {
        world
            .iter_entities()
            .find(|e| {
                e.id() != player
                    && e.get::<Dead>().is_none()
                    && e.get::<StableId>().is_some_and(|s| s.0 == ts)
            })
            .map(|e| e.id())
    });

    let mut final_name = fallback_name.to_string();
    let mut final_realm = fallback_realm.to_string();
    let mut final_faction = fallback_faction.to_string();
    let mut final_sprite = fallback_sprite.map(str::to_string);
    let mut vessel_pos = world.get::<GridPos>(player).copied().unwrap_or_default();

    if let Some(he) = live_host {
        if let Some(gp) = world.get::<GridPos>(he).copied() {
            vessel_pos = gp;
        }
        let h_name = world.get::<DisplayName>(he).map(|d| d.0.clone());
        let h_app = world.get::<Appearance>(he).cloned();
        let h_port = world.get::<Portrait>(he).cloned();
        let h_pers = world.get::<Persona>(he).cloned();
        let h_realm = world.get::<Cultivation>(he).map(|c| c.realm.clone());
        let h_root = world.get::<SpiritRoot>(he).cloned();
        let h_phys = world.get::<InnatePhysiques>(he).cloned();
        let h_fac = world.get::<Faction>(he).map(|f| f.0.clone());
        let h_wallet = world.get::<Wallet>(he).copied();

        let mut stolen_items: Vec<Entity> = world
            .get::<Inventory>(he)
            .map(|inv| inv.items.clone())
            .unwrap_or_default();
        if let Some(body) = world.get::<Body>(he) {
            for it in body.equipped() {
                if !stolen_items.contains(&it) {
                    stolen_items.push(it);
                }
            }
        }
        for &it in &stolen_items {
            if let Ok(mut iem) = world.get_entity_mut(it) {
                iem.remove::<GridPos>();
            }
        }
        if let Some(mut pinv) = world.get_mut::<Inventory>(player) {
            for it in stolen_items {
                if !pinv.items.contains(&it) {
                    pinv.items.push(it);
                }
            }
        }
        if let Some(w) = h_wallet {
            if let Some(mut pw) = world.get_mut::<Wallet>(player) {
                pw.copper = pw.copper.saturating_add(w.copper);
                pw.low_stones = pw.low_stones.saturating_add(w.low_stones);
                pw.mid_stones = pw.mid_stones.saturating_add(w.mid_stones);
                pw.high_stones = pw.high_stones.saturating_add(w.high_stones);
                pw.immortal_jade = pw.immortal_jade.saturating_add(w.immortal_jade);
            } else {
                world.entity_mut(player).insert(w);
            }
        }
        if let Some(nm) = h_name {
            final_name = nm.clone();
            world.entity_mut(player).insert(DisplayName(nm));
        }
        if let Some(app) = h_app {
            final_sprite = app.sprite.clone();
            world.entity_mut(player).insert(app);
        }
        if let Some(port) = h_port {
            world.entity_mut(player).insert(port);
        }
        if let Some(pers) = h_pers {
            world.entity_mut(player).insert(pers);
        }
        if let Some(ref r_id) = h_realm {
            final_realm = r_id.clone();
            let t_ord = content.realms.get(r_id).map_or(0, |r| r.order);
            if t_ord > player_ord
                && let Some(mut c) = world.get_mut::<Cultivation>(player)
            {
                c.realm = r_id.clone();
            }
        }
        if let Some(rt) = h_root {
            world.entity_mut(player).insert(rt);
        }
        if let Some(ph) = h_phys {
            world.entity_mut(player).insert(ph);
        }
        if let Some(ref fac) = h_fac {
            final_faction = fac.clone();
            world.entity_mut(player).insert(Faction(fac.clone()));
            if !fac.is_empty()
                && let Some(mut rep) = world.get_resource_mut::<crate::social::Reputation>()
            {
                let cur = rep.get(fac);
                if cur < 15 {
                    rep.add(fac, 15 - cur);
                }
            }
        }
        // Remap SocialGraph ties from victim onto the player (no self-links).
        if let Some(ts) = target_sid
            && player_sid != 0
            && ts != player_sid
            && let Some(mut sg) = world.get_resource_mut::<crate::social::SocialGraph>()
        {
            if let Some(outgoing) = sg.relations.remove(&ts) {
                for (other, rel) in outgoing {
                    if other == player_sid || other == ts {
                        continue;
                    }
                    let dst = sg.relations.entry(player_sid).or_default().entry(other).or_default();
                    dst.bonds.extend(rel.bonds.iter().copied());
                    for mem in &rel.memories {
                        if !dst.memories.iter().any(|m| m.reason == mem.reason) {
                            dst.memories.push(mem.clone());
                        }
                    }
                }
            }
            let inbound_keys: Vec<u64> = sg.relations.keys().copied().collect();
            for other in inbound_keys {
                if other == player_sid || other == ts {
                    continue;
                }
                let removed = sg
                    .relations
                    .get_mut(&other)
                    .and_then(|map| map.remove(&ts));
                if let Some(rel) = removed {
                    let dst = sg.relations.entry(other).or_default().entry(player_sid).or_default();
                    dst.bonds.extend(rel.bonds.iter().copied());
                    for mem in rel.memories {
                        if !dst.memories.iter().any(|m| m.reason == mem.reason) {
                            dst.memories.push(mem);
                        }
                    }
                }
            }
            sg.names.insert(player_sid, final_name.clone());
        }
        world.entity_mut(player).insert((vessel_pos, BlocksMovement));
        if let Ok(em) = world.get_entity_mut(he) {
            em.despawn();
        }
    } else {
        if !final_name.is_empty() {
            world.entity_mut(player).insert(DisplayName(final_name.clone()));
        }
        if let Some(ref sp) = final_sprite
            && let Some(mut app) = world.get_mut::<Appearance>(player)
        {
            app.sprite = Some(sp.clone());
        }
        if let Some(port) = fallback_portrait {
            world.entity_mut(player).insert(port);
        }
        if !final_faction.is_empty() {
            world.entity_mut(player).insert(Faction(final_faction.clone()));
        }
        let f_ord = content.realms.get(&final_realm).map_or(0, |r| r.order);
        if f_ord > player_ord
            && content.realms.contains_key(&final_realm)
            && let Some(mut c) = world.get_mut::<Cultivation>(player)
        {
            c.realm = final_realm.clone();
        }
        world.entity_mut(player).insert(BlocksMovement);
    }

    if let Some(mut ap) = world.get_resource_mut::<AscensionPathsState>() {
        ap.xinmo.riding_host = false;
        ap.xinmo.seized_body = true;
        ap.xinmo.stolen_identity_active = true;
        ap.xinmo.masquerade = initial_masquerade.clamp(0, 100);
        ap.xinmo.vessels_claimed = ap.xinmo.vessels_claimed.saturating_add(1);
        ap.xinmo.suspicion_warnings = 0;
        ap.xinmo.host_sid = target_sid;
        ap.xinmo.host_name = final_name.clone();
        ap.xinmo.host_realm = final_realm.clone();
        ap.xinmo.host_faction = final_faction;
        ap.xinmo.host_sprite = final_sprite;
        ap.xinmo.demon_seeds = ap.xinmo.seeded_hosts.len() as u8;
    }
    if let Some(mut nh) = world.get_mut::<NonHumanState>(player) {
        nh.live_host_sid = target_sid;
    }
    crate::cultivation::recompute_stats(world, player);
    if let Some(mut pv) = world.get_resource_mut::<PlayerVision>() {
        pv.has_player = true;
    }
    world
        .resource_mut::<crate::scene_popups::ScenePopupQueue>()
        .push_vfx(crate::scene_popups::VfxEvent::CellBurst {
            cx: vessel_pos.x,
            cy: vessel_pos.y,
            cells: vec![(vessel_pos.x, vessel_pos.y)],
            motif: "soul_ring".to_string(),
            color_slot: 27,
            shockwave: true,
        });
    final_name
}

/// Phase 20D: On lethal damage to a Heart Demon player with planted Demon-Seeds,
/// shatter the doomed vessel and escape into the ripest dormant seed body.
pub fn try_xinmo_seed_escape_on_death(world: &mut World, dead_player: Entity) -> bool {
    if world.get::<DirectPlayerControl>(dead_player).is_none()
        || species_of(world, dead_player) != PlayableSpecies::HeartDemon
    {
        return false;
    }
    let popped = {
        let Some(mut ap) = world.get_resource_mut::<AscensionPathsState>() else {
            return false;
        };
        if !ap.xinmo.seeded_hosts.is_empty() {
            let best_idx = ap
                .xinmo
                .seeded_hosts
                .iter()
                .enumerate()
                .max_by_key(|(_, s)| (s.ripeness, s.sid))
                .map(|(i, _)| i)
                .unwrap_or(0);
            let s = ap.xinmo.seeded_hosts.remove(best_idx);
            ap.xinmo.demon_seeds = ap.xinmo.seeded_hosts.len() as u8;
            Some(s)
        } else if ap.xinmo.demon_seeds > 0 {
            ap.xinmo.demon_seeds -= 1;
            Some(XinmoDemonSeed {
                name: "Dormant Demon-Seed".to_string(),
                realm: ap.xinmo.host_realm.clone(),
                faction: ap.xinmo.host_faction.clone(),
                is_synthetic: true,
                ..Default::default()
            })
        } else {
            None
        }
    };
    let Some(seed) = popped else { return false };
    let content = world.resource::<ContentRegistry>().clone();
    let vname = steal_npc_vessel_body(
        world,
        &content,
        dead_player,
        (seed.sid != 0).then_some(seed.sid),
        &seed.name,
        &seed.realm,
        &seed.faction,
        Some(seed.sprite.as_str()),
        seed.portrait.clone(),
        78,
    );
    if let Some(mut hp) = world.get_mut::<Health>(dead_player) {
        hp.current = (hp.max * 75 / 100).max(1);
    }
    let pos = world.get::<GridPos>(dead_player).copied().unwrap_or_default();
    world
        .resource_mut::<crate::scene_popups::ScenePopupQueue>()
        .push_vfx(crate::scene_popups::VfxEvent::TribulationPillar {
            x: pos.x,
            y: pos.y,
            shockwave: true,
        });
    push_log(
        world,
        format!("Death shatters your shell, yet your Xinmo consciousness flares into dormant Demon-Seed [{vname}] (75% HP, 78% Masquerade)!"),
    );
    true
}

/// Thunder lightning or Blood-Furnace Body-Saints shatter a Heart Demon's Social Masquerade.
pub fn apply_xinmo_counter_exposure(world: &mut World, target: Entity, is_thunder_or_blood_saint: bool) {
    if !is_thunder_or_blood_saint || species_of(world, target) != PlayableSpecies::HeartDemon {
        return;
    }
    if let Some(mut ap) = world.get_resource_mut::<AscensionPathsState>()
        && ap.xinmo.seized_body
    {
        ap.xinmo.masquerade = (ap.xinmo.masquerade - 25).max(0);
    }
}

/// Per-turn duration countdown for shackles burst, overdrive, exhaustion, astral projection, and illusion domain.
pub fn tick_ascension_paths(world: &mut World) {
    {
        let Some(mut ap) = world.get_resource_mut::<AscensionPathsState>() else { return };
        ap.tixiu.unlatched_burst_turns = ap.tixiu.unlatched_burst_turns.saturating_sub(1);
        ap.tixiu.vajra_bell_turns = ap.tixiu.vajra_bell_turns.saturating_sub(1);
        if ap.tixiu.overdrive_turns > 0 {
            ap.tixiu.overdrive_turns -= 1;
            if ap.tixiu.overdrive_turns == 0 {
                ap.tixiu.exhaustion_turns = ap.tixiu.exhaustion_turns.max(12);
            }
        } else {
            ap.tixiu.exhaustion_turns = ap.tixiu.exhaustion_turns.saturating_sub(1);
        }
        ap.soul.astral_projection_turns = ap.soul.astral_projection_turns.saturating_sub(1);
        ap.soul.illusion_domain_turns = ap.soul.illusion_domain_turns.saturating_sub(1);
    }
    crate::crucible_soul_depth::tick_crucible_and_soul_depth(world);
    crate::heaven_court_depth::tick_heaven_planar_laws(world);
    crate::skills::tick_skill_buffs(world);
}

fn consume_one_inventory_item(world: &mut World, actor: Entity, ids: &[&str]) -> Option<String> {
    let inv = world.get::<Inventory>(actor)?.items.clone();
    for item_e in inv {
        if crate::storage_stacking::item_locked(world, item_e) {
            continue;
        }
        if let Some(kind) = world.get::<ItemKind>(item_e).map(|k| k.0.clone())
            && ids.contains(&kind.as_str())
        {
            if let Some(mut inv_mut) = world.get_mut::<Inventory>(actor) {
                inv_mut.items.retain(|e| *e != item_e);
            }
            world.despawn(item_e);
            return Some(kind);
        }
    }
    None
}

impl Simulation {
    pub fn ascension_paths(&self) -> &AscensionPathsState {
        self.world().resource::<AscensionPathsState>()
    }

    pub fn ascension_path_action(&mut self, act: AscensionPathAction) -> Result<String, String> {
        self.ascension_path_action_inner(act, true)
    }

    pub(crate) fn ascension_path_action_inner(&mut self, act: AscensionPathAction, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
        let is_xinmo = species_of(self.world(), player) == PlayableSpecies::HeartDemon;

        let msg = match act {
            AscensionPathAction::FeastBeastMeat => {
                let consumed = consume_one_inventory_item(
                    self.world_mut(),
                    player,
                    &[
                        "beast_core",
                        "ginseng_beast_broth",
                        "braised_spirit_carp",
                        "blood_tempering_pill",
                        "spirit_carp",
                        "lingzhi",
                        "meat_bun",
                    ],
                )
                .ok_or("Need unlocked beast meat, Spirit Carp, Lingzhi, Meat Bun, Broth, or Beast Core to fuel a flesh-feast.")?;
                if matches!(
                    consumed.as_str(),
                    "ginseng_beast_broth" | "braised_spirit_carp" | "spirit_carp" | "meat_bun" | "beast_core"
                ) {
                    crate::sect_politics::record_monastic_precept_breach(
                        self.world_mut(),
                        player,
                        "feasting on beast meat",
                    );
                }
                let high_grade = matches!(
                    consumed.as_str(),
                    "beast_core" | "ginseng_beast_broth" | "blood_tempering_pill"
                );
                let (vit_gain, raw_cp_gain) = if high_grade { (32, 38) } else { (20, 22) };
                let cp_gain = shattered_dantian_vow_multiplier(self.world(), player, raw_cp_gain);
                self.world_mut().resource_mut::<GameTime>().ticks += 120;
                let (bv, max_bv, cp) = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.blood_vitality = (ap.tixiu.blood_vitality + vit_gain).min(ap.tixiu.max_blood_vitality);
                    ap.tixiu.crucible_progress += cp_gain;
                    (ap.tixiu.blood_vitality, ap.tixiu.max_blood_vitality, ap.tixiu.crucible_progress)
                };
                crate::persona_stats::grow_persona_stat(
                    self.world_mut(),
                    player,
                    crate::persona_stats::PersonaAttr::Constitution,
                    1,
                    "feasting on beast marrow",
                );
                format!("Devoured [{consumed}] in a raging flesh-feast (+{cp_gain} Crucible -> {cp}, Blood-Vitality {bv}/{max_bv}).")
            }
            AscensionPathAction::BoilingYaoBloodBath => {
                let essence = consume_one_inventory_item(
                    self.world_mut(),
                    player,
                    &["yao_blood_tub_essence", "blood_tempering_pill", "beast_core"],
                )
                .ok_or("Need unlocked Yao-Blood Essence, Blood-Tempering Pill, or Beast Core for a boiling blood bath.")?;
                let raw_cp_gain = if essence == "yao_blood_tub_essence" { 75 } else { 55 };
                let cp_gain = shattered_dantian_vow_multiplier(self.world(), player, raw_cp_gain);
                let strain = self
                    .world()
                    .get::<Health>(player)
                    .map_or(1, |h| (h.max * 15 / 100).max(1));
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = (h.current - strain).max(1);
                }
                self.world_mut().resource_mut::<GameTime>().ticks += 240;
                let cp = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.blood_vitality = (ap.tixiu.blood_vitality + 15).min(ap.tixiu.max_blood_vitality);
                    ap.tixiu.crucible_progress += cp_gain;
                    ap.tixiu.crucible_progress
                };
                crate::persona_stats::grow_persona_stat(
                    self.world_mut(),
                    player,
                    crate::persona_stats::PersonaAttr::Willpower,
                    1,
                    "enduring a boiling Yao-blood bath",
                );
                format!("Submerged in boiling [{essence}] bath (-{strain} HP strain, +{cp_gain} Crucible -> {cp}).")
            }
            AscensionPathAction::ToggleWeightedShackles => {
                let worn = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.shackles_worn = !ap.tixiu.shackles_worn;
                    if !ap.tixiu.shackles_worn {
                        ap.tixiu.unlatched_burst_turns = 12;
                    }
                    ap.tixiu.shackles_worn
                };
                crate::cultivation::recompute_stats(self.world_mut(), player);
                if worn {
                    "Locked 500 kg Black-Iron Shackles onto ankles and wrists (-20 Speed, gains Crucible on combat!).".to_string()
                } else {
                    "Unlatched the 500 kg Shackles, explosive kinetic lightness surges (+25 Speed, +4 Dmg for 12 turns)!".to_string()
                }
            }
            AscensionPathAction::TemperInHazard(hazard) => {
                let now_tick = self.world().resource::<GameTime>().ticks;
                let (bv, last_tick) = {
                    let ap = self.world().resource::<AscensionPathsState>();
                    (ap.tixiu.blood_vitality, ap.tixiu.last_temper_tick)
                };
                if last_tick > 0 && now_tick < last_tick.saturating_add(80) {
                    let wait = last_tick.saturating_add(80) - now_tick;
                    return Err(format!("Sinews still smolder from crucible tempering, recover for {wait} more ticks first."));
                }
                let (hp_cur, hp_max) = self
                    .world()
                    .get::<Health>(player)
                    .map_or((10, 10), |h| (h.current, h.max.max(1)));
                if hp_cur * 100 / hp_max <= 35 {
                    return Err("Need >35% HP to endure a primordial crucible hazard.".to_string());
                }
                if bv < 15 {
                    return Err("Need at least 15 Blood-Vitality to temper inside a primordial hazard.".to_string());
                }
                let strain = (hp_max * 20 / 100).max(1);
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = (h.current - strain).max(1);
                }
                let cp_gain = shattered_dantian_vow_multiplier(self.world(), player, 48);
                let cp = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.blood_vitality -= 15;
                    ap.tixiu.crucible_progress += cp_gain;
                    ap.tixiu.last_temper_tick = now_tick.max(1);
                    ap.tixiu.crucible_progress
                };
                crate::persona_stats::grow_persona_stat(
                    self.world_mut(),
                    player,
                    crate::persona_stats::PersonaAttr::Willpower,
                    1,
                    &format!("tempering inside {}", hazard.label()),
                );
                format!(
                    "Tempered bone and viscera inside {} (-{strain} HP, +{cp_gain} Crucible -> {cp}).",
                    hazard.label()
                )
            }
            AscensionPathAction::BreakthroughBodyRealm => {
                let (next, req, cp) = {
                    let ap = self.world().resource::<AscensionPathsState>();
                    let cur = ap.tixiu.realm;
                    (cur.next(), cur.required_crucible(), ap.tixiu.crucible_progress)
                };
                let next_realm = next.ok_or("You already stand at the summit of Shatter-Void Body God!")?;
                if cp < req {
                    return Err(format!("Crucible tempering incomplete ({cp}/{req}) for {}.", next_realm.label()));
                }
                let (hp_cur, hp_max_before) = self
                    .world()
                    .get::<Health>(player)
                    .map_or((10, 10), |h| (h.current, h.max.max(1)));
                if hp_cur * 100 / hp_max_before < 75 {
                    return Err("Recover past 75% HP before enduring the Marrow-Fire Body Breakthrough Trial.".to_string());
                }
                let cat_used = if next_realm.tier() >= 4 {
                    Some(
                        consume_one_inventory_item(
                            self.world_mut(),
                            player,
                            &["beast_core", "blood_tempering_pill", "marrow_pill", "yao_blood_tub_essence"],
                        )
                        .ok_or_else(|| {
                            format!(
                                "{} (Tier {}) requires an unlocked Beast Core, Blood-Tempering Pill, Marrow Pill, or Yao-Blood Essence.",
                                next_realm.label(),
                                next_realm.tier()
                            )
                        })? )
                } else {
                    None
                };
                let atk_before = self.world().get::<Combat>(player).map_or(0, |c| c.damage.max)
                    .saturating_add(tixiu_and_soul_bonuses(self.world(), player).1);
                let arm_before = crate::items::total_armor(self.world(), player);
                let trial_dmg = ((hp_max_before as i64) * 30 / 100).max(1) as i32;
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = (h.current - trial_dmg).max(1);
                }
                self.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY;
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.crucible_progress -= req;
                    ap.tixiu.realm = next_realm;
                    ap.tixiu.max_blood_vitality += 25;
                    ap.tixiu.blood_vitality = ap.tixiu.max_blood_vitality;
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                let hp_max_after = self.world().get::<Health>(player).map_or(hp_max_before, |h| h.max);
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = (((h.max as i64) * 70 / 100) as i32).max(h.current);
                }
                let atk_after = self.world().get::<Combat>(player).map_or(atk_before, |c| c.damage.max)
                    .saturating_add(tixiu_and_soul_bonuses(self.world(), player).1);
                let arm_after = crate::items::total_armor(self.world(), player);
                let cat_line = cat_used
                    .map(|c| format!("Catalyst refined: [{c}]"))
                    .unwrap_or_else(|| "Catalyst: pure iron will".to_string());
                self.world_mut()
                    .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                    .push_scene(crate::scene_popups::ScenePopupData {
                        kind: "breakthrough".to_string(),
                        icon: "body".to_string(),
                        title: format!("Body Forged: {}", next_realm.label()),
                        subtitle: format!("Ti Xiu Tier {} · Marrow-Fire Survived", next_realm.tier()),
                        flavor: "Bone snaps and reforms with thunderous crackle as molten vitality scours away mortal weakness."
                            .to_string(),
                        lines: vec![
                            format!("Max HP: {hp_max_before} -> {hp_max_after} (+{})", hp_max_after - hp_max_before),
                            format!("Attack Power: {atk_before} -> {atk_after} (+{})", atk_after - atk_before),
                            format!("Defense / Armor: {arm_before} -> {arm_after} (+{})", arm_after - arm_before),
                            format!("Marrow-Fire Trial: -{trial_dmg} HP survived (stabilized at 70% HP)"),
                            cat_line,
                        ],
                        badges: vec!["Ti Xiu".to_string(), format!("Tier {}", next_realm.tier())],
                    });
                format!(
                    "Body-Tempering Breakthrough! Forged [{}] (survived -{trial_dmg} HP Marrow-Fire Trial; Max HP {hp_max_before}->{hp_max_after}).",
                    next_realm.label()
                )
            }
            AscensionPathAction::ShatterRootlessCeiling => {
                let (realm, cur_ut, cp) = {
                    let ap = self.world().resource::<AscensionPathsState>();
                    (ap.tixiu.realm, ap.tixiu.unbound_flesh_tier, ap.tixiu.crucible_progress)
                };
                if realm != BodyTemperingRealm::ShatterVoidBodyGod {
                    return Err("Reach 9. Shatter-Void Body God before shattering the mortal limit-break ceiling.".to_string());
                }
                if !is_pure_rootless(self.world(), player) {
                    return Err("Spiritual roots bind flesh to Heaven's Qi framework, only a pure Rootless mortal without spiritual roots can shatter past the 9th Body-God ceiling!".to_string());
                }
                if cur_ut >= UNBOUND_MAX_TIER {
                    return Err("You have already shattered all four shackles of the Eternal World-Breaker Titan!".to_string());
                }
                let req = unbound_required_crucible(cur_ut);
                if cp < req {
                    return Err(format!("Crucible tempering incomplete ({cp}/{req}) for {}.", unbound_tier_label(cur_ut + 1)));
                }
                let (hp_cur, hp_max_before) = self
                    .world()
                    .get::<Health>(player)
                    .map_or((10, 10), |h| (h.current, h.max.max(1)));
                if (hp_cur as i64) * 100 / (hp_max_before as i64) < 75 {
                    return Err("Recover past 75% HP before enduring the Heaven-Defying Limit-Break Tribulation.".to_string());
                }
                let cat = consume_one_inventory_item(
                    self.world_mut(),
                    player,
                    &["beast_core", "yao_blood_tub_essence", "blood_tempering_pill", "marrow_pill"],
                )
                .ok_or("Limit-Break requires an unlocked Beast Core, Yao-Blood Essence, Blood-Tempering Pill, or Marrow Pill.")?;
                let atk_before = self.world().get::<Combat>(player).map_or(0, |c| c.damage.max)
                    .saturating_add(tixiu_and_soul_bonuses(self.world(), player).1);
                let arm_before = crate::items::total_armor(self.world(), player);
                let trial_dmg = ((hp_max_before as i64) * 35 / 100).max(1) as i32;
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = (h.current - trial_dmg).max(1);
                }
                let new_tier = cur_ut + 1;
                self.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY * 3;
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.crucible_progress -= req;
                    ap.tixiu.unbound_flesh_tier = new_tier;
                    ap.tixiu.max_blood_vitality += 60;
                    ap.tixiu.blood_vitality = ap.tixiu.max_blood_vitality;
                }
                {
                    let mut imm = self.world_mut().resource_mut::<crate::immortal::ImmortalState>();
                    imm.ascended = true;
                }
                let newly_learned = learn_zero_qi_arts(self.world_mut(), player);
                crate::cultivation::recompute_stats(self.world_mut(), player);
                let hp_max_after = self.world().get::<Health>(player).map_or(hp_max_before, |h| h.max);
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = (((h.max as i64) * 75 / 100) as i32).max(h.current);
                }
                let atk_after = self.world().get::<Combat>(player).map_or(atk_before, |c| c.damage.max)
                    .saturating_add(tixiu_and_soul_bonuses(self.world(), player).1);
                let arm_after = crate::items::total_armor(self.world(), player);
                let anti_qi = unbound_anti_qi_reduction_pct(self.world(), player);
                crate::persona_stats::grow_persona_stat(
                    self.world_mut(),
                    player,
                    crate::persona_stats::PersonaAttr::Constitution,
                    2,
                    "shattering the Body-God ceiling",
                );
                crate::persona_stats::grow_persona_stat(
                    self.world_mut(),
                    player,
                    crate::persona_stats::PersonaAttr::Willpower,
                    2,
                    "defying Heaven without a spirit root",
                );
                let new_lbl = unbound_tier_label(new_tier);
                let roman = unbound_tier_roman(new_tier);
                self.world_mut().resource_mut::<WorldState>().push_chronicle(
                    day,
                    "Unbound Limit-Break",
                    format!("A Rootless Body-God shattered the mortal ceiling into {new_lbl}!"),
                );
                let art_note = if newly_learned > 0 {
                    format!("Unlocked {newly_learned} Zero-Qi Martial Arts & transcended all Fist arts to World-Breaker forms!")
                } else {
                    "Zero-Qi Martial Arts transcended into World-Breaker forms (+2 reach, armor pierce, wall-slam)!".to_string()
                };
                self.world_mut()
                    .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                    .push_scene(crate::scene_popups::ScenePopupData {
                        kind: "limit_break".to_string(),
                        icon: "limit_break".to_string(),
                        title: format!("MORTAL LIMIT SHATTERED: {new_lbl}"),
                        subtitle: format!("Rootless Unbound Flesh · Tier {new_tier}/{UNBOUND_MAX_TIER}"),
                        flavor: "With zero spiritual roots to leash you to Heaven's decree, your mortal sinews snap the shackles of creation itself!".to_string(),
                        lines: vec![
                            format!("Max HP: {hp_max_before} -> {hp_max_after} (+{})", hp_max_after - hp_max_before),
                            format!("Attack Power: {atk_before} -> {atk_after} (+{})", atk_after - atk_before),
                            format!("Defense / Armor: {arm_before} -> {arm_after} (+{})", arm_after - arm_before),
                            format!("Passive Perk: -{anti_qi}% Qi-Spell Damage & World-Shaking Knockback"),
                            format!("Catalyst & Trial: [{cat}] consumed · -{trial_dmg} HP survived · {art_note}"),
                        ],
                        badges: vec!["Rootless Limit-Break".to_string(), format!("Unbound Flesh {roman}")],
                    });
                crate::titles_epithets::award_player_epithet(self.world_mut(), "fist_without_roots");
                crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_BODY_LIMIT_BREAK);
                format!("MORTAL LIMIT SHATTERED! Ascended to {new_lbl} (Max HP {hp_max_before}->{hp_max_after}, -{anti_qi}% Qi-Spell Damage)!")
            }
            AscensionPathAction::EmbraceShatteredDantianTiXiu => {
                if !crate::meridians::is_dantian_shattered(self.world(), player) {
                    return Err("Your lower dantian is intact, this vow is reserved for shattered-dantian cultivators.".to_string());
                }
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.shattered_dantian_vow = true;
                    ap.tixiu.max_blood_vitality += 15;
                    ap.tixiu.blood_vitality = (ap.tixiu.blood_vitality + 30).min(ap.tixiu.max_blood_vitality);
                    ap.tixiu.crucible_progress += 25;
                }
                let mut learned_note = String::new();
                if let Some(has_art) = self.world().get::<Techniques>(player).map(|t| t.0.contains(&"eight_extremities_collapse".to_string()))
                    && !has_art
                    && self.world().resource::<crate::content::ContentRegistry>().techniques.contains_key("eight_extremities_collapse")
                    && let Some(mut tech) = self.world_mut().get_mut::<Techniques>(player)
                    && tech.0.len() < 8
                {
                    tech.0.push("eight_extremities_collapse".to_string());
                    learned_note = " Learned [Eight-Extremities Mountain Collapse] (0 Qi)!".to_string();
                } else if self.world().get::<Techniques>(player).is_none()
                    && self.world().resource::<crate::content::ContentRegistry>().techniques.contains_key("eight_extremities_collapse")
                {
                    self.world_mut().entity_mut(player).insert(Techniques(vec!["eight_extremities_collapse".to_string()]));
                    learned_note = " Learned [Eight-Extremities Mountain Collapse] (0 Qi)!".to_string();
                }
                crate::persona_stats::grow_persona_stat(
                    self.world_mut(),
                    player,
                    crate::persona_stats::PersonaAttr::Willpower,
                    2,
                    "forging resolve from a shattered dantian",
                );
                format!("Swore the Shattered-Dantian Flesh Vow! (+25% Crucible progress on all Body-Tempering rituals, +25 Crucible, +30 Vitality.{learned_note})")
            }
            AscensionPathAction::PatronMiracleDantianRestore => {
                if !crate::meridians::is_dantian_shattered(self.world(), player) {
                    return Err("Your lower dantian is not shattered.".to_string());
                }
                let silver = self.world().get::<Wallet>(player).map_or(0, |w| w.total_copper_value());
                if silver < 150 {
                    return Err(format!("Patron Miracle reconstruction requires 150c tribute ({silver}/150c)."));
                }
                let use_sect = {
                    let pol = self.world().resource::<crate::sect_politics::SectPoliticsState>();
                    let founded = self.world().resource::<crate::sect::SectState>().founded;
                    (founded || pol.enrolled_faction.is_some()) && (pol.merit >= 80 || pol.rank >= crate::sect::SectRank::CoreDisciple)
                };
                let use_imperial = {
                    let emp = self.world().resource::<crate::mortal_empire::MortalEmpireState>();
                    emp.imperial_merit >= 60 || emp.is_state_preceptor || emp.player_is_emperor
                };
                let patron_label = if use_sect {
                    let mut pol = self.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>();
                    pol.merit = pol.merit.saturating_sub(80);
                    "Orthodox Sect Grand Elder".to_string()
                } else if use_imperial {
                    let mut emp = self.world_mut().resource_mut::<crate::mortal_empire::MortalEmpireState>();
                    emp.imperial_merit = emp.imperial_merit.saturating_sub(60);
                    "Imperial Palace Head Physician".to_string()
                } else {
                    return Err("Requires 80 Sect Merit (or Core Disciple+ in a sect) OR 60 Imperial Merit (or State Preceptor/Emperor), plus 150c.".to_string());
                };
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    let _ = w.pay_copper_value(150);
                }
                crate::meridians::restore_shattered_dantian(self.world_mut(), player);
                let _ = crate::meridians::mend(self.world_mut(), player, 14);
                crate::persona_stats::grow_persona_stat(
                    self.world_mut(),
                    player,
                    crate::persona_stats::PersonaAttr::Fortune,
                    1,
                    "receiving a patron dantian miracle",
                );
                self.world_mut()
                    .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                    .push_scene(crate::scene_popups::ScenePopupData {
                        kind: "dantian_restored".to_string(),
                        icon: "sect".to_string(),
                        title: "Grand Patron Dantian Reconstruction".to_string(),
                        subtitle: format!("Miracle Ritual by {patron_label}"),
                        flavor: "Three days of golden acupuncture needles and ancient medicinal steam stitch your ruined sea of qi back into pristine harmony.".to_string(),
                        lines: vec![
                            "Lower Dantian: Restored to 100% Healthy".to_string(),
                            "Meridians: All damaged channels mended".to_string(),
                            "Karma Penalty: None (0 Heart Demon)".to_string(),
                            format!("Tribute Paid: 150c & patronage standing ({patron_label})"),
                        ],
                        badges: vec!["Dantian Reborn".to_string(), "Route 1: Miracle".to_string()],
                    });
                format!("Your {patron_label} re-knit your shattered dantian and mended your meridians cleanly!")
            }
            AscensionPathAction::PunchAscensionThunder => {
                let cur = self.world().resource::<AscensionPathsState>().tixiu.realm;
                if cur < BodyTemperingRealm::UndyingMartialSaint {
                    return Err("Reach 8. Undying Martial Saint (or Shatter-Void) before punching through Ascension Thunder unshielded.".to_string());
                }
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.realm = BodyTemperingRealm::ShatterVoidBodyGod;
                    ap.tixiu.blood_vitality = ap.tixiu.max_blood_vitality;
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                {
                    let mut imm = self.world_mut().resource_mut::<crate::immortal::ImmortalState>();
                    imm.ascended = true;
                }
                self.world_mut().resource_mut::<WorldState>().push_chronicle(
                    day,
                    "Ti Xiu Ascension",
                    "A rootless Martial Saint punched straight through the Nine-Heavens Tribulation barehanded!".to_string(),
                );
                "With a thunderous fist that cracks the sky, you shatter Ascension Thunder unshielded (Ti Xiu Immortal Ascension unlocked)!".to_string()
            }
            AscensionPathAction::RefineSoulSense => {
                let now_tick = self.world().resource::<GameTime>().ticks;
                let (cur_tier, last_tick) = {
                    let ap = self.world().resource::<AscensionPathsState>();
                    (ap.soul.soul_tier, ap.soul.last_refine_tick)
                };
                if cur_tier >= 6 {
                    return Err("Your Pure Soul Sovereign already stands at peak Tier 6/6!".to_string());
                }
                if last_tick > 0 && now_tick < last_tick.saturating_add(120) {
                    let wait = last_tick.saturating_add(120) - now_tick;
                    return Err(format!("Divine Sense still trembles, rest {wait} more ticks before refining again."));
                }
                let cat = consume_one_inventory_item(
                    self.world_mut(),
                    player,
                    &["soul_cleansing_incense", "spirit_stone"],
                );
                let (exp_gain, source_note) = if let Some(cid) = cat {
                    (45, format!("burned [{cid}]"))
                } else {
                    let cur_san = self
                        .world()
                        .get::<crate::persona_stats::PersonaStats>(player)
                        .map_or(100, |p| p.sanity);
                    if cur_san < 65 {
                        return Err("Need unlocked Soul-Cleansing Incense / Spirit Stone, or Sanity >= 65% to hone your soul bare.".to_string());
                    }
                    if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                        ps.sanity = ps.sanity.saturating_sub(10);
                    }
                    (30, "endured bare mental scouring (-10 Sanity)".to_string())
                };
                self.world_mut().resource_mut::<GameTime>().ticks += 60;
                let req = soul_tier_required_exp(cur_tier);
                let (promoted, tier, soul_exp, sf, max_sf) = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.soul.soul_exp += exp_gain;
                    ap.soul.last_refine_tick = now_tick.saturating_add(60).max(1);
                    let mut promoted = false;
                    if ap.soul.soul_exp >= req && ap.soul.soul_tier < 6 {
                        ap.soul.soul_exp -= req;
                        ap.soul.soul_tier += 1;
                        ap.soul.max_soul_force += 18;
                        ap.soul.soul_force = ap.soul.max_soul_force;
                        promoted = true;
                    }
                    (
                        promoted,
                        ap.soul.soul_tier,
                        ap.soul.soul_exp,
                        ap.soul.soul_force,
                        ap.soul.max_soul_force,
                    )
                };
                if promoted {
                    if let Some(mut tp) = self.world_mut().get_mut::<ThreePaths>(player) {
                        tp.soul_stage = tp.soul_stage.max(tier);
                    }
                    crate::cultivation::recompute_stats(self.world_mut(), player);
                    self.world_mut()
                        .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                        .push_scene(crate::scene_popups::ScenePopupData {
                            kind: "breakthrough".to_string(),
                            icon: "soul".to_string(),
                            title: format!("Pure Soul Sovereign Tier {tier}/6"),
                            subtitle: "Divine Sense Ascends".to_string(),
                            flavor: "Your sea of consciousness stills like mirror-jade, expanding outward past flesh and stone."
                                .to_string(),
                            lines: vec![
                                format!("Soul-Force expanded to {sf}/{max_sf} (+18 Max)"),
                                format!("Refined via: {source_note}"),
                            ],
                            badges: vec!["Pure Soul".to_string(), format!("Tier {tier}/6")],
                        });
                    format!("Pure Soul Sovereign ascended to Tier {tier}/6 ({source_note}, Soul-Force {sf}/{max_sf})!")
                } else {
                    format!("Refined Divine Sense ({source_note}, +{exp_gain} Soul EXP -> {soul_exp}/{req} toward Tier {}/6).", cur_tier + 1)
                }
            }
            AscensionPathAction::BreakthroughSoulTier => {
                let (cur_tier, cur_exp) = {
                    let ap = self.world().resource::<AscensionPathsState>();
                    (ap.soul.soul_tier, ap.soul.soul_exp)
                };
                if cur_tier >= 6 {
                    return Err("Your Pure Soul Sovereign already stands at peak Tier 6/6!".to_string());
                }
                let req = soul_tier_required_exp(cur_tier);
                if cur_exp < req {
                    return Err(format!(
                        "Soul EXP incomplete ({cur_exp}/{req}) for Pure Soul Sovereign Tier {}/6.",
                        cur_tier + 1
                    ));
                }
                let (tier, sf, max_sf) = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.soul.soul_exp -= req;
                    ap.soul.soul_tier += 1;
                    ap.soul.max_soul_force += 18;
                    ap.soul.soul_force = ap.soul.max_soul_force;
                    (ap.soul.soul_tier, ap.soul.soul_force, ap.soul.max_soul_force)
                };
                if let Some(mut tp) = self.world_mut().get_mut::<ThreePaths>(player) {
                    tp.soul_stage = tp.soul_stage.max(tier);
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_SOUL_ART_USED);
                self.world_mut()
                    .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                    .push_scene(crate::scene_popups::ScenePopupData {
                        kind: "breakthrough".to_string(),
                        icon: "soul".to_string(),
                        title: format!("Pure Soul Sovereign Tier {tier}/6"),
                        subtitle: "Divine Sense Ascends".to_string(),
                        flavor: "Your sea of consciousness stills like mirror-jade, expanding outward past flesh and stone."
                            .to_string(),
                        lines: vec![
                            format!("Soul-Force: {sf}/{max_sf} (+18 Max)"),
                            format!("Orbiting Blade Limit: {} Spirit-Blades", (1 + tier).min(6)),
                            format!("Divine Sense Stage: Tier {tier}/6"),
                        ],
                        badges: vec!["Pure Soul".to_string(), format!("Tier {tier}/6")],
                    });
                format!("Pure Soul Sovereign ascended to Tier {tier}/6 (Soul-Force {sf}/{max_sf})!")
            }
            AscensionPathAction::AstralNightProjection => {
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.soul.astral_projection_turns = 20;
                    ap.soul.soul_force = (ap.soul.soul_force + 12).min(ap.soul.max_soul_force);
                }
                // Unlock NPC hidden motives/secret lore via Astral Sight.
                let visible_npcs: Vec<u64> = self
                    .world()
                    .iter_entities()
                    .filter(|e| e.get::<DirectPlayerControl>().is_none() && e.get::<CreatureKind>().is_some() && e.get::<Dead>().is_none())
                    .filter_map(|e| e.get::<StableId>().map(|s| s.0))
                    .collect();
                let mut know = self.world_mut().resource_mut::<crate::knowledge::NpcKnowledge>();
                for sid in &visible_npcs {
                    know.unlock(StableId(*sid), u16::MAX);
                }
                format!(
                    "Projected Astral Yin-Soul for 20 turns (unlocked secrets on {} nearby souls).",
                    visible_npcs.len()
                )
            }
            AscensionPathAction::CastIllusionDomain => {
                let sf = self.world().resource::<AscensionPathsState>().soul.soul_force;
                if sf < 8 {
                    return Err("Need 8 Soul-Force to unfurl an Illusion Domain.".to_string());
                }
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                ap.soul.soul_force -= 8;
                ap.soul.illusion_domain_turns = 12;
                "Mind-Maze Illusion Domain unfurled for 12 turns! Foes lose sight inside lotus phantoms.".to_string()
            }
            AscensionPathAction::FormTelekineticBladeArray => {
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                let target_blades = (1 + ap.soul.soul_tier).min(6);
                ap.soul.telekinetic_blades = target_blades;
                format!(
                    "Divine Sense lifts a {target_blades}-Blade Telekinetic Flying Array (+{} ranged/melee sword damage)!",
                    target_blades * 2
                )
            }
            AscensionPathAction::WhisperHostFlaw => {
                let (ero, obs) = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    let gain = if ap.xinmo.host_obsession >= 50 { 28 } else { 20 };
                    ap.xinmo.erosion = (ap.xinmo.erosion + gain).min(100);
                    ap.soul.soul_force = (ap.soul.soul_force + 10).min(ap.soul.max_soul_force);
                    (ap.xinmo.erosion, ap.xinmo.host_obsession)
                };
                format!("Whispered into {}'s obsession ({obs}%) & pill toxicity (Mind-Sea Erosion {ero}%).", self.ascension_paths().xinmo.host_name)
            }
            AscensionPathAction::EnterMindSea => {
                if self.ascension_paths().xinmo.in_mind_sea {
                    return Err("Already inside the Mind-Sea Arena!".to_string());
                }
                let player_pos = self.player_pos().ok_or("Nowhere to stand.")?;
                let _ = player_pos;
                // Snapshot current outer site cleanly before entering Mind-Sea chamber.
                let companions: Vec<Entity> = {
                    let mut q = self.world_mut().query_filtered::<Entity, With<Companion>>();
                    q.iter(self.world()).collect()
                };
                let mut travellers = BTreeSet::from([player]);
                for member in std::iter::once(player).chain(companions.iter().copied()) {
                    travellers.insert(member);
                    if let Some(inv) = self.world().get::<Inventory>(member) {
                        travellers.extend(inv.items.iter().copied());
                    }
                    if let Some(body) = self.world().get::<Body>(member) {
                        travellers.extend(body.equipped());
                    }
                }
                let mut staying: Vec<(u64, Entity)> = self
                    .world_mut()
                    .query::<(Entity, &StableId)>()
                    .iter(self.world())
                    .filter(|(e, _)| !travellers.contains(e))
                    .map(|(e, id)| (id.0, e))
                    .collect();
                staying.sort();
                let active_entities: Vec<EntitySave> = staying.iter().map(|(id, e)| save_entity(self.world(), *id, *e)).collect();
                for (_, e) in &staying {
                    self.world_mut().despawn(*e);
                }
                let old_map = self.world().resource::<TileMap>().clone();
                let active_explored = tileset_rows(&self.world().resource::<PlayerVision>().explored, &old_map);
                let active_surfaces = std::mem::take(&mut *self.world_mut().resource_mut::<SurfaceMap>());
                let old_dungeon = self.world().resource::<Dungeon>().clone();
                let snap = SiteSnapshot {
                    biome: self.world().resource::<ActiveBiome>().0.clone(),
                    zone_name: self.world().resource::<ZoneName>().0.clone(),
                    dungeon: old_dungeon,
                    active_map: old_map.to_ascii(),
                    active_explored,
                    active_entities,
                    active_surfaces,
                };
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.xinmo.in_mind_sea = true;
                    ap.xinmo.return_pos = Some(player_pos);
                    ap.xinmo.saved_outer_snapshot = Some(Box::new(snap));
                }
                let reg = self.content().clone();
                let mind_biome = reg
                    .biomes
                    .get("mind_sea_arena")
                    .cloned()
                    .ok_or("Missing `mind_sea_arena` biome.")?;
                let layout = floor_layout(&mind_biome, self.seed() ^ 0x511D_5EA1, 0, 1);
                {
                    let w = self.world_mut();
                    w.insert_resource(ActiveBiome("mind_sea_arena".to_string()));
                    w.insert_resource(ZoneName("Inner Mind-Sea Consciousness".to_string()));
                    w.insert_resource(Dungeon {
                        floor: 0,
                        total: 1,
                        cleared: false,
                        stored: Vec::new(),
                        biomes: vec!["mind_sea_arena".to_string()],
                        zone_names: vec!["Inner Mind-Sea Consciousness".to_string()],
                        seed_offset: 0x511D_5EA1,
                        cleared_at_tick: None,
                        last_surface_tick: None,
                        refresh_cycle: 0,
                        realm_profile: None,
                    });
                    w.insert_resource(layout.map.clone());
                }
                let entry = layout.rooms.first().map_or_else(|| GridPos::new(4, 4), |r| r.center());
                let foe_spot = layout.rooms.last().map_or_else(|| GridPos::new(entry.x + 3, entry.y), |r| r.center());
                if let Ok(mut pem) = self.world_mut().get_entity_mut(player) {
                    pem.insert((entry, AutoTravel(None), Intent(None)));
                }
                for (i, c) in companions.iter().enumerate() {
                    if let Ok(mut cem) = self.world_mut().get_entity_mut(*c) {
                        cem.insert(GridPos::new(entry.x + (i as i32) + 1, entry.y));
                    }
                }
                let foe_id = if is_xinmo { "natal_soul_avatar" } else { "heart_demon_shadow" };
                if let Ok(foe) = self.spawn_creature(foe_id, foe_spot, false)
                    && is_xinmo
                {
                    let (erosion, host_realm, impulse) = {
                        let xm = &self.ascension_paths().xinmo;
                        (xm.erosion, xm.host_realm.clone(), xm.whisper_impulse)
                    };
                    let realm_ord = self.content().realms.get(&host_realm).map_or(0, |r| r.order);
                    let realm_scale = (100 + (realm_ord as i32) * 18).clamp(100, 280);
                    let sol_pen = if impulse == XinmoHostImpulse::SeekSolitude { 15 } else { 0 };
                    let mult = (100 - erosion / 2 - sol_pen).clamp(25, 100);
                    if let Some(mut hp) = self.world_mut().get_mut::<Health>(foe) {
                        hp.max = ((hp.max * realm_scale / 100) * mult / 100).max(12);
                        hp.current = hp.max;
                    }
                }
                {
                    let mut pv = self.world_mut().resource_mut::<PlayerVision>();
                    pv.explored = TileSet::for_map(&layout.map);
                }
                self.refresh_vision();
                if is_xinmo {
                    "Descended into the Host's Mind-Sea Arena! Slay the Natal Soul Avatar (or erode to 85%+) to seize their life!".to_string()
                } else {
                    "Meditated inward into your own Mind-Sea Arena! Slay your Heart-Demon Shadow to purify your Dao-heart.".to_string()
                }
            }
            AscensionPathAction::ConquerOrExitMindSea => {
                if !self.ascension_paths().xinmo.in_mind_sea {
                    return Err("You are not currently inside a Mind-Sea Arena.".to_string());
                }
                let guard_id = if is_xinmo { "natal_soul_avatar" } else { "heart_demon_shadow" };
                let foe_alive = self
                    .world()
                    .iter_entities()
                    .any(|e| e.get::<Dead>().is_none() && e.get::<CreatureKind>().is_some_and(|k| k.0 == guard_id));
                let erosion = self.ascension_paths().xinmo.erosion;
                if is_xinmo && foe_alive && erosion < 85 {
                    return Err("Defeat the Host's Natal Soul Avatar (or push Erosion >= 85%) to seize the vessel!".to_string());
                }
                if !is_xinmo && foe_alive {
                    return Err("Defeat your Heart-Demon Shadow before closing the Mind-Sea!".to_string());
                }

                // Despawn any remaining arena creatures before restoring outer snapshot cleanly.
                let arena_folks: Vec<Entity> = self
                    .world_mut()
                    .query_filtered::<Entity, (With<CreatureKind>, Without<DirectPlayerControl>, Without<Companion>)>()
                    .iter(self.world())
                    .collect();
                for e in arena_folks {
                    self.world_mut().despawn(e);
                }
                let (ret_pos, snap) = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    (ap.xinmo.return_pos.take(), ap.xinmo.saved_outer_snapshot.take())
                };
                if let Some(s) = snap {
                    let rows: Vec<&str> = s.active_map.iter().map(String::as_str).collect();
                    let map = TileMap::from_ascii(&rows);
                    let explored = rows_to_tileset(&s.active_explored, &map);
                    let w = self.world_mut();
                    w.insert_resource(ActiveBiome(s.biome));
                    w.insert_resource(ZoneName(s.zone_name));
                    w.insert_resource(s.dungeon);
                    w.insert_resource(map.clone());
                    w.insert_resource(s.active_surfaces);
                    spawn_entities(w, &s.active_entities);
                    w.resource_mut::<PlayerVision>().explored = explored;
                    let safe_pos = ret_pos
                        .filter(|p| map.in_bounds(*p) && map.get(*p).is_walkable())
                        .or_else(|| map.find(Tile::StairsUp))
                        .or_else(|| map.iter().find(|(_, t)| t.is_walkable()).map(|(p, _)| p))
                        .unwrap_or_else(|| GridPos::new(map.width() / 2, map.height() / 2));
                    if let Ok(mut pem) = w.get_entity_mut(player) {
                        pem.insert((safe_pos, AutoTravel(None), Intent(None)));
                    }
                }
                let (host_sid, host_name, host_realm, host_faction, host_sprite) = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.xinmo.in_mind_sea = false;
                    (
                        ap.xinmo.host_sid,
                        ap.xinmo.host_name.clone(),
                        ap.xinmo.host_realm.clone(),
                        ap.xinmo.host_faction.clone(),
                        ap.xinmo.host_sprite.clone(),
                    )
                };
                if is_xinmo {
                    let content = self.content().clone();
                    let seized = steal_npc_vessel_body(
                        self.world_mut(),
                        &content,
                        player,
                        host_sid,
                        &host_name,
                        &host_realm,
                        &host_faction,
                        host_sprite.as_deref(),
                        None,
                        92,
                    );
                    self.refresh_vision();
                    format!("Natal Soul shattered! You steal {seized}'s body, {host_realm} cultivation & social life (Masquerade 92%)!")
                } else {
                    if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                        c.heart_demon = c.heart_demon.saturating_sub(35);
                        c.breakthrough_aid += 10;
                    }
                    self.refresh_vision();
                    "Mind-Sea purified! Cleared -35 Heart Demon and gained +10% breakthrough insight.".to_string()
                }
            }
            AscensionPathAction::MaintainMasquerade => {
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                ap.xinmo.masquerade = (ap.xinmo.masquerade + 22).min(100);
                ap.xinmo.suspicion_warnings = 0;
                format!("Smoothed mortal expressions & Qi veil (Social Masquerade {}%).", ap.xinmo.masquerade)
            }
            AscensionPathAction::PlantDemonSeed => {
                let ppos = self.player_pos().unwrap_or_default();
                let existing: BTreeSet<u64> = self
                    .ascension_paths()
                    .xinmo
                    .seeded_hosts
                    .iter()
                    .map(|s| s.sid)
                    .collect();
                let target_sid = self
                    .world()
                    .iter_entities()
                    .filter(|e| {
                        e.id() != player
                            && e.get::<Dead>().is_none()
                            && e.contains::<NeutralAi>()
                            && e.get::<crate::dungeon::RealmGuardian>().is_none()
                            && e.get::<StableId>().is_some_and(|s| !existing.contains(&s.0))
                    })
                    .min_by_key(|e| {
                        let d = e.get::<GridPos>().map_or(999, |gp| gp.chebyshev(ppos));
                        (d, e.get::<StableId>().map_or(0, |s| s.0))
                    })
                    .and_then(|e| e.get::<StableId>().map(|s| s.0));
                if let Some(sid) = target_sid {
                    self.plant_demon_seed_on_inner(sid)?
                } else {
                    let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    if ap.xinmo.seeded_hosts.len() >= 5 {
                        return Err("Maximum 5 Dormant Demon-Seeds can be anchored concurrently.".to_string());
                    }
                    let next_num = ap.xinmo.seeded_hosts.len() + 1;
                    let next_realm = ap.xinmo.host_realm.clone();
                    ap.xinmo.seeded_hosts.push(XinmoDemonSeed {
                        sid: 0,
                        name: format!("Wandering Disciple #{next_num}"),
                        realm: next_realm,
                        faction: "willow_ford".to_string(),
                        site_id: 0,
                        site_name: "Jianghu".to_string(),
                        sprite: "wanderer".to_string(),
                        portrait: None,
                        planted_day: day,
                        ripeness: 15,
                        is_synthetic: true,
                    });
                    ap.xinmo.demon_seeds = ap.xinmo.seeded_hosts.len() as u8;
                    format!("Planted a hidden Xinmo Demon-Seed in a passing disciple ({}/5 anchored).", ap.xinmo.demon_seeds)
                }
            }
            AscensionPathAction::BodyHopDemonSeed => {
                self.body_hop_to_seed_inner(0)?
            }
            AscensionPathAction::ContinueAsHeartDemon => {
                self.world_mut().entity_mut(player).insert(NonHumanState::new(PlayableSpecies::HeartDemon));
                if let Some(mut app) = self.world_mut().get_mut::<Appearance>(player) {
                    app.sprite = Some(PlayableSpecies::HeartDemon.default_sprite().to_string());
                }
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.xinmo.seized_body = true;
                    ap.xinmo.masquerade = 80;
                    ap.xinmo.erosion = 100;
                }
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = h.max;
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                "Your victorious Heart Demon takes over the vessel, continue the Dao path as an awakened Xinmo!".to_string()
            }
        };

        if matches!(
            act,
            AscensionPathAction::RefineSoulSense
                | AscensionPathAction::BreakthroughSoulTier
                | AscensionPathAction::FormTelekineticBladeArray
                | AscensionPathAction::AstralNightProjection
                | AscensionPathAction::CastIllusionDomain
        ) {
            crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_SOUL_ART_USED);
        } else {
            crate::tutorial::tick_tutorial(self.world_mut());
        }
        if record {
            self.push_replay(ReplayCommand::AscensionPath(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Active chunked Body-Tempering (*Ti Xiu*) stance cultivation (`1`, `1 Day`, `7 Days`, or `Until Bottleneck`).
    /// Advances real world turns inside a single `ReplayCommand::CultivateBodyChunk`.
    pub fn cultivate_body_chunk(&mut self, max_turns: u32) -> Result<String, String> {
        self.cultivate_body_chunk_inner(max_turns, true)
    }

    pub(crate) fn cultivate_body_chunk_inner(&mut self, max_turns: u32, record_replay: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if let Some(enemy) = crate::cultivation::hostile_in_view(self.world_mut(), player) {
            return Err(format!("Cannot train body stance with {enemy} in sight!"));
        }
        let (realm, cp_start, req, bv_start, shackles) = {
            let ap = self.world().resource::<AscensionPathsState>();
            let (r, rq) = if ap.tixiu.realm == BodyTemperingRealm::ShatterVoidBodyGod {
                (ap.tixiu.realm, unbound_required_crucible(ap.tixiu.unbound_flesh_tier))
            } else {
                (ap.tixiu.realm, ap.tixiu.realm.required_crucible())
            };
            (
                r,
                ap.tixiu.crucible_progress,
                rq,
                ap.tixiu.blood_vitality,
                ap.tixiu.shackles_worn,
            )
        };
        let in_unbound_stage = realm == BodyTemperingRealm::ShatterVoidBodyGod;
        if in_unbound_stage {
            let ap = self.world().resource::<AscensionPathsState>();
            if !is_pure_rootless(self.world(), player) {
                return Err("You already stand at the summit of Shatter-Void Body God! Only a pure Rootless mortal can push further.".to_string());
            }
            if ap.tixiu.unbound_flesh_tier >= UNBOUND_MAX_TIER {
                return Err("You already stand at the eternal apex of Unbound Flesh IV!".to_string());
            }
        }
        if req > 0 && cp_start >= req {
            return Err(format!(
                "Crucible bottleneck reached ({cp_start}/{req}), click {}!",
                if in_unbound_stage { "🔥 Shatter Mortal Body-God Ceiling" } else { "★ Body Realm Breakthrough" }
            ));
        }

        let player_pos = self.player_pos().unwrap_or(GridPos::new(0, 0));
        let on_fire = self
            .world()
            .resource::<SurfaceMap>()
            .get(player_pos)
            .is_some_and(|c| c.kind == crate::surfaces::SurfaceKind::Fire);
        let near_forge = {
            let mut found = on_fire;
            if !found {
                let mut q = self.world_mut().query::<(&GridPos, &PlacedFurniture)>();
                for (gp, pf) in q.iter(self.world()) {
                    if gp.chebyshev(player_pos) <= 1
                        && matches!(
                            pf.def_id.as_str(),
                            "cooking_hearth" | "medicinal_bath_tub" | "smelting_furnace" | "smithing_anvil"
                        )
                    {
                        found = true;
                        break;
                    }
                }
            }
            found
        };
        let shackles_bonus = if shackles { 1 } else { 0 };
        let forge_bonus = if near_forge { 1 } else { 0 };
        let body_tier = self.world().resource::<AscensionPathsState>().tixiu.realm.tier() as i32;
        let scaled_base = (1 + shackles_bonus + forge_bonus) * (1 + body_tier / 2);
        let per_tick_cp = shattered_dantian_vow_multiplier(self.world(), player, scaled_base);

        let ticks_start = self.world().resource::<GameTime>().ticks;
        let saved_replay = self.take_replay_log();
        let steps = max_turns.clamp(1, 2500);
        let mut ran = 0u32;
        let mut stop_reason = "completed";

        for _i in 0..steps {
            let Some(p) = self.player() else {
                stop_reason = "lost protagonist";
                break;
            };
            if self.world().get::<Dead>(p).is_some() {
                stop_reason = "fallen";
                break;
            }
            if steps > 1 && crate::cultivation::hostile_in_view(self.world_mut(), p).is_some() {
                stop_reason = "hostile spotted!";
                break;
            }
            let cur_cp = self.world().resource::<AscensionPathsState>().tixiu.crucible_progress;
            if steps > 1 && cur_cp >= req {
                stop_reason = "crucible bottleneck reached, ready for Body Breakthrough!";
                break;
            }
            let hp_low = self
                .world()
                .get::<Health>(p)
                .is_some_and(|h| h.current * 100 / h.max.max(1) <= 30);
            if steps > 1 && hp_low {
                stop_reason = "flesh exhausted (<=30% HP), rest or feast";
                break;
            }

            self.submit(crate::Action::Wait);
            let _ = self.advance_until_input();
            ran += 1;
            let body_tick = {
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                ap.tixiu.body_stance_ticks = ap.tixiu.body_stance_ticks.wrapping_add(1);
                ap.tixiu.body_stance_ticks
            };

            if body_tick.is_multiple_of(12) {
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                ap.tixiu.crucible_progress += per_tick_cp;
            }
            if body_tick.is_multiple_of(16) {
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.blood_vitality = (ap.tixiu.blood_vitality + 1).min(ap.tixiu.max_blood_vitality);
                }
                if let Some(p_now) = self.player() {
                    crate::skills::practice(self.world_mut(), p_now, crate::skills::SkillId::ScarBody, 1);
                }
            }
            if body_tick.is_multiple_of(24)
                && let Some(p_now) = self.player()
                && let Some(mut h) = self.world_mut().get_mut::<Health>(p_now)
            {
                let floor_hp = (h.max * 30 / 100).max(4).min(h.max.max(1));
                h.current = (h.current - 1).max(floor_hp);
            }
        }
        self.restore_replay_log(saved_replay);

        let (cp_end, bv_end) = {
            let ap = self.world().resource::<AscensionPathsState>();
            (ap.tixiu.crucible_progress, ap.tixiu.blood_vitality)
        };
        let cp_gain = cp_end - cp_start;
        let bv_gain = bv_end - bv_start;
        let ticks_elapsed = self.world().resource::<GameTime>().ticks.saturating_sub(ticks_start);
        let days = ticks_elapsed / TICKS_PER_DAY;
        crate::tutorial::tick_tutorial(self.world_mut());
        if record_replay {
            self.push_replay(ReplayCommand::CultivateBodyChunk(max_turns));
        }
        if cp_gain > 0 {
            let ppos = self.player_pos().unwrap_or(player_pos);
            self.world_mut()
                .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                .push_floating(ppos, format!("Crucible +{cp_gain}"), "body");
        }
        let mut bonuses = Vec::new();
        if shackles {
            bonuses.push("Shackles +1");
        }
        if near_forge {
            bonuses.push("Forge/Bath +1");
        }
        let bonus_note = if bonuses.is_empty() {
            String::new()
        } else {
            format!(" ({})", bonuses.join(", "))
        };
        let msg = if days > 0 {
            format!("Trained Body Stance {days}d ({ran}t): Crucible +{cp_gain} ({cp_end}/{req}), Vitality {bv_gain:+}{bonus_note} [{stop_reason}]")
        } else {
            format!("Trained Body Stance {ran}t: Crucible +{cp_gain} ({cp_end}/{req}), Vitality {bv_gain:+}{bonus_note} [{stop_reason}]")
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Active chunked Pure Soul & Mind-Sea contemplation (`1`, `1 Day`, `7 Days`, or `Until Bottleneck`).
    /// Advances real world turns inside a single `ReplayCommand::CultivateSoulChunk`.
    pub fn cultivate_soul_chunk(&mut self, max_turns: u32) -> Result<String, String> {
        self.cultivate_soul_chunk_inner(max_turns, true)
    }

    pub(crate) fn cultivate_soul_chunk_inner(&mut self, max_turns: u32, record_replay: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if let Some(enemy) = crate::cultivation::hostile_in_view(self.world_mut(), player) {
            return Err(format!("Cannot contemplate the Mind-Sea with {enemy} in sight!"));
        }
        let (tier, exp_start, sf_start) = {
            let ap = self.world().resource::<AscensionPathsState>();
            (ap.soul.soul_tier, ap.soul.soul_exp, ap.soul.soul_force)
        };
        if tier >= 6 {
            return Err("Your Pure Soul Sovereign already stands at peak Tier 6/6!".to_string());
        }
        let req = soul_tier_required_exp(tier);
        if exp_start >= req {
            return Err(format!(
                "Soul Tier bottleneck reached ({exp_start}/{req}), click ★ Soul Sovereign Breakthrough!"
            ));
        }

        let is_xinmo = species_of(self.world(), player) == PlayableSpecies::HeartDemon;
        let player_pos = self.player_pos().unwrap_or(GridPos::new(0, 0));
        let on_vein = self
            .world()
            .resource::<SurfaceMap>()
            .get(player_pos)
            .is_some_and(|c| c.kind == crate::surfaces::SurfaceKind::SpiritVein);
        let near_sanctum = {
            let mut found = on_vein;
            if !found {
                let mut q = self.world_mut().query::<(&GridPos, &PlacedFurniture)>();
                for (gp, pf) in q.iter(self.world()) {
                    if gp.chebyshev(player_pos) <= 1
                        && matches!(pf.def_id.as_str(), "ancestral_altar" | "dao_bookshelf" | "jade_meditation_bed")
                    {
                        found = true;
                        break;
                    }
                }
            }
            found
        };
        let sanctum_bonus = if near_sanctum { 1 } else { 0 };
        let per_tick_exp = 1 + sanctum_bonus;

        let ticks_start = self.world().resource::<GameTime>().ticks;
        let saved_replay = self.take_replay_log();
        let steps = max_turns.clamp(1, 2500);
        let mut ran = 0u32;
        let mut stop_reason = "completed";

        for _i in 0..steps {
            let Some(p) = self.player() else {
                stop_reason = "lost protagonist";
                break;
            };
            if self.world().get::<Dead>(p).is_some() {
                stop_reason = "fallen";
                break;
            }
            if steps > 1 && crate::cultivation::hostile_in_view(self.world_mut(), p).is_some() {
                stop_reason = "hostile spotted!";
                break;
            }
            let cur_exp = self.world().resource::<AscensionPathsState>().soul.soul_exp;
            if steps > 1 && cur_exp >= req {
                stop_reason = "Soul bottleneck reached, ready for Soul Sovereign Breakthrough!";
                break;
            }
            let low_san = self
                .world()
                .get::<crate::persona_stats::PersonaStats>(p)
                .is_some_and(|ps| ps.sanity <= 30);
            if steps > 1 && low_san {
                stop_reason = "Mind-Sea fatigued (<=30% Sanity)";
                break;
            }

            self.submit(crate::Action::Wait);
            let _ = self.advance_until_input();
            ran += 1;
            let soul_tick = {
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                ap.soul.soul_stance_ticks = ap.soul.soul_stance_ticks.wrapping_add(1);
                ap.soul.soul_stance_ticks
            };

            if soul_tick.is_multiple_of(14) {
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                ap.soul.soul_exp += per_tick_exp;
            }
            if soul_tick.is_multiple_of(10) {
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                ap.soul.soul_force = (ap.soul.soul_force + 1).min(ap.soul.max_soul_force);
            }
            if soul_tick.is_multiple_of(48) {
                if let Some(p_now) = self.player() {
                    if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(p_now) {
                        ps.sanity = ps.sanity.saturating_sub(1).max(30);
                    }
                    crate::skills::practice(self.world_mut(), p_now, crate::skills::SkillId::HeartCalm, 1);
                }
                if is_xinmo {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.xinmo.erosion = (ap.xinmo.erosion + 1).min(100);
                }
            }
        }
        self.restore_replay_log(saved_replay);

        let (exp_end, sf_end) = {
            let ap = self.world().resource::<AscensionPathsState>();
            (ap.soul.soul_exp, ap.soul.soul_force)
        };
        let exp_gain = exp_end - exp_start;
        let sf_gain = sf_end - sf_start;
        let ticks_elapsed = self.world().resource::<GameTime>().ticks.saturating_sub(ticks_start);
        let days = ticks_elapsed / TICKS_PER_DAY;
        if ran > 0 {
            crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_SOUL_ART_USED);
        }
        if record_replay {
            self.push_replay(ReplayCommand::CultivateSoulChunk(max_turns));
        }
        if exp_gain > 0 {
            let ppos = self.player_pos().unwrap_or(player_pos);
            self.world_mut()
                .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                .push_floating(ppos, format!("Soul +{exp_gain}"), "soul");
        }
        let bonus_note = if near_sanctum { " (Sanctum +1)" } else { "" };
        let msg = if days > 0 {
            format!("Contemplated Mind-Sea {days}d ({ran}t): Soul EXP +{exp_gain} ({exp_end}/{req}), Force {sf_gain:+}{bonus_note} [{stop_reason}]")
        } else {
            format!("Contemplated Mind-Sea {ran}t: Soul EXP +{exp_gain} ({exp_end}/{req}), Force {sf_gain:+}{bonus_note} [{stop_reason}]")
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
