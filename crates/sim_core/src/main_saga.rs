//! Pillar 2: The Sundered Firmament Main Saga (5-Act Arc, 3 Endings) & 4 Signature Companions.
//!
//! Design goals:
//! - Optional & replayable: initializes silently in `QuestLog` + `AtlasIntelState` with ZERO
//!   forced Turn-1 popups. Beats only surface via organic arrival, lore steles, Dialogue Studio
//!   chips, or explicit `trigger_saga_beat` / `trigger_companion_arc_beat`.
//! - Zero new Bevy schedule systems and zero new GDScript windows.
//! - Reuses `QuestLog`, `PendingWorldEvent`, `NemesisBoard`, `LoreCodexState`, `AtlasIntelState`,
//!   `TianjiState`, and `EarnedTitles`.
//! - Determinism: isolated `SimRng::derive` streams; `BTreeMap`/`BTreeSet`; `#[serde(default)]`
//!   everywhere for backward-compatible saves. Zero em-dashes.

use crate::atlas_intel::AtlasIntelState;
use crate::components::{
    BlocksMovement, Companion, Cultivation, Dead, DirectPlayerControl, DisplayName,
    Faction, Health, Home, HostileAi, Inventory, NeutralAi, ProperName, SignatureCompanionMark,
    StableId, TacticalState, Wallet,
};
use crate::grid::{GridPos, Tile};
use crate::items::spawn_standard_item;
use crate::nemesis::{NemesisBoard, NemesisMark, mint_social_nemesis};
use crate::quests::{QuestEntry, QuestLog, QuestObjectiveKind, QuestStatus, QuestStream};
use crate::rng::{SimRng, WorldSeed};
use crate::sim::Simulation;
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::tianji_scrolls::{RankEntry, RankingBoard, TianjiState};
use crate::titles_epithets::EarnedTitles;
use crate::wacky_mini::{PendingWorldEvent, WackyMiniState, WorldEventChoice, WorldEventKind};
use crate::world_sim::{SiteKind, WorldState};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const STREAM_MAIN_SAGA: u64 = 0x5A6A_0001_FEED_BEEF;
const STREAM_SIG_COMP: u64 = 0x516C_0002_C0FF_EE01;

/// Sequential acts of *The Sundered Firmament* optional Main Saga.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SagaAct {
    #[default]
    Act1CrackedSkySeal,
    Act2ThreeBrokenLintels,
    Act3CourtMarketShadow,
    Act4SkyScarSanctum,
    Act5NineGateReckoning,
    EpilogueComplete,
}

impl SagaAct {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Act1CrackedSkySeal => "Act I: The Cracked Sky-Seal",
            Self::Act2ThreeBrokenLintels => "Act II: Three Broken Lintels",
            Self::Act3CourtMarketShadow => "Act III: Court, Market & Shadow",
            Self::Act4SkyScarSanctum => "Act IV: Sky-Scar Sanctum",
            Self::Act5NineGateReckoning => "Act V: Nine-Gate Reckoning",
            Self::EpilogueComplete => "Epilogue: Firmament Settled",
        }
    }

    pub const fn step_number(self) -> u8 {
        match self {
            Self::Act1CrackedSkySeal => 1,
            Self::Act2ThreeBrokenLintels => 2,
            Self::Act3CourtMarketShadow => 3,
            Self::Act4SkyScarSanctum => 4,
            Self::Act5NineGateReckoning => 5,
            Self::EpilogueComplete => 5,
        }
    }
}

/// Ideological stance chosen in Act I and culminating in Act V's ending.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SagaStance {
    #[default]
    Undecided,
    OrthodoxRestoration,
    SovereignDefiance,
    RootlessUnbinding,
}

impl SagaStance {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Undecided => "Undecided",
            Self::OrthodoxRestoration => "Orthodox Restoration",
            Self::SovereignDefiance => "Sovereign Defiance",
            Self::RootlessUnbinding => "Rootless Unbinding",
        }
    }
}

/// The 4 handcrafted Signature Companions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignatureCompanionId {
    ShenQinghe,
    BaiTiesheng,
    SuMiaoyin,
    MasterWuchen,
}

impl SignatureCompanionId {
    pub const ALL: [Self; 4] = [
        Self::ShenQinghe,
        Self::BaiTiesheng,
        Self::SuMiaoyin,
        Self::MasterWuchen,
    ];

    pub const fn as_key(self) -> &'static str {
        match self {
            Self::ShenQinghe => "shen_qinghe",
            Self::BaiTiesheng => "bai_tiesheng",
            Self::SuMiaoyin => "su_miaoyin",
            Self::MasterWuchen => "master_wuchen",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "shen_qinghe" => Some(Self::ShenQinghe),
            "bai_tiesheng" => Some(Self::BaiTiesheng),
            "su_miaoyin" => Some(Self::SuMiaoyin),
            "master_wuchen" => Some(Self::MasterWuchen),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::ShenQinghe => "Shen Qinghe",
            Self::BaiTiesheng => "Bai Tiesheng",
            Self::SuMiaoyin => "Su Miaoyin",
            Self::MasterWuchen => "Master Wuchen",
        }
    }

    pub const fn epithet(self) -> &'static str {
        match self {
            Self::ShenQinghe => "Broken-Hilt Exile",
            Self::BaiTiesheng => "Nine-Pockets Broker",
            Self::SuMiaoyin => "Cinder-Furnace Alchemist",
            Self::MasterWuchen => "Dustless Bell-Monk",
        }
    }

    pub const fn creature_kind(self) -> &'static str {
        match self {
            Self::ShenQinghe => "sect_disciple",
            Self::BaiTiesheng => "shadow_broker",
            Self::SuMiaoyin => "herbalist",
            Self::MasterWuchen => "monastic_abbot",
        }
    }

    pub const fn faction(self) -> &'static str {
        match self {
            Self::ShenQinghe => "jianghu",
            Self::BaiTiesheng => "emerald_market",
            Self::SuMiaoyin => "willow_ford",
            Self::MasterWuchen => "azure_cloud_sect",
        }
    }

    pub const fn archetype_summary(self) -> &'static str {
        match self {
            Self::ShenQinghe => "Disgraced sword cultivator hunting the broken scabbard of Azure Lantern Hall.",
            Self::BaiTiesheng => "Silver-tongued underworld appraiser trading secrets, warrants, and favors.",
            Self::SuMiaoyin => "Heterodox pill-crafter obsessed with tempering a living soul-cauldron.",
            Self::MasterWuchen => "Quiet monastic elder walking the dusty road to soothe sky-borne Heart Demons.",
        }
    }

    pub const fn passive_label(self) -> &'static str {
        match self {
            Self::ShenQinghe => "+12% Sword Damage",
            Self::BaiTiesheng => "-25% Crime Heat Gain",
            Self::SuMiaoyin => "+12 Cauldron Harmony",
            Self::MasterWuchen => "+10% Breakthrough & -3 Heart Demon",
        }
    }

    pub fn stage_greeting(self, stage: u8, recruited: bool) -> &'static str {
        match (self, recruited, stage) {
            (Self::ShenQinghe, false, _) => {
                "\"A cracked seal overhead and a chipped blade in my palm. Walk with me if you mean to see who broke the sky.\""
            }
            (Self::ShenQinghe, true, 0) => {
                "\"Keep your guard clean. When we pass a quiet courtyard, I want to tell you about the night Azure Lantern fell.\""
            }
            (Self::ShenQinghe, true, 1) => {
                "\"My senior brother still carries the matching hilt. When the lintels wake, his shadow will not be far.\""
            }
            (Self::ShenQinghe, true, 2) => {
                "\"The old oath is dust now. One more turn of the wheel and I reforge the edge for the living, not the dead.\""
            }
            (Self::ShenQinghe, true, _) => {
                "\"My sword belongs to the road ahead now. Strike cleanly and I will hold the flank.\""
            }

            (Self::BaiTiesheng, false, _) => {
                "\"Every gate in the empire has a latch, and every latch has a price. Care for a partner who keeps ledgers instead of grudges?\""
            }
            (Self::BaiTiesheng, true, 0) => {
                "\"I smell wet ink and fresh warrants. Speak when you want to peek behind the auction curtain.\""
            }
            (Self::BaiTiesheng, true, 1) => {
                "\"Someone bought up half the sky-iron tallies under a dead merchant's seal. That trail points right at our rival.\""
            }
            (Self::BaiTiesheng, true, 2) => {
                "\"Give me one honest nod and I burn the black-book debt sheets tying three towns to the court.\""
            }
            (Self::BaiTiesheng, true, _) => {
                "\"Heat fades faster when the right constables owe you supper. Carry on, partner.\""
            }

            (Self::SuMiaoyin, false, _) => {
                "\"Orthodox elders call my furnace reckless because it refuses to flatter dead heavens. Want an alchemist who actually tests her pills?\""
            }
            (Self::SuMiaoyin, true, 0) => {
                "\"Stop squinting at the soot. When you have a moment, I need a second pair of eyes on the Living Pill diagram.\""
            }
            (Self::SuMiaoyin, true, 1) => {
                "\"The crack in the Firmament leaks cold metal-qi. Refined right, it stops scorched meridians dead in their tracks.\""
            }
            (Self::SuMiaoyin, true, 2) => {
                "\"One final tempering turn. Help me steady the lid and neither heaven nor court breaks our cauldron again.\""
            }
            (Self::SuMiaoyin, true, _) => {
                "\"Five phases humming like a tea kettle. Bring me herbs and I will hand you miracles.\""
            }

            (Self::MasterWuchen, false, _) => {
                "\"The firmament cracks where pride grows brittle. If your mind seeks stillness on a loud road, this monk will walk beside you.\""
            }
            (Self::MasterWuchen, true, 0) => {
                "\"Breathe beneath the ribs, not behind the teeth. When you are ready, let us discuss the old bell beneath Sky-Scar.\""
            }
            (Self::MasterWuchen, true, 1) => {
                "\"Our rival fears silence more than steel. Remember that when their decrees try to shout inside your sea of consciousness.\""
            }
            (Self::MasterWuchen, true, 2) => {
                "\"One final vigil to lay the nameless dead to rest. Then my beads hang loose at last.\""
            }
            (Self::MasterWuchen, true, _) => {
                "\"Clouds gather and disperse; your sea of heart stays clear. Step forward whenever the realm beckons.\""
            }
        }
    }
}

