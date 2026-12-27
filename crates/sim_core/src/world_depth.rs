//! Phase 19 (v0.5.30): Living Depth & World Cohesion Engine.
//!
//! Unifies five interconnected systems with strict determinism (isolated `SimRng` streams,
//! ordered `BTreeMap`s, `#[serde(default)]` save compatibility, zero em-dashes):
//! 1. Seasonal & Regional Weather (rain wetting outdoor tiles, thunderstorm lightning boost,
//!    sandstorm FOV penalty, monsoon sailing speeds, seasonal Secret Realm rumors).
//! 2. Active Life Skills: Lucid Dream-Cultivation (`DreamFocus`) & Playable Guqin Scores (`GuqinScore`).
//! 3. Rideable Overworld Mounts & Familiar integration (`MountRecord`).
//! 4. Hireable *Biaoju* Mercenaries (separate from sworn Companions) & Highway Customs Checkpoints.
//! 5. Physical Orbiting Artifact Spirit AI, Proactive Nemesis Schemes & Active Imperial Decrees.

use crate::atlas_intel::{AtlasIntelState, AtlasRumor};
use crate::components::{
    Action, Combat, CombatStatus, Companion, Cultivation, CurrencyKind, Dead, DirectPlayerControl,
    DisplayName, Faction, Health, HostileAi, Intent, Inventory, ItemKind, Qi, StableId, Wallet,
};
use crate::grid::{GridPos, Tile};
use crate::natal_alchemy::{ArtifactSpiritAvatar, NatalAlchemyState};
use crate::nemesis::NemesisBoard;
use crate::quests::{QuestEntry, QuestLog, QuestObjectiveKind, QuestStatus, QuestStream};
use crate::rng::{SimRng, WorldSeed, streams};
use crate::scene_popups::ScenePopupQueue;
use crate::sim::Simulation;
use crate::skills::{SkillId, practice, skill_level};
use crate::social::{SocialGraph, add_reputation};
use crate::surfaces::{SurfaceKind, place_surface};
use crate::systems::{GameTime, push_log};
use crate::world_sim::WorldState;
use crate::worldgen::ClimateProvince;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Four 30-day seasons cycling over `GameTime::day()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Season {
    #[default]
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub fn from_day(day: u32) -> Self {
        match (day / 30) % 4 {
            0 => Self::Spring,
            1 => Self::Summer,
            2 => Self::Autumn,
            _ => Self::Winter,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Spring => "spring",
            Self::Summer => "summer",
            Self::Autumn => "autumn",
            Self::Winter => "winter",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Spring => "Spring",
            Self::Summer => "Summer",
            Self::Autumn => "Autumn",
            Self::Winter => "Winter",
        }
    }

    /// Monsoon tailwind multiplier for skiff sailing across ocean/sea tiles (lower = faster).
    pub fn sailing_delay_mult(self) -> f32 {
        match self {
            Self::Summer => 0.65,
            Self::Autumn => 0.72,
            Self::Spring => 0.90,
            Self::Winter => 1.25,
        }
    }

    pub fn monsoon_note(self) -> &'static str {
        match self {
            Self::Summer => "Summer monsoon tailwind (+35% skiff sailing speed).",
            Self::Autumn => "Autumn trade winds (+28% skiff sailing speed).",
            Self::Spring => "Gentle spring currents (standard sailing).",
            Self::Winter => "Winter gale headwinds (-25% skiff sailing speed).",
        }
    }
}

/// Regional weather state driving both live visual overlays and systemic mechanics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeatherKind {
    #[default]
    Clear,
    Rainstorm,
    Thunderstorm,
    Blizzard,
    Sandstorm,
    SpiritMist,
}

impl WeatherKind {
    pub fn id(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Rainstorm => "rainstorm",
            Self::Thunderstorm => "thunderstorm",
            Self::Blizzard => "blizzard",
            Self::Sandstorm => "sandstorm",
            Self::SpiritMist => "spirit_mist",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Clear => "Clear Skies",
            Self::Rainstorm => "Rainstorm",
            Self::Thunderstorm => "Thunderstorm",
            Self::Blizzard => "Blizzard",
            Self::Sandstorm => "Sandstorm",
            Self::SpiritMist => "Spirit-Tide Mist",
        }
    }

    pub fn effect_summary(self) -> &'static str {
        match self {
            Self::Clear => "Standard visibility & elements.",
            Self::Rainstorm => "Wets outdoor tiles; Water/Thunder +15%; rare fishing +18%.",
            Self::Thunderstorm => "Wets outdoor tiles; Thunder/Water +20%; tribulation charged; rare fishing +22%.",
            Self::Blizzard => "Frost/Water +15%; chill on exposed tiles.",
            Self::Sandstorm => "Outdoor vision -3 (mitigated by Divine Sense >= 4).",
            Self::SpiritMist => "Meditation Qi gain +20%; misty silhouettes.",
        }
    }

    /// Outdoor vision penalty mitigated by Divine Sense (`realm_sense + soul_sense >= 4`).
    pub fn fov_penalty(self) -> i32 {
        match self {
            Self::Sandstorm => 3,
            Self::Blizzard => 2,
            Self::Rainstorm | Self::Thunderstorm | Self::SpiritMist => 1,
            Self::Clear => 0,
        }
    }

    /// Elemental damage percentage bonus (`0`, `15`, or `20`).
    pub fn combat_element_bonus_pct(self, elem: &str) -> i32 {
        let e = elem.to_ascii_lowercase();
        match self {
            Self::Rainstorm if e.contains("water") || e.contains("thunder") || e.contains("lightning") => 15,
            Self::Thunderstorm if e.contains("thunder") || e.contains("lightning") => 20,
            Self::Thunderstorm if e.contains("water") => 15,
            Self::Blizzard if e.contains("ice") || e.contains("frost") || e.contains("water") => 15,
            _ => 0,
        }
    }

    pub fn rare_fishing_bonus(self) -> i32 {
        match self {
            Self::Thunderstorm => 22,
            Self::Rainstorm => 18,
            Self::SpiritMist => 12,
            _ => 0,
        }
    }
}

/// Active dynasty-wide Imperial Decree altering shop prices and road patrols.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImperialDecree {
    #[default]
    None,
    WarTaxHike,
    DemonicPurge,
    SectConscription,
    ImperialAmnesty,
}

impl ImperialDecree {
    pub fn id(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::WarTaxHike => "war_tax_hike",
            Self::DemonicPurge => "demonic_purge",
            Self::SectConscription => "sect_conscription",
            Self::ImperialAmnesty => "imperial_amnesty",
        }
    }

    pub fn from_id(s: &str) -> Self {
        match s {
            "war_tax_hike" => Self::WarTaxHike,
            "demonic_purge" => Self::DemonicPurge,
            "sect_conscription" => Self::SectConscription,
            "imperial_amnesty" => Self::ImperialAmnesty,
            _ => Self::None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Peaceful Edict",
            Self::WarTaxHike => "War-Tax Levy (+18% prices)",
            Self::DemonicPurge => "Demonic Purge Mandate",
            Self::SectConscription => "Sect Levies Decree (+10% prices)",
            Self::ImperialAmnesty => "Grand Amnesty (-10% prices)",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::None => "Standard imperial commerce and road patrols.",
            Self::WarTaxHike => "All merchant buy prices rise +18% to fund border armies.",
            Self::DemonicPurge => "Checkpoints strictly flag negative karma; imperial patrols doubled.",
            Self::SectConscription => "Spirit wares cost +10%; sect bounties grant bonus merit.",
            Self::ImperialAmnesty => "Merchants discount -10% and minor town bounties soften.",
        }
    }

    pub fn price_delta_pct(self) -> i32 {
        match self {
            Self::WarTaxHike => 18,
            Self::SectConscription => 10,
            Self::ImperialAmnesty => -10,
            _ => 0,
        }
    }

    pub fn patrol_mult(self) -> i32 {
        match self {
            Self::DemonicPurge => 2,
            _ => 1,
        }
    }
}

/// Three playable Dream-Cultivation paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DreamFocus {
    PastLifeEcho,
    HeartDemonPurge,
    PropheticVision,
}

impl DreamFocus {
    pub fn from_id(s: &str) -> Self {
        match s {
            "heart_demon_purge" | "purge" => Self::HeartDemonPurge,
            "prophetic_vision" | "vision" => Self::PropheticVision,
            _ => Self::PastLifeEcho,
        }
    }
}

/// Three playable Guqin sonic arts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuqinScore {
    AmbushFromTenSides,
    HighMountainsFlowingWater,
    SoulCalmingLullaby,
}

impl GuqinScore {
    pub fn from_id(s: &str) -> Self {
        match s {
            "high_mountains" | "mountains" => Self::HighMountainsFlowingWater,
            "soul_lullaby" | "lullaby" => Self::SoulCalmingLullaby,
            _ => Self::AmbushFromTenSides,
        }
    }

    pub fn qi_cost(self) -> i32 {
        match self {
            Self::AmbushFromTenSides => 8,
            Self::HighMountainsFlowingWater => 6,
            Self::SoulCalmingLullaby => 5,
        }
    }
}

/// Rideable Overworld mount unlocked via taming or familiar evolution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MountRecord {
    pub id: String,
    pub creature_id: String,
    pub name: String,
    #[serde(default)]
    pub flying: bool,
    /// Step delay percentage (e.g. `62` = `0.62x` step delay, faster travel).
    #[serde(default = "default_speed_pct")]
    pub speed_mult_pct: u16,
    #[serde(default = "default_tier")]
    pub tier: u8,
}

fn default_speed_pct() -> u16 {
    72
}

fn default_tier() -> u8 {
    1
}

/// Daily-coin hired *Biaoju* mercenary escort (independent of sworn Companions).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiredMercenary {
    pub sid: u64,
    pub name: String,
    pub tier: u8,
    pub daily_copper: u64,
    pub hired_day: u32,
}

/// Highway bridge customs checkpoint prompt triggered on provincial border crossing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingCheckpoint {
    pub province: String,
    pub reason: String,
    pub bribe_copper: u64,
    pub fine_copper: u64,
    pub karma_flagged: bool,
    pub bounty_flagged: bool,
    pub contraband_flagged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckpointChoice {
    PassInspection,
    PayBribe,
    FlashRank,
    BreakThrough,
}

impl CheckpointChoice {
    pub fn from_id(s: &str) -> Self {
        match s {
            "bribe" | "pay_bribe" => Self::PayBribe,
            "rank" | "flash_rank" => Self::FlashRank,
            "break" | "break_through" => Self::BreakThrough,
            _ => Self::PassInspection,
        }
    }
}

/// Persistent Phase 19 Living Depth & World Cohesion state.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldDepthState {
    pub province_weather: BTreeMap<String, WeatherKind>,
    pub last_weather_day: u32,
    pub last_dream_day: u32,
    pub last_dream_summary: String,
    pub active_decree: ImperialDecree,
    pub decree_until_day: u32,
    pub in_throne_hall: bool,
    pub mounts: Vec<MountRecord>,
    pub active_mount_id: Option<String>,
    pub mercenaries: Vec<HiredMercenary>,
    pub pending_checkpoint: Option<PendingCheckpoint>,
    pub nemesis_scheme_alerts: Vec<String>,
    pub last_scheme_day: u32,
    pub avatar_tick_counter: u32,
    pub weather_override: Option<WeatherKind>,
    pub weather_override_until_day: u32,
    #[serde(default)]
    pub translated_beasts_day: BTreeMap<u64, u32>,
}

/// Returns the deterministic 30-day season for `day`.
pub fn season_for_day(day: u32) -> Season {
    Season::from_day(day)
}

/// Active weather affecting the player's current province (or `weather_override` in sandbox/demo).
pub fn active_weather_for_player(world: &World) -> WeatherKind {
    let Some(wd) = world.get_resource::<WorldDepthState>() else {
        return WeatherKind::Clear;
    };
    if let Some(ov) = wd.weather_override {
        return ov;
    }
    let key = current_province_key(world);
    wd.province_weather.get(&key).copied().unwrap_or(WeatherKind::Clear)
}

/// Province identifier for the player's Overworld coordinate.
pub fn current_province_key(world: &World) -> String {
    let Some(ws) = world.get_resource::<WorldState>() else {
        return "central_jade_plains".to_string();
    };
    let (x, y) = ws.player_overworld_pos();
    format!("{:?}", ws.grid.province_at(x, y))
}

/// Active riding mount record if mounted.
pub fn active_mount(world: &World) -> Option<&MountRecord> {
    let wd = world.get_resource::<WorldDepthState>()?;
    let id = wd.active_mount_id.as_deref()?;
    wd.mounts.iter().find(|m| m.id == id)
}

/// Register a tamed beast or evolved familiar as a rideable Overworld mount.
pub fn register_tamed_mount(world: &mut World, creature_id: &str, name: &str) -> bool {
    let cid = creature_id.to_ascii_lowercase();
    let flying = cid.contains("crane") || cid.contains("dragon") || cid.contains("roc") || cid.contains("phoenix");
    let (speed_mult_pct, tier) = if flying {
        (56, 3)
    } else if cid.contains("qilin") || cid.contains("lion") || cid.contains("tiger") {
        (60, 3)
    } else if cid.contains("deer") || cid.contains("horse") || cid.contains("wolf") {
        (66, 2)
    } else {
        (74, 1)
    };
    let mut wd = world.resource_mut::<WorldDepthState>();
    let mid = format!("mount_{cid}");
    if wd.mounts.iter().any(|m| m.id == mid) {
        return false;
    }
    wd.mounts.push(MountRecord {
        id: mid,
        creature_id: creature_id.to_string(),
        name: name.to_string(),
        flying,
        speed_mult_pct,
        tier,
    });
    true
}

/// Deterministic single-province weather forecast used by both daily rolls and weather bets.
pub fn forecast_province_weather(seed: u64, province: ClimateProvince, day: u32) -> WeatherKind {
    let season = Season::from_day(day);
    let mut rng = SimRng::derive(
        seed ^ (day as u64 * 0x9E37_79B9) ^ ((province as u64 + 1) * 0x517C_C1B7),
        streams::WORLD_SIM + 911,
    );
    let r = rng.range_inclusive(1, 100);
    match province {
        ClimateProvince::NorthernFrozenPeaks => {
            if season == Season::Winter || r <= 40 {
                WeatherKind::Blizzard
            } else if r <= 60 {
                WeatherKind::SpiritMist
            } else {
                WeatherKind::Clear
            }
        }
        ClimateProvince::WesternSaltDesert => {
            if r <= 35 {
                WeatherKind::Sandstorm
            } else if r <= 45 {
                WeatherKind::Thunderstorm
            } else {
                WeatherKind::Clear
            }
        }
        ClimateProvince::EasternDragonSea | ClimateProvince::SouthernMiasmaRainforest => {
            if season == Season::Summer && r <= 32 {
                WeatherKind::Thunderstorm
            } else if r <= 58 {
                WeatherKind::Rainstorm
            } else if r <= 75 {
                WeatherKind::SpiritMist
            } else {
                WeatherKind::Clear
            }
        }
        _ => {
            if r <= 20 {
                WeatherKind::Rainstorm
            } else if r <= 32 {
                WeatherKind::Thunderstorm
            } else if r <= 46 {
                WeatherKind::SpiritMist
            } else {
                WeatherKind::Clear
            }
        }
    }
}

/// Deterministic 7-day-ahead weather forecast for the player's current province.
pub fn next_week_weather_forecast(world: &World) -> (u32, WeatherKind) {
    let seed = world.get_resource::<WorldSeed>().map_or(7, |s| s.0);
    let day = world.get_resource::<GameTime>().map_or(0, |t| t.day() as u32);
    let target_day = day.saturating_add(7);
    let prov = world
        .get_resource::<WorldState>()
        .map_or(ClimateProvince::CentralJadePlains, |ws| {
            let (x, y) = ws.player_overworld_pos();
            ws.grid.province_at(x, y)
        });
    (target_day, forecast_province_weather(seed, prov, target_day))
}

/// Deterministic daily weather roll + seasonal rumor hints + Nemesis schemes + merc upkeep.
pub fn tick_world_depth_day(world: &mut World, day: u32) {
    let seed = world.get_resource::<WorldSeed>().map_or(7, |s| s.0);
    let season = Season::from_day(day);
    let mut weather_changed = false;

    if let Some(wd) = world.get_resource::<WorldDepthState>()
        && wd.last_weather_day < day
    {
        weather_changed = true;
    }

    if weather_changed {
        let mut map = BTreeMap::new();
        for p in ClimateProvince::ALL {
            map.insert(format!("{p:?}"), forecast_province_weather(seed, p, day));
        }
        let cur_key = current_province_key(world);
        let cur_w = map.get(&cur_key).copied().unwrap_or(WeatherKind::Clear);
        {
            let mut wd = world.resource_mut::<WorldDepthState>();
            wd.province_weather = map;
            wd.last_weather_day = day;
            if wd.active_decree != ImperialDecree::None && day >= wd.decree_until_day {
                wd.active_decree = ImperialDecree::None;
            }
        }
        if matches!(cur_w, WeatherKind::Rainstorm | WeatherKind::Thunderstorm) {
            wet_random_outdoor_tiles(world, seed ^ day as u64);
        }
        // Seasonal Secret Realm rumor pin onto AtlasIntelState
        if (season == Season::Spring && cur_w == WeatherKind::Rainstorm)
            || (season == Season::Winter && cur_w == WeatherKind::Blizzard)
        {
            let (wx, wy) = world
                .get_resource::<WorldState>()
                .map_or((20, 20), |ws| ws.player_overworld_pos());
            let (label, rx, ry) = if season == Season::Spring {
                ("Lotus Bloom Mirage (Spring Rain)", wx + 3, wy + 2)
            } else {
                ("Frost-Abyss Gate (Winter Blizzard)", wx.saturating_sub(3), wy + 2)
            };
            if let Some(mut intel) = world.get_resource_mut::<AtlasIntelState>() {
                let exists = intel.rumors.iter().any(|r| r.title == label);
                if !exists {
                    let rid = intel.next_rumor_id.max(1);
                    intel.next_rumor_id = rid + 1;
                    intel.rumors.push(AtlasRumor {
                        id: rid,
                        subject_key: format!("weather_omen:{day}"),
                        kind: "calamity".to_string(),
                        title: label.to_string(),
                        source: "Weather Omen".to_string(),
                        quote: "Seasonal weather unveiled a fleeting secret realm.".to_string(),
                        heard_day: day,
                        center_x: rx,
                        center_y: ry,
                        base_radius: 2,
                        pinpointed: false,
                    });
                }
            }
        }
    }

    // Clear expired artificial weather overrides (e.g. 3-day Rainstorm Miracle / Extinction Thunder).
    {
        let mut wd = world.resource_mut::<WorldDepthState>();
        if wd.weather_override.is_some()
            && wd.weather_override_until_day > 0
            && day > wd.weather_override_until_day
        {
            wd.weather_override = None;
            wd.weather_override_until_day = 0;
        }
    }

    // Rotate active Imperial Decree every 20 days if none is locked active.
    if day > 0 && day.is_multiple_of(20) {
        let mut wd = world.resource_mut::<WorldDepthState>();
        if wd.active_decree == ImperialDecree::None {
            let next = match (day / 20) % 4 {
                0 => ImperialDecree::ImperialAmnesty,
                1 => ImperialDecree::WarTaxHike,
                2 => ImperialDecree::DemonicPurge,
                _ => ImperialDecree::SectConscription,
            };
            wd.active_decree = next;
            wd.decree_until_day = day + 18;
            let msg = format!("[Imperial Decree] {}", next.label());
            push_log(world, msg);
        }
    }

    // Daily mercenary upkeep.
    tick_mercenary_upkeep(world, day);

    // Phase 20B: Daily shrine incense income for Plant Spirit shrine-keepers.
    let plant_shrine_player = world
        .query_filtered::<Entity, With<DirectPlayerControl>>()
        .iter(world)
        .next();
    if let Some(pe) = plant_shrine_player
        && let Some(mut st) = world.get_mut::<crate::species::NonHumanState>(pe)
        && st.species == crate::species::PlayableSpecies::PlantSpirit
        && st.shrine_claimed
    {
        st.shrine_incense = st.shrine_incense.saturating_add(4);
    }

    // Phase 20D: Daily Demon-Seed ripening for Heart Demons (+10% per day).
    if let Some(mut ap) = world.get_resource_mut::<crate::ascension_paths::AscensionPathsState>() {
        for seed in &mut ap.xinmo.seeded_hosts {
            seed.ripeness = seed.ripeness.saturating_add(10).min(100);
        }
    }

    // Proactive Nemesis schemes (Duel Writs on Bulletin Board + assassin alerts).
    tick_nemesis_schemes(world, day);

    // Phase 25 (Part VII): Cultivation MLM daily dividends/busts, 7-day Tabloid, Weather Bets.
    crate::wacky_mini::tick_wacky_mini_day(world, day);
}

pub(crate) fn wet_random_outdoor_tiles(world: &mut World, seed: u64) {
    let is_ow = world
        .get_resource::<WorldState>()
        .is_some_and(|ws| ws.overland_active);
    if is_ow {
        return;
    }
    let Some(ppos) = world
        .query_filtered::<&GridPos, With<DirectPlayerControl>>()
        .iter(world)
        .next()
        .copied()
    else {
        return;
    };
    let mut rng = SimRng::derive(seed, streams::WORLD_SIM + 917);
    let mut to_wet = Vec::new();
    {
        let map = world.resource::<crate::grid::TileMap>();
        for _ in 0..8 {
            let dx = rng.range_inclusive(-6, 6);
            let dy = rng.range_inclusive(-4, 4);
            let p = GridPos::new(ppos.x + dx, ppos.y + dy);
            if map.in_bounds(p) && matches!(map.get(p), Tile::Floor | Tile::PavedRoad | Tile::DirtTrail) {
                to_wet.push(p);
            }
        }
    }
    for p in to_wet {
        place_surface(world, p, SurfaceKind::Water, Some(30));
    }
}

fn tick_mercenary_upkeep(world: &mut World, day: u32) {
    let mercs: Vec<HiredMercenary> = world
        .get_resource::<WorldDepthState>()
        .map_or_else(Vec::new, |wd| wd.mercenaries.clone());
    if mercs.is_empty() {
        return;
    }
    let Some(player) = world
        .query_filtered::<Entity, With<DirectPlayerControl>>()
        .iter(world)
        .next()
    else {
        return;
    };
    let mut dropped = Vec::new();
    for m in mercs {
        if m.hired_day >= day {
            continue;
        }
        let paid = world
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.spend(CurrencyKind::CopperCash, m.daily_copper as u32));
        if !paid {
            dropped.push(m.sid);
            push_log(
                world,
                format!("Unpaid escort {} sheaths their blade and departs your employ.", m.name),
            );
        }
    }
    if !dropped.is_empty() {
        let despawn: Vec<Entity> = world
            .query::<(Entity, &StableId)>()
            .iter(world)
            .filter(|(_, s)| dropped.contains(&s.0))
            .map(|(e, _)| e)
            .collect();
        for e in despawn {
            world.despawn(e);
        }
        world
            .resource_mut::<WorldDepthState>()
            .mercenaries
            .retain(|m| !dropped.contains(&m.sid));
    }
}

/// Proactive Nemesis schemes: high-grudge rivals nail Duel Writs to Bulletin Boards.
pub fn tick_nemesis_schemes(world: &mut World, day: u32) {
    let should_run = world
        .get_resource::<WorldDepthState>()
        .is_some_and(|wd| day >= wd.last_scheme_day + 5);
    if !should_run {
        return;
    }
    let candidate = world
        .get_resource::<NemesisBoard>()
        .and_then(|nb| {
            nb.ranked()
                .into_iter()
                .find(|n| n.status == crate::nemesis::NemesisStatus::Active && n.grudge >= 45)
                .map(|n| (n.id, n.name.clone(), n.grudge, n.faction.clone()))
        });
    let Some((nid, name, grudge, faction)) = candidate else {
        return;
    };
    let alert = if grudge >= 60 {
        format!("Nemesis {name} posted a Life-and-Death [DUEL WRIT] and dispatched a road assassin!")
    } else {
        format!("Nemesis {name} nailed a formal [DUEL WRIT] onto the town Bulletin Board!")
    };
    {
        let mut wd = world.resource_mut::<WorldDepthState>();
        wd.last_scheme_day = day;
        if wd.nemesis_scheme_alerts.len() >= 6 {
            wd.nemesis_scheme_alerts.remove(0);
        }
        wd.nemesis_scheme_alerts.push(alert.clone());
    }
    if let Some(mut ql) = world.get_resource_mut::<QuestLog>() {
        let title = format!("[DUEL WRIT] Answer {name}'s Challenge");
        if !ql.quests.iter().any(|q| q.title == title) {
            let qid = ql.next_id.max(1);
            ql.next_id = qid + 1;
            ql.quests.push(QuestEntry {
                id: qid,
                stream: QuestStream::TownGuildBoard,
                title,
                issuer_faction: faction.clone(),
                description: format!("Defeat Nemesis {name} in open combat to claim Fame and a clean trophy."),
                objective: QuestObjectiveKind::SlayHostiles,
                target_count: 1,
                progress: 0,
                reward_copper: 120 + (nid % 40),
                reward_stones: 0,
                reward_merit: 0,
                reward_rep: 15,
                status: QuestStatus::Active,
                target_coords: None,
                target_site_name: None,
                star_rating: 4,
                deadline_day: Some(day + 30),
                pinned_on_atlas: false,
                source_board: "Nemesis Writ".to_string(),
                biaoju_dest_site: None,
            });
        }
    }
    push_log(world, alert);
}

/// Active physical behavior for the orbiting `ArtifactSpiritAvatar` entity spawned by
/// `ProjectArtifactSpiritAvatar`: orbits the owner and fires Qi-blade beams at nearby hostiles.
pub fn tick_artifact_avatar(world: &mut World) {
    let Some((player, ppos, psid)) = world
        .query_filtered::<(Entity, &GridPos, &StableId), With<DirectPlayerControl>>()
        .iter(world)
        .next()
        .map(|(e, p, s)| (e, *p, s.0))
    else {
        return;
    };
    let avatars: Vec<(Entity, GridPos)> = world
        .query_filtered::<(Entity, &GridPos), With<ArtifactSpiritAvatar>>()
        .iter(world)
        .map(|(e, p)| (e, *p))
        .collect();
    if avatars.is_empty() {
        return;
    }
    let counter = {
        let mut wd = world.resource_mut::<WorldDepthState>();
        wd.avatar_tick_counter = wd.avatar_tick_counter.wrapping_add(1);
        wd.avatar_tick_counter
    };
    let orbit_offsets = [
        GridPos::new(1, 0),
        GridPos::new(1, -1),
        GridPos::new(0, -1),
        GridPos::new(-1, -1),
        GridPos::new(-1, 0),
        GridPos::new(-1, 1),
        GridPos::new(0, 1),
        GridPos::new(1, 1),
    ];
    let off = orbit_offsets[(counter as usize) % orbit_offsets.len()];
    let want = GridPos::new(ppos.x + off.x, ppos.y + off.y);
    let (avatar_e, mut apos) = avatars[0];
    let can_move = world.resource::<crate::grid::TileMap>().in_bounds(want)
        && world.resource::<crate::grid::TileMap>().is_walkable(want);
    if can_move && want != ppos {
        if let Some(mut g) = world.get_mut::<GridPos>(avatar_e) {
            *g = want;
        }
        apos = want;
    }
    // Find nearest visible hostile within 4 tiles and strike every other tick.
    if counter.is_multiple_of(2) {
        let _ = (player, psid);
        let tier = world
            .get_resource::<NatalAlchemyState>()
            .map_or(1, |n| n.natal.evolution_tier.max(1));
        let dmg = 4 + tier as i32 * 3;
        let target = world
            .query_filtered::<(Entity, &GridPos, &Health), (With<HostileAi>, Without<Dead>)>()
            .iter(world)
            .filter(|(_, ep, _)| ep.chebyshev(apos) <= 4)
            .min_by_key(|(_, ep, _)| ep.chebyshev(apos))
            .map(|(e, ep, _)| (e, *ep));
        if let Some((te, tpos)) = target {
            crate::systems::deal_systemic_damage(world, te, Some(player), dmg);
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(crate::scene_popups::VfxEvent::Beam {
                from_x: apos.x,
                from_y: apos.y,
                to_x: tpos.x,
                to_y: tpos.y,
                motif: "sword_crescent".to_string(),
                color_slot: 30,
            });
            pq.push_floating(tpos, format!("-{dmg} Fabao"), "crit");
        }
    }
}

impl Simulation {
    pub fn world_depth(&self) -> &WorldDepthState {
        self.world().resource::<WorldDepthState>()
    }

    pub fn active_weather(&self) -> WeatherKind {
        active_weather_for_player(self.world())
    }

    pub fn current_season(&self) -> Season {
        let day = self.world().resource::<GameTime>().day() as u32;
        Season::from_day(day)
    }

    /// Playable Dream-Cultivation action (`PastLifeEcho`, `HeartDemonPurge`, `PropheticVision`).
    pub fn enter_lucid_dream(&mut self, focus: DreamFocus) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let day = self.world().resource::<GameTime>().day() as u32;
        if self.world_depth().last_dream_day >= day && day > 0 {
            return Err("Your mind-sea has already walked the dreamscape today. Rest until tomorrow.".to_string());
        }
        let lv = skill_level(self.world(), player, SkillId::DreamCultivation);
        practice(self.world_mut(), player, SkillId::DreamCultivation, 10);
        self.world_mut().resource_mut::<GameTime>().ticks += 120;

        let msg = match focus {
            DreamFocus::PastLifeEcho => {
                let stage_req = self
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|c| self.content().realms.get(&c.realm))
                    .map_or(80, |r| r.progress_per_stage);
                let gain = ((stage_req * (8 + (lv / 10).min(12) as u32)) / 100).max(6 + (lv as u32) / 6);
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.progress = c.progress.saturating_add(gain);
                }
                format!("Lucid Dream [Past-Life Echo]: Ancient memories sharpen your Soul Dao (+{gain} progress).")
            }
            DreamFocus::HeartDemonPurge => {
                let purge = (10 + lv / 4) as u32;
                let san = (12 + lv / 5).min(255) as u8;
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.heart_demon = c.heart_demon.saturating_sub(purge);
                }
                if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                    ps.sanity = ps.sanity.saturating_add(san).min(100);
                }
                format!("Lucid Dream [Heart-Demon Purge]: Inner shadows dissolve (-{purge} Heart Demon, +{san} Sanity).")
            }
            DreamFocus::PropheticVision => {
                let (px, py) = self
                    .world()
                    .get_resource::<WorldState>()
                    .map_or((25, 20), |ws| ws.player_overworld_pos());
                let rx = px + 4;
                let ry = py.saturating_sub(3);
                if let Some(mut intel) = self.world_mut().get_resource_mut::<AtlasIntelState>() {
                    let rid = intel.next_rumor_id.max(1);
                    intel.next_rumor_id = rid + 1;
                    intel.rumors.push(AtlasRumor {
                        id: rid,
                        subject_key: format!("dream_cache:{day}"),
                        kind: "ruin".to_string(),
                        title: "Dream-Seen Hidden Cache".to_string(),
                        source: "Lucid Dream".to_string(),
                        quote: "A prophetic dream pinpointed buried spirit treasure.".to_string(),
                        heard_day: day,
                        center_x: rx,
                        center_y: ry,
                        base_radius: 1,
                        pinpointed: true,
                    });
                }
                format!("Lucid Dream [Prophetic Vision]: You wake holding crisp coordinates [{rx},{ry}] pinned on your Atlas!")
            }
        };
        {
            let mut wd = self.world_mut().resource_mut::<WorldDepthState>();
            wd.last_dream_day = day.max(1);
            wd.last_dream_summary = msg.clone();
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Playable Guqin Sonic Scores (`AmbushFromTenSides`, `HighMountainsFlowingWater`, `SoulCalmingLullaby`).
    pub fn play_guqin_score(&mut self, score: GuqinScore) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to play.")?;
        let cost = score.qi_cost();
        let qi_cur = self.world().get::<Qi>(player).map_or(0, |q| q.current);
        if qi_cur < cost {
            return Err(format!("Need {cost} Qi to project that sonic score."));
        }
        let has_guqin = self.world().get::<Inventory>(player).is_some_and(|inv| {
            inv.items
                .iter()
                .any(|&e| self.world().get::<ItemKind>(e).is_some_and(|k| k.0.contains("guqin") || k.0.contains("zither")))
        });
        if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
            q.current -= cost;
        }
        let lv = skill_level(self.world(), player, SkillId::GuqinMusic);
        practice(self.world_mut(), player, SkillId::GuqinMusic, 8);
        let mult = if has_guqin { 100 } else { 60 };
        let inst_tag = if has_guqin { "Guqin" } else { "whistled hum (60%)" };

        let msg = match score {
            GuqinScore::AmbushFromTenSides => {
                let dmg = ((8 + lv as i32 / 4) * mult) / 100;
                let hits: Vec<Entity> = self
                    .world_mut()
                    .query_filtered::<(Entity, &GridPos), (With<HostileAi>, Without<Dead>)>()
                    .iter(self.world())
                    .filter(|(_, ep)| ep.chebyshev(ppos) <= 4)
                    .map(|(e, _)| e)
                    .collect();
                for he in &hits {
                    if let Some(mut hp) = self.world_mut().get_mut::<Health>(*he) {
                        hp.current = (hp.current - dmg).max(1);
                    }
                    if let Some(mut st) = self.world_mut().get_mut::<CombatStatus>(*he) {
                        st.stunned_turns = st.stunned_turns.max(2);
                    } else {
                        self.world_mut().entity_mut(*he).insert(CombatStatus { stunned_turns: 2, rooted_turns: 0 });
                    }
                }
                let mut pq = self.world_mut().resource_mut::<ScenePopupQueue>();
                pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                    cx: ppos.x,
                    cy: ppos.y,
                    cells: vec![(ppos.x, ppos.y)],
                    motif: "void_shockwave".to_string(),
                    color_slot: 29,
                    shockwave: true,
                });
                pq.push_floating(ppos, "TEN-SIDES AMBUSH!", "callout");
                // Phase 23: Off-key performance sours buried wine, panics wildlife & demands earplug hazard pay!
                let mut off_key_note = String::new();
                if !has_guqin || lv < 5 {
                    if let Some(mut hs) = self.world_mut().get_resource_mut::<crate::furniture::HomesteadState>()
                        && let Some(jar) = hs.buried_wines.first_mut()
                        && !jar.label.contains("Vinegar")
                    {
                        jar.label = "Soured Off-Key Vinegar Jar".to_string();
                        off_key_note.push_str(" Your off-key playing sours a buried wine jar into vinegar!");
                    }
                    let has_mercs = !self.world().resource::<WorldDepthState>().mercenaries.is_empty();
                    if has_mercs {
                        let paid = self
                            .world_mut()
                            .get_mut::<Wallet>(player)
                            .is_some_and(|mut w| w.pay_copper_value(15));
                        if paid {
                            off_key_note.push_str(" Mercenaries demand 15c Earplug Hazard Pay!");
                        } else {
                            if let Some(mut wm) = self.world_mut().get_resource_mut::<crate::wacky_mini::WackyMiniState>() {
                                wm.estate_debt_copper = wm.estate_debt_copper.saturating_add(15);
                            }
                            off_key_note.push_str(" Mercenaries log 15c unpaid Earplug Hazard Pay to your estate debt!");
                        }
                    }
                }
                format!("{inst_tag}: Ambush From Ten Sides shatters the air ({dmg} sonic dmg, stunned {} foe(s))!{off_key_note}", hits.len())
            }
            GuqinScore::HighMountainsFlowingWater => {
                let san = (((14 + lv as i32 / 5) * mult) / 100).max(1) as u8;
                let hd = (((8 + lv as i32 / 6) * mult) / 100).max(1) as u32;
                if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                    ps.sanity = ps.sanity.saturating_add(san).min(100);
                }
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.heart_demon = c.heart_demon.saturating_sub(hd);
                }
                let mut pq = self.world_mut().resource_mut::<ScenePopupQueue>();
                pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                    cx: ppos.x,
                    cy: ppos.y,
                    cells: vec![(ppos.x, ppos.y)],
                    motif: "lotus_bloom".to_string(),
                    color_slot: 30,
                    shockwave: false,
                });
                pq.push_floating(ppos, "FLOWING WATER", "callout");
                if let Some(mut hs) = self.world_mut().get_resource_mut::<crate::furniture::HomesteadState>() {
                    for plot in &mut hs.herb_plots {
                        if plot.pos.chebyshev(ppos) <= 4 {
                            plot.growth = plot.growth.saturating_add(1);
                        }
                    }
                }
                if let Some(mut sc) = self.world_mut().get_resource_mut::<crate::sect_commander::SectCommanderState>() {
                    for m in sc.disciple_moods.values_mut() {
                        *m = (*m + 4).min(100);
                    }
                }
                format!("{inst_tag}: High Mountains & Flowing Water soothes all minds (+{san} Sanity, -{hd} Heart Demon, herbs flourish).")
            }
            GuqinScore::SoulCalmingLullaby => {
                let dur = (((6 + lv as u32 / 15) * mult as u32) / 100).clamp(3, 12) as u8;
                let targets: Vec<Entity> = self
                    .world_mut()
                    .query_filtered::<(Entity, &GridPos), (Without<DirectPlayerControl>, Without<Dead>, With<Health>)>()
                    .iter(self.world())
                    .filter(|(_, ep)| ep.chebyshev(ppos) <= 5)
                    .map(|(e, _)| e)
                    .collect();
                for te in &targets {
                    if let Some(mut st) = self.world_mut().get_mut::<CombatStatus>(*te) {
                        st.stunned_turns = st.stunned_turns.max(dur);
                    } else {
                        self.world_mut().entity_mut(*te).insert(CombatStatus { stunned_turns: dur, rooted_turns: 0 });
                    }
                    if let Some(mut it) = self.world_mut().get_mut::<Intent>(*te) {
                        *it = Intent(Some(Action::Wait));
                    }
                }
                let mut heist_note = String::new();
                let is_settlement = self
                    .content()
                    .biomes
                    .get(&self.world().resource::<crate::sim::ActiveBiome>().0)
                    .is_some_and(|b| b.kind == crate::content::BiomeKind::Settlement);
                let lulled_guard = targets.iter().any(|&te| {
                    self.world().get::<crate::components::LandTaxCollector>(te).is_some()
                        || self
                            .world()
                            .get::<crate::components::CreatureKind>(te)
                            .is_some_and(|k| crate::crime_justice::constable_tier_of(&k.0) > 0)
                });
                if is_settlement && (lulled_guard || targets.len() >= 2) {
                    let skey = crate::crime_justice::current_settlement_key(self.world());
                    self.world_mut()
                        .resource_mut::<crate::crime_justice::CrimeJusticeState>()
                        .ledgers
                        .entry(skey)
                        .or_default()
                        .unmasked_heat_copper += 10;
                    if targets.len() >= 2 {
                        crate::titles_epithets::award_player_epithet(self.world_mut(), "sonic_busker_menace");
                    }
                    heist_note = " [Sonic Heist: guards nod off, +10 Unlicensed Busking heat!]".to_string();
                }
                format!("{inst_tag}: Soul-Calming Lullaby lulls {} nearby soul(s) to sleep ({dur}t).{heist_note}", targets.len())
            }
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Mount or dismount a registered `MountRecord`.
    pub fn toggle_mount(&mut self, mount_id: &str) -> Result<String, String> {
        let mut wd = self.world_mut().resource_mut::<WorldDepthState>();
        if wd.active_mount_id.as_deref() == Some(mount_id) || mount_id.is_empty() {
            wd.active_mount_id = None;
            return Ok("You dismount cleanly.".to_string());
        }
        let Some(rec) = wd.mounts.iter().find(|m| m.id == mount_id).cloned() else {
            return Err("Mount not found in stable.".to_string());
        };
        wd.active_mount_id = Some(rec.id);
        let tag = if rec.flying { " [Flying over rivers & cliffs!]" } else { "" };
        let msg = format!("Mounted {} ({}% travel delay){tag}.", rec.name, rec.speed_mult_pct);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Hire a daily-coin *Biaoju* mercenary escort (independent of sworn Companions, cap 2).
    pub fn hire_biaoju_mercenary(&mut self, tier: u8) -> Result<String, String> {
        let t = tier.clamp(1, 3);
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        if self.world_depth().mercenaries.len() >= 2 {
            return Err("Your escort contract cap (2 mercenaries) is already full.".to_string());
        }
        let (daily, hire_fee, label, hp_bonus, atk_bonus) = match t {
            1 => (15u64, 30u64, "Iron-Blade Escort", 18, 3),
            2 => (35u64, 70u64, "Silver-Seal Guard", 45, 7),
            _ => (75u64, 150u64, "Heaven-Escort Captain", 95, 14),
        };
        let paid_hire = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.spend(CurrencyKind::CopperCash, hire_fee as u32));
        if !paid_hire {
            return Err(format!("Need {hire_fee}c signing fee to hire a {label}."));
        }
        let day = self.world().resource::<GameTime>().day() as u32;
        let psid = self.world().get::<StableId>(player).map_or(0, |s| s.0);
        let pfaction = self
            .world()
            .get::<Faction>(player)
            .map_or_else(|| "jianghu".to_string(), |f| f.0.clone());
        let spot = self.nearest_free_cell_except(ppos, &[]).unwrap_or(ppos);
        let e = self
            .spawn_creature("jackal_bandit", spot, false)
            .or_else(|_| self.spawn_creature("villager", spot, false))
            .map_err(|err| format!("{err}"))?;
        let sid = self.world().get::<StableId>(e).map_or(0, |s| s.0);
        let name = format!("{label} #{}", (sid % 90) + 10);
        {
            let mut em = self.world_mut().entity_mut(e);
            em.remove::<HostileAi>();
            em.insert((
                DisplayName(name.clone()),
                Faction(pfaction),
                Companion { leader: psid },
                crate::components::MercenaryTag,
            ));
            if let Some(mut h) = em.get_mut::<Health>() {
                h.max += hp_bonus;
                h.current = h.max;
            }
            if let Some(mut c) = em.get_mut::<Combat>() {
                c.damage.min += atk_bonus;
                c.damage.max += atk_bonus;
            }
        }
        self.world_mut().resource_mut::<WorldDepthState>().mercenaries.push(HiredMercenary {
            sid,
            name: name.clone(),
            tier: t,
            daily_copper: daily,
            hired_day: day,
        });
        let msg = format!("Hired {name} ({hire_fee}c signing, {daily}c/day upkeep).");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn dismiss_biaoju_mercenary(&mut self, sid: u64) -> Result<String, String> {
        let idx = self
            .world_depth()
            .mercenaries
            .iter()
            .position(|m| m.sid == sid)
            .ok_or("Mercenary not in active contract.")?;
        let m = self.world_mut().resource_mut::<WorldDepthState>().mercenaries.remove(idx);
        let ents: Vec<Entity> = self
            .world_mut()
            .query::<(Entity, &StableId)>()
            .iter(self.world())
            .filter(|(_, s)| s.0 == sid)
            .map(|(e, _)| e)
            .collect();
        for e in ents {
            self.world_mut().despawn(e);
        }
        let msg = format!("Released {} from their Biaoju escort contract.", m.name);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Resolve an active highway bridge customs checkpoint.
    pub fn resolve_checkpoint(&mut self, choice: CheckpointChoice) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let cp = self
            .world_mut()
            .resource_mut::<WorldDepthState>()
            .pending_checkpoint
            .take()
            .ok_or("No active highway checkpoint.")?;
        let msg = match choice {
            CheckpointChoice::PayBribe => {
                let ok_b = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(cp.bribe_copper));
                if !ok_b {
                    self.world_mut().resource_mut::<WorldDepthState>().pending_checkpoint = Some(cp);
                    return Err("Not enough copper for the toll bribe.".to_string());
                }
                format!("Guards pocket {}c and raise the {} barrier gate quietly.", cp.bribe_copper, cp.province)
            }
            CheckpointChoice::PassInspection => {
                if cp.karma_flagged || cp.bounty_flagged {
                    let paid = self
                        .world_mut()
                        .get_mut::<Wallet>(player)
                        .is_some_and(|mut w| w.pay_copper_value(cp.fine_copper));
                    if paid {
                        format!("Inspection flags your record! Paid {}c border fine to pass {}.", cp.fine_copper, cp.province)
                    } else {
                        if let Some(mut wm) = self.world_mut().get_resource_mut::<crate::wacky_mini::WackyMiniState>() {
                            wm.estate_debt_copper = wm.estate_debt_copper.saturating_add(cp.fine_copper);
                        }
                        format!("Inspection flags your record! Unpaid {}c border fine logged as a yamen debt writ at {}.", cp.fine_copper, cp.province)
                    }
                } else {
                    format!("Papers clean. Imperial guards salute as you cross into {}.", cp.province)
                }
            }
            CheckpointChoice::FlashRank => {
                let rank_ok = self.mortal_empire().civil_rank as u8 >= 1
                    || self.mortal_empire().military_rank as u8 >= 1;
                if rank_ok {
                    format!("Guards bow before your Imperial seal and clear {} at once!", cp.province)
                } else {
                    self.world_mut().resource_mut::<WorldDepthState>().pending_checkpoint = Some(cp);
                    return Err("You hold no Imperial rank seal yet.".to_string());
                }
            }
            CheckpointChoice::BreakThrough => {
                add_reputation(self.world_mut(), "mortal_imperial_court", -10);
                format!("You shatter the {} barrier gate and bolt past screaming guards! (-10 Court Rep)", cp.province)
            }
        };
        if let Some(mut wm) = self.world_mut().get_resource_mut::<crate::wacky_mini::WackyMiniState>()
            && wm
                .pending_event
                .as_ref()
                .is_some_and(|ev| ev.kind == crate::wacky_mini::WorldEventKind::Checkpoint)
        {
            wm.pending_event = None;
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Enact a dynasty-wide Imperial Decree (requires Emperor or Rank 3+ Official).
    pub fn enact_imperial_decree(&mut self, decree: ImperialDecree) -> Result<String, String> {
        let day = self.world().resource::<GameTime>().day() as u32;
        let emp = self.mortal_empire();
        if !emp.is_court_protected() && (emp.civil_rank as u8) < 3 && (emp.military_rank as u8) < 3 {
            return Err("Requires Rank 3+ Imperial Office or the Dragon Throne to issue Decrees.".to_string());
        }
        {
            let mut wd = self.world_mut().resource_mut::<WorldDepthState>();
            wd.active_decree = decree;
            wd.decree_until_day = day + 30;
        }
        let msg = format!("[Imperial Decree Enacted] {} ({})", decree.label(), decree.summary());
        if let Some(mut emp) = self.world_mut().get_resource_mut::<crate::mortal_empire::MortalEmpireState>() {
            emp.push_edict(msg.clone());
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Enter or leave the physical 3-Wing Jade Imperial Palace inner sanctuary.
    pub fn toggle_dragon_throne_hall(&mut self, enter: bool) -> Result<String, String> {
        let _ = self.world().get_resource::<SocialGraph>();
        if enter {
            self.enter_jade_palace()
        } else {
            self.exit_jade_palace()
        }
    }

    /// Phase 23: Translate a nearby beast's oinks/chirps for hidden site rumors or ruthless fashion roasts!
    pub fn translate_nearby_beast(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let beast = self.world().iter_entities().find_map(|er| {
            if er.get::<Dead>().is_some() || er.id() == player {
                return None;
            }
            let is_beast = er.get::<crate::components::WildlifeAi>().is_some()
                || er.get::<crate::components::CreatureKind>().is_some_and(|k| {
                    matches!(
                        k.0.as_str(),
                        "wild_boar" | "elder_spirit_boar" | "wolf" | "canal_koi" | "spirit_deer" | "crane"
                    )
                })
                || er.get::<DisplayName>().is_some_and(|d| d.0.contains("Prophet Boar"));
            let gp = er.get::<GridPos>()?;
            (is_beast && gp.chebyshev(ppos) <= 6).then(|| {
                (
                    er.get::<StableId>().map_or(0, |s| s.0),
                    er.get::<DisplayName>().map_or_else(|| "spirit beast".to_string(), |d| d.0.clone()),
                )
            })
        });
        let (bsid, bname) = beast.ok_or("No wild beast or spirit animal within 6 tiles to translate.")?;
        let day = (self.world().resource::<GameTime>().ticks / crate::systems::TICKS_PER_DAY) as u32 + 1;
        if self
            .world()
            .resource::<WorldDepthState>()
            .translated_beasts_day
            .get(&bsid)
            .copied()
            == Some(day)
        {
            return Err(format!("You already listened to {bname} today. Check back tomorrow."));
        }
        self.world_mut()
            .resource_mut::<WorldDepthState>()
            .translated_beasts_day
            .insert(bsid, day);
        let rumor_roll = (self.seed().wrapping_add(bsid).wrapping_add(day as u64)) & 1 == 0;
        let msg = if rumor_roll {
            let hint = self
                .world_mut()
                .resource_mut::<WorldState>()
                .sites
                .iter_mut()
                .find(|s| !s.discovered)
                .map(|s| {
                    s.discovered = true;
                    format!("{} at [{},{}]", s.name, s.x, s.y)
                });
            if let Some(h) = hint {
                format!("The {bname} whispers: 'Check {h} behind the crooked pine, two-legs.'")
            } else {
                let hyg = self.world().get::<crate::persona_stats::PersonaStats>(player).map_or(80, |p| p.hygiene);
                crate::persona_stats::adjust_sanity(self.world_mut(), player, -2, "brutal beast roast");
                crate::cultivation::add_progress(self.world_mut(), player, 1);
                format!("The {bname} squints at your Hygiene {hyg}: 'Zero taste, two-legs.' (-2 Sanity, +1 Dao Insight)")
            }
        } else {
            let hyg = self.world().get::<crate::persona_stats::PersonaStats>(player).map_or(80, |p| p.hygiene);
            crate::persona_stats::adjust_sanity(self.world_mut(), player, -2, "brutal beast roast");
            crate::cultivation::add_progress(self.world_mut(), player, 1);
            format!("The {bname} squints at your Hygiene {hyg}: 'Zero taste, two-legs.' (-2 Sanity, +1 Dao Insight)")
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
