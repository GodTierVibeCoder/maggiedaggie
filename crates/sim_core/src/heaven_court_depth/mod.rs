//! Phase 9A (`v0.5.30`): Full-Scale Immortal Continents, 16 Mystical Bloodline Clans,
//! Live Planar Laws, Immigrant Ascendant Quota & Pool Arrivals, 2x2 Apex Immortal Bosses,
//! Six-Ministry Lower-World Powers, 2-Stage Celestial Exam, Censorate Lord Dossiers,
//! Fengshen Kin Appointments, Grounded Mortal Faith Shrines (Xianghuo), Avatar vs True-Body
//! Descent, Yaochi/Bagua Heist Map, and 3-Stage Lingxiao Throne Usurpation Gauntlet.

pub mod clans;
pub mod worldgen;
pub mod runtime;
pub mod actions;
pub mod banquet_raids;

pub use clans::{
    CELESTIAL_DISPUTATIONS, IMMORTAL_CLANS, ImmortalClanTemplate, clan_treasury_catalog,
    clans_for_plane, immortal_clan_template,
};
pub use worldgen::{
    apex_boss_id_for_world, build_full_immortal_continent, infer_continent_size,
    spawn_heaven_floor_landmarks,
};
pub use runtime::{
    absorb_faith_shield, handle_heaven_furniture, heaven_heritage_bonuses,
    on_celestial_boss_or_raid_slain, on_true_body_step, restore_avatar_if_ascending,
    tick_faith_shrines_and_rejection_day, tick_heaven_planar_laws, try_phoenix_nirvana_revive,
};
pub(crate) use runtime::on_heaven_court_entity_death;

use crate::grid::GridPos;
use crate::immortal::PlaneSnapshot;
use crate::worldgen::ContinentSize;
use bevy_ecs::prelude::Resource;
use serde::{Deserialize, Serialize};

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
    MillennialPeachBanquet,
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
pub struct CrossWorldFaithDecree {
    pub kind: u8,
    pub title: String,
    pub summary: String,
    pub issued_day: u32,
    pub expires_day: u32,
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
    #[serde(default)]
    pub stable_manure_mucked: u32,
    #[serde(default)]
    pub cloud_stables_unlatched: bool,
    #[serde(default)]
    pub tax_exempt_shrine_active: bool,
    #[serde(default)]
    pub banquet_table_flipped: bool,
    #[serde(default)]
    pub banquet_seating_sabotaged: bool,
    #[serde(default)]
    pub banquet_nectar_spiked: bool,
    #[serde(default)]
    pub franchised_weasel_shrines: Vec<u16>,
    #[serde(default)]
    pub stele_graffiti_count: u32,
    #[serde(default)]
    pub celestial_hr_recruiter_sent: bool,
    #[serde(default)]
    pub earth_bound_envoys_defeated: u32,
    #[serde(default)]
    pub active_faith_decree: Option<CrossWorldFaithDecree>,
    #[serde(default)]
    pub faith_decrees_issued: u32,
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
            stable_manure_mucked: 0,
            cloud_stables_unlatched: false,
            tax_exempt_shrine_active: false,
            banquet_table_flipped: false,
            banquet_seating_sabotaged: false,
            banquet_nectar_spiked: false,
            franchised_weasel_shrines: Vec::new(),
            stele_graffiti_count: 0,
            celestial_hr_recruiter_sent: false,
            earth_bound_envoys_defeated: 0,
            active_faith_decree: None,
            faith_decrees_issued: 0,
        }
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
    IssueCrossWorldFaithDecree(u8),
    DescendToMortalJianghu { as_avatar: bool },
    AscendBackFromMortalVisit,
    EnterYaochiBaguaHeistMap,
    LootCelestialVaultFixture,
    EnterLingxiaoThroneGauntlet,
    ExitCelestialRaidMap,
    FoundImmortalBranchSect { name: Option<String> },
    PullMortalRosterUpward,
}