/// Persistent progress for one Signature Companion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SignatureCompanionState {
    pub id: SignatureCompanionId,
    pub home_site_id: u16,
    pub spawned: bool,
    pub recruited: bool,
    /// 0 = newly met/recruited, 1 = Act I bond beat done, 2 = Act II reckoning done, 3 = arc complete (passive unlocked).
    pub arc_stage: u8,
    pub stable_id: Option<u64>,
    pub banter_seen: BTreeSet<String>,
}

impl Default for SignatureCompanionState {
    fn default() -> Self {
        Self {
            id: SignatureCompanionId::ShenQinghe,
            home_site_id: 0,
            spawned: false,
            recruited: false,
            arc_stage: 0,
            stable_id: None,
            banter_seen: BTreeSet::new(),
        }
    }
}

/// Persistent state for Pillar 2's optional Main Saga and 4 Signature Companions.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MainSagaState {
    pub initialized: bool,
    pub act: SagaAct,
    pub stance: SagaStance,
    pub rival_name: String,
    pub rival_faction: String,
    pub rival_nemesis_id: Option<u64>,
    pub rival_entity_sid: Option<u64>,
    pub rival_defeated: bool,
    pub lintel_sites: Vec<u16>,
    pub lintels_visited: BTreeSet<u16>,
    pub seal_acquired: bool,
    pub ending_title: Option<String>,
    pub ending_summary: Option<String>,
    pub active_event_kind: String,
    pub active_companion: Option<SignatureCompanionId>,
    pub latest_beat: String,
    pub quest_id: Option<u32>,
    pub companions: BTreeMap<SignatureCompanionId, SignatureCompanionState>,
}

impl Default for MainSagaState {
    fn default() -> Self {
        Self {
            initialized: false,
            act: SagaAct::Act1CrackedSkySeal,
            stance: SagaStance::Undecided,
            rival_name: "Censor Gu Tianheng".to_string(),
            rival_faction: "mortal_imperial_court".to_string(),
            rival_nemesis_id: None,
            rival_entity_sid: None,
            rival_defeated: false,
            lintel_sites: Vec::new(),
            lintels_visited: BTreeSet::new(),
            seal_acquired: false,
            ending_title: None,
            ending_summary: None,
            active_event_kind: String::new(),
            active_companion: None,
            latest_beat: "Rumors whisper of a hairline crack splitting the upper Sky-Seal.".to_string(),
            quest_id: None,
            companions: BTreeMap::new(),
        }
    }
}

const RIVAL_SURNAMES: &[&str] = &["Gu", "Xiao", "Wei", "Pei", "Xue", "Huo"];
const RIVAL_GIVENS: &[&str] = &["Tianheng", "Wuji", "Cangyue", "Jianming", "Shuanghua", "Yanzhao"];

fn saga_quest_progress(act: SagaAct) -> u32 {
    match act {
        SagaAct::Act1CrackedSkySeal => 0,
        SagaAct::Act2ThreeBrokenLintels => 1,
        SagaAct::Act3CourtMarketShadow => 2,
        SagaAct::Act4SkyScarSanctum => 3,
        SagaAct::Act5NineGateReckoning => 4,
        SagaAct::EpilogueComplete => 5,
    }
}

fn saga_quest_description(state: &MainSagaState) -> String {
    match state.act {
        SagaAct::Act1CrackedSkySeal => format!(
            "A hairline crack splits the Firmament. {} watches from the shadows. Speak with a sage or trigger the Saga beat to declare your stance.",
            state.rival_name
        ),
        SagaAct::Act2ThreeBrokenLintels => format!(
            "Inspect the three Broken Lintels ({}/3) marked on your Atlas, or read ancient lore steles to trace the fracture.",
            state.lintels_visited.len().min(3)
        ),
        SagaAct::Act3CourtMarketShadow => format!(
            "Navigate Court, Market, or Sect Council politics to recover the Firmament Seal before {}.",
            state.rival_name
        ),
        SagaAct::Act4SkyScarSanctum => format!(
            "Confront {} at the Sky-Scar Sanctum by steel or endure the Heart-Demon decree trial.",
            state.rival_name
        ),
        SagaAct::Act5NineGateReckoning => {
            "Ascend to the Nine-Gate Reckoning and decide the fate of the Sundered Firmament.".to_string()
        }
        SagaAct::EpilogueComplete => state
            .ending_summary
            .clone()
            .unwrap_or_else(|| "The Sundered Firmament Saga has concluded.".to_string()),
    }
}

fn upsert_saga_quest(world: &mut World) {
    let Some(ms) = world.get_resource::<MainSagaState>().cloned() else {
        return;
    };
    if world.get_resource::<QuestLog>().is_none() {
        world.insert_resource(QuestLog::default());
    }
    let progress = saga_quest_progress(ms.act);
    let desc = saga_quest_description(&ms);
    let status = match ms.act {
        SagaAct::EpilogueComplete => QuestStatus::Claimed,
        _ => QuestStatus::Active,
    };
    let target_coords = world.get_resource::<WorldState>().and_then(|ws| {
        ms.lintel_sites
            .iter()
            .find(|sid| !ms.lintels_visited.contains(sid))
            .and_then(|sid| ws.sites.get(*sid as usize))
            .map(|s| (s.x, s.y))
    });
    let mut log = world.resource_mut::<QuestLog>();
    let existing_idx = ms
        .quest_id
        .and_then(|qid| log.quests.iter().position(|q| q.id == qid))
        .or_else(|| log.quests.iter().position(|q| q.stream == QuestStream::MainSaga));
    if let Some(idx) = existing_idx {
        let q = &mut log.quests[idx];
        let qid = q.id;
        q.progress = progress;
        q.target_count = 5;
        q.description = desc;
        q.status = status;
        q.target_coords = target_coords;
        q.pinned_on_atlas = target_coords.is_some();
        world.resource_mut::<MainSagaState>().quest_id = Some(qid);
        return;
    }
    let id = log.next_id;
    log.next_id = log.next_id.saturating_add(1);
    log.quests.push(QuestEntry {
        id,
        stream: QuestStream::MainSaga,
        title: "The Sundered Firmament".to_string(),
        issuer_faction: "jianghu".to_string(),
        description: desc,
        objective: QuestObjectiveKind::AdvanceMainSaga,
        target_count: 5,
        progress,
        reward_copper: 250,
        reward_stones: 12,
        reward_merit: 50,
        reward_rep: 30,
        status,
        target_coords,
        target_site_name: None,
        star_rating: 5,
        deadline_day: None,
        pinned_on_atlas: target_coords.is_some(),
        source_board: "main_saga".to_string(),
        biaoju_dest_site: None,
    });
    world.resource_mut::<MainSagaState>().quest_id = Some(id);
}

fn upsert_companion_quest(world: &mut World, cid: SignatureCompanionId, stage: u8) {
    if world.get_resource::<QuestLog>().is_none() {
        world.insert_resource(QuestLog::default());
    }
    let key = format!("sig_comp:{}", cid.as_key());
    let status = if stage >= 3 {
        QuestStatus::Claimed
    } else {
        QuestStatus::Active
    };
    let desc = if stage >= 3 {
        format!(
            "{}'s arc is complete. Passive perk unlocked: {}.",
            cid.name(),
            cid.passive_label()
        )
    } else {
        format!(
            "{} ({}/3): {} Unlocks: {}.",
            cid.name(),
            stage.min(3),
            cid.archetype_summary(),
            cid.passive_label()
        )
    };
    let mut log = world.resource_mut::<QuestLog>();
    if let Some(q) = log.quests.iter_mut().find(|q| q.source_board == key) {
        q.progress = u32::from(stage.min(3));
        q.status = status;
        q.description = desc;
        return;
    }
    let id = log.next_id;
    log.next_id = log.next_id.saturating_add(1);
    log.quests.push(QuestEntry {
        id,
        stream: QuestStream::CompanionArc,
        title: format!("{}: {}", cid.name(), cid.epithet()),
        issuer_faction: cid.faction().to_string(),
        description: desc,
        objective: QuestObjectiveKind::AdvanceCompanionArc,
        target_count: 3,
        progress: u32::from(stage.min(3)),
        reward_copper: 80,
        reward_stones: 4,
        reward_merit: 20,
        reward_rep: 15,
        status,
        target_coords: None,
        target_site_name: None,
        star_rating: 3,
        deadline_day: None,
        pinned_on_atlas: false,
        source_board: key,
        biaoju_dest_site: None,
    });
}

fn pin_sites_on_atlas(world: &mut World, site_ids: &[u16]) {
    let mut to_pin = Vec::new();
    if let Some(mut ws) = world.get_resource_mut::<WorldState>() {
        for &sid in site_ids {
            if let Some(site) = ws.sites.get_mut(sid as usize) {
                site.discovered = true;
                to_pin.push(format!("site:{sid}"));
            }
        }
    }
    if let Some(mut intel) = world.get_resource_mut::<AtlasIntelState>() {
        for key in to_pin {
            intel.pinpointed_keys.insert(key);
        }
    }
}

/// Silently initialize `MainSagaState` and its optional `QuestLog` entry (NO Turn-1 popup).
pub fn init_main_saga_state(world: &mut World) {
    if world.get_resource::<MainSagaState>().is_none() {
        world.insert_resource(MainSagaState::default());
    }
    if world.resource::<MainSagaState>().initialized {
        return;
    }
    let seed = world.get_resource::<WorldSeed>().map_or(1, |s| s.0);
    let mut rng = SimRng::derive(seed, STREAM_MAIN_SAGA);
    let s_idx = rng.range_inclusive(0, (RIVAL_SURNAMES.len() - 1) as i32) as usize;
    let g_idx = rng.range_inclusive(0, (RIVAL_GIVENS.len() - 1) as i32) as usize;
    let rival_name = format!("Censor {} {}", RIVAL_SURNAMES[s_idx], RIVAL_GIVENS[g_idx]);

    let site_meta: Vec<(u16, SiteKind)> = world
        .get_resource::<WorldState>()
        .map(|ws| ws.sites.iter().map(|s| (s.id, s.kind)).collect())
        .unwrap_or_default();
    let total = site_meta.len();
    let fallback = |idx: usize| -> u16 {
        if total == 0 {
            0
        } else {
            site_meta[idx % total].0
        }
    };

    // Pick 3 distinct lintel sites, preferring SecretRealm / Sect / MarketTown.
    let mut lintel_sites: Vec<u16> = Vec::new();
    for pref in [
        SiteKind::SecretRealm,
        SiteKind::Sect,
        SiteKind::MarketTown,
        SiteKind::ImperialCapital,
        SiteKind::Village,
    ] {
        for &(id, kind) in &site_meta {
            if kind == pref && !lintel_sites.contains(&id) && id != 0 {
                lintel_sites.push(id);
                if lintel_sites.len() == 3 {
                    break;
                }
            }
        }
        if lintel_sites.len() == 3 {
            break;
        }
    }
    for i in 0..3 {
        if lintel_sites.len() < 3 {
            let cand = fallback(i);
            if !lintel_sites.contains(&cand) || total <= lintel_sites.len() {
                lintel_sites.push(cand);
            }
        }
    }

    // Assign home sites for the 4 handcrafted signature companions.
    let shen_site = 0u16;
    let bai_site = site_meta
        .iter()
        .find(|(id, k)| *id != 0 && matches!(k, SiteKind::MarketTown | SiteKind::BanditFortress))
        .map_or_else(|| fallback(1), |(id, _)| *id);
    let su_site = site_meta
        .iter()
        .find(|(id, k)| *id != 0 && matches!(k, SiteKind::Sect | SiteKind::Village))
        .map_or_else(|| fallback(2), |(id, _)| *id);
    let wuchen_site = site_meta
        .iter()
        .find(|(id, k)| {
            *id != 0 && *id != su_site && matches!(k, SiteKind::ImperialCapital | SiteKind::Sect)
        })
        .map_or_else(|| fallback(3), |(id, _)| *id);

    let mut companions = BTreeMap::new();
    for (cid, home_site_id) in [
        (SignatureCompanionId::ShenQinghe, shen_site),
        (SignatureCompanionId::BaiTiesheng, bai_site),
        (SignatureCompanionId::SuMiaoyin, su_site),
        (SignatureCompanionId::MasterWuchen, wuchen_site),
    ] {
        companions.insert(
            cid,
            SignatureCompanionState {
                id: cid,
                home_site_id,
                ..Default::default()
            },
        );
    }

    {
        let mut ms = world.resource_mut::<MainSagaState>();
        ms.initialized = true;
        ms.rival_name = rival_name;
        ms.lintel_sites = lintel_sites;
        ms.companions = companions;
        ms.latest_beat =
            "A hairline crack glimmers over the northern horizon. The Sundered Firmament waits."
                .to_string();
    }
}

fn find_free_spawn_near_player(world: &World) -> GridPos {
    let ppos = world
        .iter_entities()
        .find(|er| er.contains::<DirectPlayerControl>() && er.get::<Dead>().is_none())
        .and_then(|er| er.get::<GridPos>().copied())
        .unwrap_or(GridPos::new(10, 10));
    let map = world.resource::<crate::grid::TileMap>();
    let is_clear = |p: GridPos| -> bool {
        if !map.in_bounds(p) || !map.is_walkable(p) {
            return false;
        }
        let t = map.get(p);
        if t.is_water() || matches!(t, Tile::StairsDown | Tile::StairsUp) {
            return false;
        }
        !world.iter_entities().any(|er| {
            er.get::<Dead>().is_none()
                && er.contains::<BlocksMovement>()
                && er.get::<GridPos>() == Some(&p)
        })
    };
    let orth_open_count = |p: GridPos| -> usize {
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .filter(|(ox, oy)| is_clear(GridPos::new(p.x + ox, p.y + oy)))
            .count()
    };

    // Pass 1: open courtyard tile at radius 3..=7 so companions never crowd the player or block doors.
    for r in 3i32..=7 {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                let p = GridPos::new(ppos.x + dx, ppos.y + dy);
                if is_clear(p) && orth_open_count(p) == 4 {
                    return p;
                }
            }
        }
    }
    // Pass 2: fallback radius 2..=8 with >= 2 open orthogonal neighbors.
    for r in 2i32..=8 {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                let p = GridPos::new(ppos.x + dx, ppos.y + dy);
                if is_clear(p) && orth_open_count(p) >= 2 {
                    return p;
                }
            }
        }
    }
    // Pass 3: last resort radius 1..=8 any valid unoccupied tile.
    for r in 1i32..=8 {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                let p = GridPos::new(ppos.x + dx, ppos.y + dy);
                if is_clear(p) {
                    return p;
                }
            }
        }
    }
    ppos
}

fn queue_event(
    world: &mut World,
    kind: WorldEventKind,
    event_key: &str,
    badge: &str,
    title: impl Into<String>,
    body: impl Into<String>,
    choices: Vec<WorldEventChoice>,
) -> bool {
    if world.get_resource::<WackyMiniState>().is_none() {
        world.insert_resource(WackyMiniState::default());
    }
    let ev_id = {
        let mut wm = world.resource_mut::<WackyMiniState>();
        wm.next_event_id = wm.next_event_id.saturating_add(1).max(1);
        wm.next_event_id
    };
    if let Some(mut ms) = world.get_resource_mut::<MainSagaState>() {
        ms.active_event_kind = event_key.to_string();
    }
    world.resource_mut::<WackyMiniState>().pending_event = Some(PendingWorldEvent {
        id: ev_id,
        kind,
        badge: badge.to_string(),
        title: title.into(),
        body: body.into(),
        choices,
        ..Default::default()
    });
    true
}

fn mk_choice(label: &str, hint: &str, accent: bool) -> WorldEventChoice {
    WorldEventChoice {
        label: label.to_string(),
        hint: hint.to_string(),
        accent,
        ..Default::default()
    }
}

/// Spawn any unspawned Signature Companions assigned to `site_id` using an isolated RNG stream.
/// Preserves the main `NameRng` state so existing deterministic generation is untouched.
pub fn spawn_signature_companions_for_site(sim: &mut Simulation, site_id: u16) -> Vec<SignatureCompanionId> {
    init_main_saga_state(sim.world_mut());
    if sim.in_overworld_map() {
        return Vec::new();
    }
    let due: Vec<SignatureCompanionId> = sim
        .world()
        .resource::<MainSagaState>()
        .companions
        .values()
        .filter(|c| c.home_site_id == site_id && !c.spawned)
        .map(|c| c.id)
        .collect();
    let mut spawned = Vec::new();
    let seed = sim.seed();
    for cid in due {
        let creature_id = if sim.content().creatures.contains_key(cid.creature_kind()) {
            cid.creature_kind()
        } else {
            "sect_disciple"
        };
        let pos = find_free_spawn_near_player(sim.world());
        let saved_name_rng = sim.world().resource::<crate::names::NameRng>().0.clone();
        let mut isolated = SimRng::derive(seed ^ STREAM_SIG_COMP, site_id as u64 ^ (cid as u64 * 131));
        let ok = sim.spawn_creature_with_rng(creature_id, pos, false, Some(&mut isolated));
        sim.world_mut().resource_mut::<crate::names::NameRng>().0 = saved_name_rng;
        if let Ok(ent) = ok {
            let sid = sim.world().get::<StableId>(ent).map(|s| s.0);
            {
                let mut em = sim.world_mut().entity_mut(ent);
                em.remove::<HostileAi>();
                em.insert((NeutralAi, Home(pos), crate::components::AuraStance::Restrained));
                em.insert(DisplayName(cid.name().to_string()));
                em.insert(ProperName);
                em.insert(Faction(cid.faction().to_string()));
                em.insert(SignatureCompanionMark(cid));
            }
            if let Some(cs) = sim
                .world_mut()
                .resource_mut::<MainSagaState>()
                .companions
                .get_mut(&cid)
            {
                cs.spawned = true;
                cs.stable_id = sid;
            }
            spawned.push(cid);
        }
    }
    spawned
}

fn find_companion_entity(world: &World, cid: SignatureCompanionId) -> Option<Entity> {
    world
        .iter_entities()
        .find(|er| {
            er.get::<Dead>().is_none()
                && er.get::<SignatureCompanionMark>().is_some_and(|m| m.0 == cid)
        })
        .map(|er| er.id())
}

/// Recruit a spawned Signature Companion into the player's party and open their 3-stage arc.
pub fn recruit_signature_companion(sim: &mut Simulation, cid: SignatureCompanionId) -> Result<String, String> {
    init_main_saga_state(sim.world_mut());
    let player_sid = sim
        .player()
        .and_then(|p| sim.world().get::<StableId>(p).map(|s| s.0))
        .ok_or("No active protagonist.")?;
    let npc = find_companion_entity(sim.world(), cid)
        .ok_or_else(|| format!("{} is not currently on this map.", cid.name()))?;
    {
        let mut em = sim.world_mut().entity_mut(npc);
        em.remove::<(NeutralAi, Home, HostileAi)>();
        em.insert((Companion { leader: player_sid }, crate::companions::CompanionOrder::default()));
    }
    if let Some(cs) = sim
        .world_mut()
        .resource_mut::<MainSagaState>()
        .companions
        .get_mut(&cid)
    {
        cs.recruited = true;
    }
    upsert_companion_quest(sim.world_mut(), cid, 0);
    let msg = format!(
        "{} ({}) joins your road! Arc opened (0/3). Perk at stage 3: {}.",
        cid.name(),
        cid.epithet(),
        cid.passive_label()
    );
    push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}

/// Trigger the next 3-stage personal arc beat for a recruited Signature Companion.
pub fn trigger_companion_arc_beat(sim: &mut Simulation, cid: SignatureCompanionId) -> Result<String, String> {
    init_main_saga_state(sim.world_mut());
    let (recruited, stage) = sim
        .world()
        .resource::<MainSagaState>()
        .companions
        .get(&cid)
        .map(|c| (c.recruited, c.arc_stage))
        .ok_or("Unknown signature companion.")?;
    if !recruited {
        return Err(format!("Recruit {} first before advancing their arc.", cid.name()));
    }
    if stage >= 3 {
        return Ok(format!(
            "{}'s arc is already complete ({}).",
            cid.name(),
            cid.passive_label()
        ));
    }
    sim.world_mut().resource_mut::<MainSagaState>().active_companion = Some(cid);
    let (title, body, c0, c1) = match (cid, stage) {
        (SignatureCompanionId::ShenQinghe, 0) => (
            "Shen Qinghe: The Broken Hilt",
            "Over a roadside brazier, Shen Qinghe unwraps a scorched scabbard from Azure Lantern Hall. 'My senior brother claimed the Sky-Seal cracked by accident. I saw him draw the pin.'",
            "Swear to back his inquiry",
            "Urge restraint until the proof is cold",
        ),
        (SignatureCompanionId::ShenQinghe, 1) => (
            "Shen Qinghe: Name in the Register",
            "A torn garrison ledger matches the alloy of the broken blade. Shen Qinghe's wrist shakes with decades of swallowed anger.",
            "Temper his intent with steel focus",
            "Remind him the living matter more than revenge",
        ),
        (SignatureCompanionId::ShenQinghe, _) => (
            "Shen Qinghe: Edge Reforged",
            "At dawn he snaps the cracked lantern tassel from his hilt and bows. 'From here on, my sword answers your call, not old ghosts.'",
            "Seal the Sword-Oath (+12% Sword Damage)",
            "Share a quiet bowl of wine (+12% Sword Damage)",
        ),
        (SignatureCompanionId::BaiTiesheng, 0) => (
            "Bai Tiesheng: The Wet Ink Ledger",
            "Bai Tiesheng spreads a damp account sheet across the tea table. 'Half the northern constables paid off the Sky-Scar freight in unmarked copper.'",
            "Buy the witness silence cleanly",
            "Copy the ledger for blackmail leverage",
        ),
        (SignatureCompanionId::BaiTiesheng, 1) => (
            "Bai Tiesheng: Ghost Debt Tallies",
            "An old clerk threatens to expose the market's smugglers unless someone clears his brother's warrant.",
            "Forge a clean dismissal stamp",
            "Slip him road silver to vanish",
        ),
        (SignatureCompanionId::BaiTiesheng, _) => (
            "Bai Tiesheng: Nine-Pockets Pact",
            "He tosses the last blackmail receipt into the charcoal pan. 'My network owes you a life. Warrants will trip over your cloak from now on.'",
            "Accept the broker's seal (-25% Crime Heat)",
            "Keep it off the books (-25% Crime Heat)",
        ),
        (SignatureCompanionId::SuMiaoyin, 0) => (
            "Su Miaoyin: Scorched Diagram",
            "Su Miaoyin shows you a charred pill chart torn from a sect archive. 'The orthodox masters sealed the Living Pill page because mortals kept surviving tribulations with it.'",
            "Help her rebalance the fire ratio",
            "Supply cooling spirit notes",
        ),
        (SignatureCompanionId::SuMiaoyin, 1) => (
            "Su Miaoyin: Cold Metal Qi",
            "Shards of crack-tainted iron rattle inside her mortar. She insists they can stabilize volatile cauldrons instead of shattering them.",
            "Steady the lid during ignition",
            "Anchor the venting rune with qi",
        ),
        (SignatureCompanionId::SuMiaoyin, _) => (
            "Su Miaoyin: The Living Furnace",
            "Golden mist rises from a flawless trial batch without a single crack. She grins behind soot smudges. 'I am officially your cauldron insurance.'",
            "Toast the harmony (+12 Cauldron Harmony)",
            "Archive the formula (+12 Cauldron Harmony)",
        ),
        (SignatureCompanionId::MasterWuchen, 0) => (
            "Master Wuchen: The Silent Bell",
            "The monk places a bronze clapper on the table. 'Before the firmament cracked, this bell rang once a century. Now it hums whenever pride swells inside a cultivator.'",
            "Sit through the quiet watch",
            "Ask about the night it cracked",
        ),
        (SignatureCompanionId::MasterWuchen, 1) => (
            "Master Wuchen: Ash of Names",
            "Along a cold stream, Wuchen folds paper boats for pilgrims killed by falling seal-shards.",
            "Join him in chanting the vigil",
            "Carve a plain stone marker",
        ),
        (SignatureCompanionId::MasterWuchen, _) => (
            "Master Wuchen: Dustless Mirror",
            "He slips an old wooden bead onto your wrist. 'When your heart grows noisy at the gate of breakthrough, let this silence hold the latch.'",
            "Bow in gratitude (+10% BT, -3 Heart Demon)",
            "Receive the bead quietly (+10% BT, -3 Heart Demon)",
        ),
    };
    queue_event(
        sim.world_mut(),
        WorldEventKind::CompanionArc,
        &format!("comp_{}_{}", cid.as_key(), stage),
        "COMPANION ARC",
        title,
        body,
        vec![
            mk_choice(c0, &format!("Advance arc ({}/3)", stage + 1), true),
            mk_choice(c1, &format!("Advance arc ({}/3)", stage + 1), false),
        ],
    );
    Ok(format!("{}'s personal beat opens.", cid.name()))
}

/// Resolve a `WorldEventKind::CompanionArc` choice.
pub fn resolve_companion_world_event(sim: &mut Simulation, choice_idx: u8) -> Result<String, String> {
    let cid = sim
        .world_mut()
        .resource_mut::<MainSagaState>()
        .active_companion
        .take()
        .ok_or("No active companion arc event.")?;
    let next_stage = {
        let mut ms = sim.world_mut().resource_mut::<MainSagaState>();
        let entry = ms.companions.entry(cid).or_insert_with(|| SignatureCompanionState {
            id: cid,
            ..Default::default()
        });
        entry.arc_stage = (entry.arc_stage + 1).min(3);
        entry.arc_stage
    };
    upsert_companion_quest(sim.world_mut(), cid, next_stage);
    if let Some(p) = sim.player() {
        let bonus_copper = if choice_idx == 0 { 25 } else { 15 };
        if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(p) {
            w.receive_copper_value(bonus_copper);
        }
        if next_stage >= 3 {
            let _ = give_item(sim.world_mut(), p, "spirit_stone");
        }
    }
    let msg = if next_stage >= 3 {
        format!(
            "{}'s arc is complete (3/3)! Permanent party perk active: {}.",
            cid.name(),
            cid.passive_label()
        )
    } else {
        format!(
            "{}'s bond deepens ({next_stage}/3).",
            cid.name()
        )
    };
    push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}

fn give_item(world: &mut World, player: Entity, item_id: &str) -> bool {
    let Some(e) = spawn_standard_item(world, item_id) else {
        return false;
    };
    if let Some(mut inv) = world.get_mut::<Inventory>(player) {
        inv.items.push(e);
        true
    } else {
        world.despawn(e);
        false
    }
}

/// Queue the current Act's Main Saga event popup (player-initiated or organic arrival).
pub fn trigger_saga_beat(sim: &mut Simulation) -> Result<String, String> {
    init_main_saga_state(sim.world_mut());
    let ms = sim.world().resource::<MainSagaState>().clone();
    if ms.act == SagaAct::EpilogueComplete {
        return Ok(format!(
            "The Sundered Firmament Saga is complete: {}",
            ms.ending_title.as_deref().unwrap_or("Firmament Settled")
        ));
    }
    let rival = ms.rival_name.clone();
    let queued = match ms.act {
        SagaAct::Act1CrackedSkySeal => queue_event(
            sim.world_mut(),
            WorldEventKind::MainSaga,
            "saga_act1",
            "MAIN SAGA · ACT I",
            "The Cracked Sky-Seal",
            format!(
                "A pale fracture stretches across the upper clouds. A sealed courier slip names {rival} as the inquisitor dispatched to silence witnesses. Where do you stand?"
            ),
            vec![
                mk_choice("Orthodox Restoration", "Mend the seal; protect the mortal order", true),
                mk_choice("Sovereign Defiance", "Claim the fracture's authority for yourself", false),
                mk_choice("Rootless Unbinding", "Tear the decrees loose and free the sky", false),
            ],
        ),
        SagaAct::Act2ThreeBrokenLintels => {
            if ms.lintels_visited.len() < 3 {
                return Ok(format!(
                    "Act II: Visit the remaining Broken Lintels ({}/3) or read ancient lore steles.",
                    ms.lintels_visited.len()
                ));
            }
            queue_event(
                sim.world_mut(),
                WorldEventKind::MainSaga,
                "saga_act2_climax",
                "MAIN SAGA · ACT II",
                "Echo of the Three Lintels",
                format!(
                    "All three Broken Lintels resonate in tune, projecting {rival}'s seal across the stones. A fresh insight settles into your meridians."
                ),
                vec![
                    mk_choice("Decipher the seal pattern (+15 Dao)", "Advance to Act III", true),
                    mk_choice("Challenge the projection directly (+15 Dao)", "Advance to Act III", false),
                ],
            )
        }
        SagaAct::Act3CourtMarketShadow => queue_event(
            sim.world_mut(),
            WorldEventKind::MainSaga,
            "saga_act3_seal",
            "MAIN SAGA · ACT III",
            "Court, Market & Shadow",
            format!(
                "{rival} has cornered the Firmament Seal behind three locked gates: the Jade Palace, the Velvet Auction Hall, and the Sect Council. How do you claim it?"
            ),
            vec![
                mk_choice("Petition the Jade Palace", "Take the Firmament Seal by court decree", true),
                mk_choice("Outbid & swap at the Auction Hall", "Take the Firmament Seal by broker guile", false),
                mk_choice("Rally the Sect Council", "Take the Firmament Seal by blade & vote", false),
            ],
        ),
        SagaAct::Act4SkyScarSanctum => queue_event(
            sim.world_mut(),
            WorldEventKind::MainSaga,
            "saga_act4_sanctum",
            "MAIN SAGA · ACT IV",
            "Sky-Scar Sanctum",
            format!(
                "At the edge of the cloud-tear, {rival} stands flanked by crackling seal-chains. Either cross blades right here or endure the decree backlash inside your own sea of heart."
            ),
            vec![
                mk_choice("Draw steel against the Censor", "Spawn Saga Rival duel here", true),
                mk_choice("Endure the Heart-Demon Decree", "Pass willpower trial (-15 Heart Demon)", false),
            ],
        ),
        SagaAct::Act5NineGateReckoning => queue_event(
            sim.world_mut(),
            WorldEventKind::MainSaga,
            "saga_act5_finale",
            "MAIN SAGA · ACT V",
            "Nine-Gate Reckoning",
            "The Firmament Seal hovers bright and cracked between your palms. One choice settles the sky for the next thousand years.",
            vec![
                mk_choice("Mend the Firmament", "Title: Arbiter of the Mended Firmament", true),
                mk_choice("Reforge the Mortal Throne", "Title: Sovereign of the Mortal Sky", false),
                mk_choice("Shatter the Decrees", "Title: Unbound Breaker of Decrees", false),
            ],
        ),
        SagaAct::EpilogueComplete => false,
    };
    if queued {
        upsert_saga_quest(sim.world_mut());
        Ok(format!("{} opens.", ms.act.label()))
    } else {
        Err("Unable to queue Main Saga beat right now.".to_string())
    }
}

/// Record visiting a site: spawns site-assigned signature companions and advances Act II lintels.
pub fn on_enter_site(sim: &mut Simulation, site_id: u16) {
    init_main_saga_state(sim.world_mut());
    spawn_signature_companions_for_site(sim, site_id);
    if record_saga_lintel_progress(sim.world_mut(), site_id) {
        let count = sim.world().resource::<MainSagaState>().lintels_visited.len();
        if count >= 3 && sim.world().resource::<WackyMiniState>().pending_event.is_none() {
            let _ = trigger_saga_beat(sim);
        }
    }
}

/// Record reading a lore stele or conquering a realm floor toward Act II's 3 Broken Lintels.
pub fn on_lore_read(world: &mut World, site_id: u16) {
    init_main_saga_state(world);
    let _ = record_saga_lintel_progress(world, site_id);
}

/// Mark a lintel site (or next unvisited lintel) discovered during Act II. Returns true when newly counted.
pub fn record_saga_lintel_progress(world: &mut World, site_id: u16) -> bool {
    if world.get_resource::<MainSagaState>().is_none() {
        return false;
    }
    let (newly_added, count) = {
        let mut ms = world.resource_mut::<MainSagaState>();
        if ms.act != SagaAct::Act2ThreeBrokenLintels || ms.lintels_visited.len() >= 3 {
            return false;
        }
        let target = if ms.lintel_sites.contains(&site_id) && !ms.lintels_visited.contains(&site_id) {
            Some(site_id)
        } else {
            ms.lintel_sites
                .iter()
                .copied()
                .find(|s| !ms.lintels_visited.contains(s))
        };
        let Some(t) = target else {
            return false;
        };
        let added = ms.lintels_visited.insert(t);
        let cnt = ms.lintels_visited.len();
        ms.latest_beat = format!("Broken Lintel resonance recorded ({cnt}/3).");
        (added, cnt)
    };
    if newly_added {
        upsert_saga_quest(world);
        push_log(
            world,
            format!("[Main Saga] A Broken Lintel wakes with ancient qi ({count}/3)."),
        );
    }
    newly_added
}

/// Advance Act IV -> Act V when the spawned Saga Rival is slain.
pub fn on_entity_death(world: &mut World, victim: Entity) {
    let Some(vsid) = world.get::<StableId>(victim).map(|s| s.0) else {
        return;
    };
    let is_rival = world
        .get_resource::<MainSagaState>()
        .is_some_and(|ms| ms.act == SagaAct::Act4SkyScarSanctum && ms.rival_entity_sid == Some(vsid));
    if !is_rival {
        return;
    }
    let rname = {
        let mut ms = world.resource_mut::<MainSagaState>();
        ms.rival_defeated = true;
        ms.act = SagaAct::Act5NineGateReckoning;
        ms.latest_beat = format!(
            "{} has fallen at the Sky-Scar. The Nine-Gate Reckoning awaits.",
            ms.rival_name
        );
        ms.rival_name.clone()
    };
    upsert_saga_quest(world);
    push_log(
        world,
        format!("[Main Saga] {rname} falls! Act V (Nine-Gate Reckoning) is ready."),
    );
}

fn spawn_saga_rival_duel(sim: &mut Simulation) -> Result<String, String> {
    let (rname, rfac, r_nid) = {
        let ms = sim.world().resource::<MainSagaState>();
        (ms.rival_name.clone(), ms.rival_faction.clone(), ms.rival_nemesis_id)
    };
    let pos = find_free_spawn_near_player(sim.world());
    let cid = if sim.content().creatures.contains_key("sect_elder") {
        "sect_elder"
    } else {
        "bandit_chief"
    };
    let ent = sim
        .spawn_creature(cid, pos, false)
        .map_err(|e| format!("Failed to summon rival: {e}"))?;
    let sid = sim.world().get::<StableId>(ent).map(|s| s.0);
    {
        let mut em = sim.world_mut().entity_mut(ent);
        em.remove::<NeutralAi>();
        em.insert(HostileAi);
        em.insert(DisplayName(rname.clone()));
        em.insert(ProperName);
        em.insert(Faction(rfac));
        em.insert(TacticalState::default());
        if let Some(nid) = r_nid {
            em.insert(NemesisMark(nid));
        }
    }
    if let Some(mut hp) = sim.world_mut().get_mut::<Health>(ent) {
        hp.max = hp.max.max(90) + 40;
        hp.current = hp.max;
    }
    let mut ms = sim.world_mut().resource_mut::<MainSagaState>();
    ms.rival_entity_sid = sid;
    ms.latest_beat = format!("{rname} descends into the arena for the decisive duel.");
    Ok(format!("{rname} steps through the cloud-tear! Defeat them to enter Act V."))
}

/// Resolve a `WorldEventKind::MainSaga` choice.
pub fn resolve_saga_world_event(sim: &mut Simulation, choice_idx: u8) -> Result<String, String> {
    let ev_key = sim
        .world_mut()
        .resource_mut::<MainSagaState>()
        .active_event_kind
        .clone();
    sim.world_mut()
        .resource_mut::<MainSagaState>()
        .active_event_kind
        .clear();

    let msg = match ev_key.as_str() {
        "saga_act1" => {
            let stance = match choice_idx {
                0 => SagaStance::OrthodoxRestoration,
                1 => SagaStance::SovereignDefiance,
                _ => SagaStance::RootlessUnbinding,
            };
            let (rname, rfac, lintels) = {
                let mut ms = sim.world_mut().resource_mut::<MainSagaState>();
                ms.stance = stance;
                ms.act = SagaAct::Act2ThreeBrokenLintels;
                ms.latest_beat = format!(
                    "Declared {} stance. Three Broken Lintels marked on the Atlas.",
                    stance.label()
                );
                (ms.rival_name.clone(), ms.rival_faction.clone(), ms.lintel_sites.clone())
            };
            let nid = mint_social_nemesis(
                sim.world_mut(),
                &rname,
                "sect_elder",
                &rfac,
                45,
                "Opposing stance in The Sundered Firmament",
            );
            sim.world_mut().resource_mut::<MainSagaState>().rival_nemesis_id = nid;
            pin_sites_on_atlas(sim.world_mut(), &lintels);
            upsert_saga_quest(sim.world_mut());
            format!(
                "[Act I Complete] You chose {}. {} takes notice and 3 Broken Lintels are pinned on your Atlas.",
                stance.label(),
                rname
            )
        }
        "saga_act2_climax" => {
            if let Some(p) = sim.player() {
                crate::skills::add_dao_points_for_skill(sim.world_mut(), p, "sword", 15);
            }
            {
                let mut ms = sim.world_mut().resource_mut::<MainSagaState>();
                ms.act = SagaAct::Act3CourtMarketShadow;
                ms.latest_beat =
                    "Decoded the Three Lintels (+15 Dao). Proceed to Court, Market, or Sect Council."
                        .to_string();
            }
            upsert_saga_quest(sim.world_mut());
            "[Act II Complete] The three lintels align (+15 Dao insight). Act III begins!".to_string()
        }
        "saga_act3_seal" => {
            let route = match choice_idx {
                0 => "Jade Palace decree",
                1 => "Velvet Auction Hall switch",
                _ => "Sect Council charter",
            };
            if let Some(p) = sim.player() {
                let _ = give_item(sim.world_mut(), p, "mid_spirit_stone");
                if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(p) {
                    w.receive_copper_value(120);
                }
            }
            {
                let mut ms = sim.world_mut().resource_mut::<MainSagaState>();
                ms.seal_acquired = true;
                ms.act = SagaAct::Act4SkyScarSanctum;
                ms.latest_beat = format!(
                    "Claimed the Firmament Seal via {route}. Ready for Sky-Scar Sanctum."
                );
            }
            upsert_saga_quest(sim.world_mut());
            format!(
                "[Act III Complete] Firmament Seal recovered via {route} (+120c, +1 Mid Spirit Stone). Act IV begins!"
            )
        }
        "saga_act4_sanctum" => {
            if choice_idx == 0 {
                spawn_saga_rival_duel(sim)?
            } else {
                if let Some(p) = sim.player()
                    && let Some(mut cult) = sim.world_mut().get_mut::<Cultivation>(p)
                {
                    cult.heart_demon = cult.heart_demon.saturating_sub(15);
                }
                {
                    let mut ms = sim.world_mut().resource_mut::<MainSagaState>();
                    ms.rival_defeated = true;
                    ms.act = SagaAct::Act5NineGateReckoning;
                    ms.latest_beat =
                        "Outlasted the Heart-Demon Decree (-15 Heart Demon). Ready for Act V."
                            .to_string();
                }
                upsert_saga_quest(sim.world_mut());
                "[Act IV Complete] You outlasted the decree inside your mind-sea (-15 Heart Demon). Act V awaits!"
                    .to_string()
            }
        }
        "saga_act5_finale" => {
            let (title, summary, stance) = match choice_idx {
                0 => (
                    "Arbiter of the Mended Firmament",
                    "You resealed the sky-crack and restored the old pact between sects and heavens.",
                    SagaStance::OrthodoxRestoration,
                ),
                1 => (
                    "Sovereign of the Mortal Sky",
                    "You reforged the broken seal into a mortal banner, answering to no upper decree.",
                    SagaStance::SovereignDefiance,
                ),
                _ => (
                    "Unbound Breaker of Decrees",
                    "You tore away the rusted sky-chains and let every cultivator walk without a leash.",
                    SagaStance::RootlessUnbinding,
                ),
            };
            if let Some(p) = sim.player() {
                let mut et = sim
                    .world()
                    .get::<EarnedTitles>(p)
                    .cloned()
                    .unwrap_or_default();
                et.upsert_official("sundered_firmament_ending", title, "The Sundered Firmament");
                et.active_official = Some("sundered_firmament_ending".to_string());
                sim.world_mut().entity_mut(p).insert(et);
                if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(p) {
                    w.receive_copper_value(250);
                }
                for _ in 0..3 {
                    let _ = give_item(sim.world_mut(), p, "mid_spirit_stone");
                }
                let pname = sim
                    .world()
                    .get::<DisplayName>(p)
                    .map_or_else(|| "Wayfarer".to_string(), |d| d.0.clone());
                let pfac = sim
                    .world()
                    .get::<Faction>(p)
                    .map_or_else(|| "jianghu".to_string(), |f| f.0.clone());
                if let Some(mut tj) = sim.world_mut().get_resource_mut::<TianjiState>() {
                    tj.street_fame += 40;
                    tj.player_epithet = Some(title.to_string());
                    tj.entries.push(RankEntry {
                        rank: 1,
                        board: RankingBoard::HeavenRoll,
                        name: pname,
                        title_or_relic: title.to_string(),
                        faction: pfac,
                        realm_or_grade: "Saga Victor".to_string(),
                        power_score: 1200,
                        revealed: true,
                        is_player: true,
                        eliminated: false,
                    });
                }
            }
            {
                let mut ms = sim.world_mut().resource_mut::<MainSagaState>();
                ms.stance = stance;
                ms.act = SagaAct::EpilogueComplete;
                ms.ending_title = Some(title.to_string());
                ms.ending_summary = Some(summary.to_string());
                ms.latest_beat = format!("Ending reached: {title}.");
            }
            upsert_saga_quest(sim.world_mut());
            format!("[MAIN SAGA COMPLETE] {title}: {summary} (+250c, +3 Mid Spirit Stones, Tianji recorded)")
        }
        _ => "The sky-wind passes quietly.".to_string(),
    };
    push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}

/// Trigger one-time reactive banter from recruited Signature Companions at major setpieces.
pub fn trigger_companion_setpiece_banter(world: &mut World, setpiece: &str) -> Vec<String> {
    if world.get_resource::<MainSagaState>().is_none() {
        return Vec::new();
    }
    let day = world
        .get_resource::<GameTime>()
        .map_or(1, |t| (t.ticks / TICKS_PER_DAY) as u32 + 1);
    let mut lines = Vec::new();
    let mut ms = world.resource_mut::<MainSagaState>();
    for cs in ms.companions.values_mut() {
        if !cs.recruited || cs.banter_seen.contains(setpiece) {
            continue;
        }
        let line = match (cs.id, setpiece) {
            (SignatureCompanionId::ShenQinghe, "auction_hall") => {
                "Shen Qinghe: \"Careful around velvet hammers. Swords are cheaper than what gets sold in here.\""
            }
            (SignatureCompanionId::ShenQinghe, "jade_palace") => {
                "Shen Qinghe: \"So many gilded pillars. Still smells like court fear.\""
            }
            (SignatureCompanionId::ShenQinghe, "diyu") => {
                "Shen Qinghe: \"Stay behind my blade. Ghosts forget manners faster than bandits.\""
            }
            (SignatureCompanionId::ShenQinghe, "secret_realm") => {
                "Shen Qinghe: \"Old sword-marks on the doorway. This ruin saw a duel before we were born.\""
            }
            (SignatureCompanionId::BaiTiesheng, "auction_hall") => {
                "Bai Tiesheng: \"Watch the second bidder's thumb. He flinches when he's bluffing above forty silver.\""
            }
            (SignatureCompanionId::BaiTiesheng, "jade_palace") => {
                "Bai Tiesheng: \"Keep your sleeves tucked. Every eunuch in this hall weighs pockets by glance.\""
            }
            (SignatureCompanionId::BaiTiesheng, "diyu") => {
                "Bai Tiesheng: \"Even the underworld keeps ledgers. Let's hope ours balance better than theirs.\""
            }
            (SignatureCompanionId::BaiTiesheng, "secret_realm") => {
                "Bai Tiesheng: \"Half the traps in these vaults are tax-audits made of bronze.\""
            }
            (SignatureCompanionId::SuMiaoyin, "auction_hall") => {
                "Su Miaoyin: \"If an herb jar glows violet, leave it to the fools who like coughing smoke.\""
            }
            (SignatureCompanionId::SuMiaoyin, "jade_palace") => {
                "Su Miaoyin: \"All this incense and still not a single decent furnace draft.\""
            }
            (SignatureCompanionId::SuMiaoyin, "diyu") => {
                "Su Miaoyin: \"Pure yin mist! Don't breathe deep unless you want free frostbite inside your lungs.\""
            }
            (SignatureCompanionId::SuMiaoyin, "secret_realm") => {
                "Su Miaoyin: \"Ooh, stale pill-smoke! Somebody tried something wonderfully illegal down here.\""
            }
            (SignatureCompanionId::MasterWuchen, "auction_hall") => {
                "Master Wuchen: \"Gold shouts loudly so buyers forget how briefly they hold it.\""
            }
            (SignatureCompanionId::MasterWuchen, "jade_palace") => {
                "Master Wuchen: \"A tall throne casts a long shadow across the feet of those who climb it.\""
            }
            (SignatureCompanionId::MasterWuchen, "diyu") => {
                "Master Wuchen: \"Bow without trembling. Even the judges respect a quiet heart.\""
            }
            (SignatureCompanionId::MasterWuchen, "secret_realm") => {
                "Master Wuchen: \"Tread lightly. Old pride still clings to these stone lintels.\""
            }
            _ => continue,
        };
        cs.banter_seen.insert(setpiece.to_string());
        lines.push(format!("[Day {day}] {line}"));
    }
    for l in &lines {
        push_log(world, l.clone());
    }
    lines
}

fn companion_stage_3_unlocked(world: &World, cid: SignatureCompanionId) -> bool {
    world
        .get_resource::<MainSagaState>()
        .and_then(|ms| ms.companions.get(&cid))
        .is_some_and(|c| c.recruited && c.arc_stage >= 3)
}

/// Stage-3 passive (`ShenQinghe`): `+12%` sword damage for the player.
pub fn signature_companion_sword_dmg_pct(world: &World, actor: Entity) -> i32 {
    if world.get::<DirectPlayerControl>(actor).is_some()
        && companion_stage_3_unlocked(world, SignatureCompanionId::ShenQinghe)
    {
        12
    } else {
        0
    }
}

/// Stage-3 passive (`SuMiaoyin`): `+12` cauldron harmony bonus for alchemy.
pub fn signature_companion_cauldron_harmony_bonus(world: &World) -> i32 {
    if companion_stage_3_unlocked(world, SignatureCompanionId::SuMiaoyin) {
        12
    } else {
        0
    }
}

/// Stage-3 passive (`MasterWuchen`): `+10%` breakthrough chance for the player.
pub fn signature_companion_breakthrough_bonus(world: &World, actor: Entity) -> i32 {
    if world.get::<DirectPlayerControl>(actor).is_some()
        && companion_stage_3_unlocked(world, SignatureCompanionId::MasterWuchen)
    {
        10
    } else {
        0
    }
}

/// Stage-3 passive (`MasterWuchen`): `-3` Heart Demon relief on meditation cycles.
pub fn signature_companion_meditate_heart_demon_relief(world: &World, actor: Entity) -> u32 {
    if world.get::<DirectPlayerControl>(actor).is_some()
        && companion_stage_3_unlocked(world, SignatureCompanionId::MasterWuchen)
    {
        3
    } else {
        0
    }
}

/// Stage-3 passive (`BaiTiesheng`): `25%` crime heat reduction.
pub fn signature_companion_heat_reduction_pct(world: &World) -> u64 {
    if companion_stage_3_unlocked(world, SignatureCompanionId::BaiTiesheng) {
        25
    } else {
        0
    }
}

/// Compact summary lines for the `QuestLog` modal header.
pub fn saga_summary_lines(world: &World) -> Vec<String> {
    let Some(ms) = world.get_resource::<MainSagaState>() else {
        return Vec::new();
    };
    let mut lines = vec![
        format!(
            "Main Saga: The Sundered Firmament | {} (Act {}/5)",
            ms.act.label(),
            ms.act.step_number()
        ),
        format!(
            "  Stance: {} | Rival: {} | Lintels: {}/3",
            ms.stance.label(),
            ms.rival_name,
            ms.lintels_visited.len().min(3)
        ),
        format!("  Latest: {}", ms.latest_beat),
    ];
    let active_comps: Vec<String> = ms
        .companions
        .values()
        .filter(|c| c.recruited)
        .map(|c| format!("{} ({}/3)", c.id.name(), c.arc_stage.min(3)))
        .collect();
    if !active_comps.is_empty() {
        lines.push(format!("  Signature Companions: {}", active_comps.join(" | ")));
    }
    lines
}

/// Check if the player's Nemesis board already tracks the Saga Rival (for UI/test inspection).
pub fn has_saga_rival_on_nemesis_board(world: &World) -> bool {
    let Some(ms) = world.get_resource::<MainSagaState>() else {
        return false;
    };
    let Some(nid) = ms.rival_nemesis_id else {
        return false;
    };
    world
        .get_resource::<NemesisBoard>()
        .is_some_and(|nb| nb.get(nid).is_some())
}

impl Simulation {
    pub fn main_saga(&self) -> &MainSagaState {
        self.world().resource::<MainSagaState>()
    }

    pub fn trigger_saga_beat(&mut self) -> Result<String, String> {
        trigger_saga_beat(self)
    }

    pub fn recruit_signature_companion(&mut self, cid: SignatureCompanionId) -> Result<String, String> {
        recruit_signature_companion(self, cid)
    }

    pub fn trigger_companion_arc_beat(&mut self, cid: SignatureCompanionId) -> Result<String, String> {
        trigger_companion_arc_beat(self, cid)
    }

    pub fn spawn_signature_companions_for_site(&mut self, site_id: u16) -> Vec<SignatureCompanionId> {
        spawn_signature_companions_for_site(self, site_id)
    }
}
