//! Batch E: Deterministic Procedural World Event Engine ("Bind-First, Compose-Second").
//!
//! Evolves `PendingWorldEvent` (`wacky_mini.rs`) into a parametric storylet grammar engine:
//! `TriggerContext x BoundActor x TwistModifier x GatedChoices x SystemicOutcomes`,
//! pulling real live actors (active Nemeses, roaming heirs, sect disciples/spies, fallen sects,
//! local factions, species, oaths, sticky epithets, decrees, weather, and Bagua hexagrams).
//!
//! Strictly deterministic (`SimRng::derive` on `streams::PROC_EVENTS`), `#[serde(default)]`
//! save-safe, ZERO new Bevy schedule systems in `sim/mod.rs`, and ZERO studio button dashboards.

use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

use crate::components::{
    Cultivation, Dead, DirectPlayerControl, DisplayName, HostileAi, Inventory, ItemKind,
    NeutralAi, ProperName, StableId, Wallet,
};
use crate::grid::GridPos;
use crate::nemesis::{NemesisBoard, NemesisMark, NemesisStatus};
use crate::rng::{SimRng, WorldSeed, streams};
use crate::sim::Simulation;
use crate::skills::SkillId;
use crate::species::{PlayableSpecies, species_of};
use crate::systems::{GameTime, push_log};
use crate::wacky_mini::{PendingWorldEvent, WackyMiniState, WorldEventChoice, WorldEventKind};
use crate::world_depth::{ImperialDecree, WeatherKind, WorldDepthState, active_weather_for_player};
use crate::world_sim::WorldState;

/// Where an organic procedural encounter is checking to fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventTriggerContext {
    RoadTravel,
    SettlementStroll,
    TeahouseVisit,
    DungeonSecretRealm,
    MeditationSeclusionCamp,
    SectColony,
    UpperContinentsHeaven,
    DiyuUnderworld,
}

impl EventTriggerContext {
    pub fn from_legacy(ctx: crate::wacky_mini::OrganicEventContext) -> Self {
        match ctx {
            crate::wacky_mini::OrganicEventContext::RoadTravel => Self::RoadTravel,
            crate::wacky_mini::OrganicEventContext::SettlementStroll => Self::SettlementStroll,
            crate::wacky_mini::OrganicEventContext::TeahouseVisit => Self::TeahouseVisit,
        }
    }
}

/// 10 distinct tonal/systemic families for anti-repetition variety.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventFamily {
    XianxiaQiyu,
    QudWeird,
    NemesisCollision,
    LineageBond,
    FactionDecree,
    SpeciesCrossroads,
    CultivationMishap,
    JianghuHustle,
    SectCrisis,
    PlanarBureaucracy,
}

/// Visual/mechanical rarity tier (drives border tint in `world_event_popup_ui.gd`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventRarity {
    #[default]
    Common,
    Uncommon,
    Rare,
    FatedQiyu,
    Crisis,
}

impl EventRarity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Common => "common",
            Self::Uncommon => "uncommon",
            Self::Rare => "rare",
            Self::FatedQiyu => "fated_qiyu",
            Self::Crisis => "crisis",
        }
    }
}

/// Concrete live world actor bound into a generated storylet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoundActor {
    None,
    Nemesis { id: u64, name: String, faction: String },
    RoamingHeir { npc_id: u64, name: String, region: String },
    SectDisciple { sid: u64, name: String, is_spy: bool },
    HistoricalFigure { name: String, sect_name: String, site_id: Option<u16> },
    LocalFaction { faction_id: String, faction_name: String },
    SpeciesKin { species: PlayableSpecies, name: String },
    Stranger { name: String, role: String },
}

impl BoundActor {
    fn key(&self) -> String {
        match self {
            Self::None => "none".to_string(),
            Self::Nemesis { id, .. } => format!("nem:{id}"),
            Self::RoamingHeir { npc_id, .. } => format!("heir:{npc_id}"),
            Self::SectDisciple { sid, .. } => format!("disc:{sid}"),
            Self::HistoricalFigure { name, .. } => format!("hist:{name}"),
            Self::LocalFaction { faction_id, .. } => format!("fac:{faction_id}"),
            Self::SpeciesKin { name, .. } => format!("kin:{name}"),
            Self::Stranger { name, .. } => format!("str:{name}"),
        }
    }
}

/// Live complication layered onto a procedural event (never random filler).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TwistModifier {
    None,
    ImperialCrackdown(ImperialDecree),
    WeatherEscalation(WeatherKind),
    StickyEpithetHeckler(String),
    OathLoopholeHook(u64),
    HiddenSpeciesSuspicion(PlayableSpecies),
    NemesisInterception(u64),
    PastLifeDejavu,
    DiyuTaxExemption,
    HeartDemonWhisper,
}

impl TwistModifier {
    pub fn short_label(&self) -> Option<String> {
        match self {
            Self::None => None,
            Self::ImperialCrackdown(d) => Some(format!("Decree: {:?}", d)),
            Self::WeatherEscalation(w) => Some(format!("Weather: {}", w.label())),
            Self::StickyEpithetHeckler(ep) => Some(format!("Known as \"{ep}\"")),
            Self::OathLoopholeHook(_) => Some("Active Oath Clause".to_string()),
            Self::HiddenSpeciesSuspicion(sp) => Some(format!("Hidden {} Aura", sp.label())),
            Self::NemesisInterception(_) => Some("Rival Watching".to_string()),
            Self::PastLifeDejavu => Some("Past-Life Echo".to_string()),
            Self::DiyuTaxExemption => Some("Legally Deceased".to_string()),
            Self::HeartDemonWhisper => Some("Heart Demon Stirring".to_string()),
        }
    }

    pub fn flavor_line(&self) -> Option<String> {
        match self {
            Self::None => None,
            Self::ImperialCrackdown(d) => Some(format!("Fresh imperial posters citing {} flutter nervously nearby.", d.label())),
            Self::WeatherEscalation(w) => Some(format!("The howling {} turns simple choices sharper and colder.", w.label())),
            Self::StickyEpithetHeckler(ep) => Some(format!("Someone in the crowd mutters your nickname, \"{ep}\", under their breath.")),
            Self::OathLoopholeHook(_) => Some("Your sworn vow tingles warmly at the back of your conscience, hunting for loopholes.".to_string()),
            Self::HiddenSpeciesSuspicion(sp) => Some(format!("A sharp eye lingers a beat too long on your concealed {} aura.", sp.label())),
            Self::NemesisInterception(_) => Some("For a heartbeat, you sense an old rival's cold gaze brushing your shoulder.".to_string()),
            Self::PastLifeDejavu => Some("Fragments of a past life echo faintly behind this exact moment.".to_string()),
            Self::DiyuTaxExemption => Some("The crisp Diyu death-seal inside your sleeve radiates enviable bureaucratic calm.".to_string()),
            Self::HeartDemonWhisper => Some("Your restless heart demon chuckles softly inside your mind-sea.".to_string()),
        }
    }
}

/// Typed real-world systemic outcome executed when a player picks a choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventEffect {
    WalletCopper(i64),
    CultivationProgressPct(u32),
    CultivationProgressFlat(i32),
    SoulExp(i32),
    BodyExp(i32),
    HeartDemonDelta(i32),
    KarmaDelta(i32),
    SanityDelta(i32),
    PracticeSkill { skill: SkillId, xp: u32 },
    GiveItem { item_id: String, unappraised: bool },
    SpawnLocalHostile { preferred_id: String, name: String, hp_pct_of_player: u32 },
    SpawnNemesis { nemesis_id: u64, stunned_turns: u8 },
    MutateNemesis { nemesis_id: u64, grudge_delta: i32, reveal_trait: bool },
    DiscoverNearestRuin,
    FactionRep { faction: String, delta: i32 },
    ClanRep(i32),
    SettlementHeat(u64),
    AwardEpithet(String),
    ClearEstateDebt(u64),
    SectResources { stones: i32, herbs: i32, array_delta: i32, prestige_delta: i32 },
    PushTabloidHook { icon: String, headline: String },
    DelegateLegacyWacky { kind: WorldEventKind, choice_idx: u8 },
    ScheduleChain(ScheduledChainEvent),
    PlayerDamagePct(u32),
}

/// Multi-stage follow-up storylet scheduled by a previous event choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScheduledChainEvent {
    pub chain_id: String,
    pub stage: u8,
    pub total_stages: u8,
    pub earliest_day: u32,
    pub required_context: Option<EventTriggerContext>,
    pub target_site_id: Option<u16>,
    pub actor: BoundActor,
    pub twist: TwistModifier,
    pub immediate: bool,
}

impl Default for ScheduledChainEvent {
    fn default() -> Self {
        Self {
            chain_id: String::new(),
            stage: 2,
            total_stages: 2,
            earliest_day: 1,
            required_context: None,
            target_site_id: None,
            actor: BoundActor::None,
            twist: TwistModifier::None,
            immediate: false,
        }
    }
}

/// Stored consequence payload for each choice inside a `PendingWorldEvent`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResolvedChoiceOutcome {
    pub result_text: String,
    pub effects: Vec<EventEffect>,
}

/// Persistent pacing, dedup, and chain-state resource (saved with `#[serde(default)]`).
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProcEventState {
    pub last_event_day: u32,
    pub last_seclusion_event_day: u32,
    pub last_sect_event_day: u32,
    pub last_teahouse_event_day: u32,
    pub steps_since_event: u32,
    pub drought_misses: u8,
    pub diyu_event_fired_this_run: bool,
    pub recent_event_days: Vec<u32>,
    pub recent_blueprints: Vec<String>,
    pub recent_families: Vec<EventFamily>,
    pub actor_cooldowns: BTreeMap<String, u32>,
    #[serde(default)]
    pub blueprint_cooldowns: BTreeMap<String, u32>,
    pub completed_unique: BTreeSet<String>,
    pub scheduled_chains: Vec<ScheduledChainEvent>,
    pub roll_counter: u64,
    pub total_events_generated: u32,
}

/// Compact read-only snapshot of live world state powering bind-first generation.
#[derive(Debug, Clone)]
pub struct WorldFactSheet {
    pub day: u32,
    pub seed: u64,
    pub player_name: String,
    pub species: PlayableSpecies,
    pub realm_order: u32,
    pub heart_demon: u32,
    pub karma: i32,
    pub sanity: i32,
    pub copper: u64,
    pub active_epithet: Option<String>,
    pub has_official_title: bool,
    pub legally_dead: bool,
    pub estate_debt: u64,
    pub mlm_active: bool,
    pub unread_tabloid: bool,
    pub has_weather_bet: bool,
    pub rain_gear_count: usize,
    pub weather: WeatherKind,
    pub decree: ImperialDecree,
    pub in_night: bool,
    pub sect_founded: bool,
    pub current_site_id: u16,
    pub current_faction: String,
    pub current_faction_name: String,
    pub ascended: bool,
    pub current_world: String,
    pub active_nemesis: Option<(u64, String, String, i32, String)>,
    pub roaming_heir: Option<(u64, String, String)>,
    pub sect_disciple: Option<(u64, String, bool)>,
    pub fallen_sect: Option<(String, String, Option<u16>)>,
    pub active_oath_id: Option<u64>,
    pub reincarnation_cycle: u32,
    pub top_skills: BTreeMap<SkillId, u16>,
    pub has_gu_worm: bool,
    pub bagua_hex: u8,
    pub pending_bond_event: Option<(String, String)>,
}

impl WorldFactSheet {
    pub fn extract(world: &World) -> Option<Self> {
        let player = world
            .iter_entities()
            .find(|e| e.contains::<DirectPlayerControl>() && e.get::<Dead>().is_none())
            .map(|e| e.id())?;
        let day = world.get_resource::<GameTime>().map_or(1, |t| t.day() as u32);
        let seed = world.get_resource::<WorldSeed>().map_or(23, |s| s.0);
        let player_name = world
            .get::<DisplayName>(player)
            .map_or_else(|| "Wanderer".to_string(), |d| d.0.clone());
        let species = species_of(world, player);
        let (realm_order, heart_demon, karma) = match world.get::<Cultivation>(player) {
            Some(c) => {
                let ord = world
                    .get_resource::<crate::content::ContentRegistry>()
                    .and_then(|r| r.realms.get(&c.realm))
                    .map_or(0, |r| r.order);
                (ord, c.heart_demon, c.karma)
            }
            None => (0, 0, 0),
        };
        let sanity = world
            .get::<crate::persona_stats::PersonaStats>(player)
            .map_or(100, |p| p.sanity as i32);
        let copper = world.get::<Wallet>(player).map_or(0, Wallet::total_copper_value);
        let (active_epithet, has_official_title) = world
            .get::<crate::titles_epithets::EarnedTitles>(player)
            .map_or((None, false), |et| {
                let ep = et.active_epithet_entry(false).map(|e| e.label.clone());
                (ep, et.active_official.is_some())
            });
        let legally_dead = crate::continuity::is_legally_dead_tax_exempt(world);
        let (estate_debt, mlm_active, unread_tabloid, has_weather_bet) = world
            .get_resource::<WackyMiniState>()
            .map_or((0, false, false, false), |wm| {
                (
                    wm.estate_debt_copper,
                    wm.mlm_active,
                    wm.tabloid_issue_num > wm.last_tabloid_hawked_issue,
                    wm.weather_bet.is_some(),
                )
            });
        let rain_gear_count = world.get::<Inventory>(player).map_or(0, |inv| {
            inv.items
                .iter()
                .filter(|&&ie| {
                    world
                        .get::<ItemKind>(ie)
                        .is_some_and(|k| matches!(k.0.as_str(), "spirit_umbrella" | "bamboo_hat"))
                })
                .count()
        });
        let weather = active_weather_for_player(world);
        let decree = world
            .get_resource::<WorldDepthState>()
            .map_or(ImperialDecree::None, |wd| wd.active_decree);
        let in_night = world
            .get_resource::<GameTime>()
            .is_some_and(|t| t.time_of_day() == crate::systems::TimeOfDay::Night);
        let sect_founded = world
            .get_resource::<crate::sect::SectState>()
            .is_some_and(|s| s.founded);
        let (current_site_id, current_faction, current_faction_name, fallen_sect) = world
            .get_resource::<WorldState>()
            .map_or((0, "azure_cloud_sect".to_string(), "Local Sect".to_string(), None), |ws| {
                let site = ws.sites.iter().find(|s| s.id == ws.current_site);
                let fid = site
                    .map(|s| s.faction.clone())
                    .unwrap_or_else(|| "azure_cloud_sect".to_string());
                let fname = ws
                    .factions
                    .get(&fid)
                    .map(|f| f.name.clone())
                    .unwrap_or_else(|| "Local Magistrates".to_string());
                let fallen = ws.history.fallen_sects.first().map(|fs| {
                    (
                        fs.patriarch_name.clone(),
                        fs.sect_name.clone(),
                        Some(fs.site_id),
                    )
                });
                (ws.current_site, fid, fname, fallen)
            });
        let (ascended, current_world) = world
            .get_resource::<crate::immortal::ImmortalState>()
            .map_or((false, "mortal_jianghu".to_string()), |im| {
                (im.ascended, im.current_world.clone())
            });
        let active_nemesis = world.get_resource::<NemesisBoard>().and_then(|nb| {
            nb.ranked()
                .into_iter()
                .find(|r| r.status == NemesisStatus::Active && r.grudge >= 15)
                .map(|r| {
                    let scar = r
                        .scars
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "cold jade gaze".to_string());
                    (r.id, r.name.clone(), r.faction.clone(), r.grudge, scar)
                })
        });
        let roaming_heir = world
            .get_resource::<crate::living_bonds::LivingBondsState>()
            .and_then(|lb| {
                lb.roaming_heirs
                    .first()
                    .map(|h| (h.npc_id, h.name.clone(), h.current_region.clone()))
            });
        let sect_disciple = world.iter_entities().find_map(|e| {
            if e.get::<Dead>().is_some() || !e.contains::<crate::sect::ColonistAi>() {
                return None;
            }
            let sid = e.get::<StableId>()?.0;
            let name = e
                .get::<DisplayName>()
                .map_or_else(|| "Outer Disciple".to_string(), |d| d.0.clone());
            let is_spy = world
                .get_resource::<crate::sect_commander::SectCommanderState>()
                .is_some_and(|sc| sc.undercover_spy_sids.contains(&sid));
            Some((sid, name, is_spy))
        });
        let active_oath_id = world
            .get_resource::<crate::oaths::OathLedger>()
            .and_then(|ol| ol.oaths.first().map(|o| o.id));
        let reincarnation_cycle = world
            .get_resource::<crate::diyu_celestial::CelestialDiyuState>()
            .map_or(0, |cd| cd.reincarnation_cycle);
        let mut top_skills = BTreeMap::new();
        if let Some(ls) = world.get::<crate::skills::LearnedSkills>(player) {
            for (&sk, prog) in &ls.core {
                if prog.level > 0 {
                    top_skills.insert(sk, prog.level);
                }
            }
        }
        let has_gu_worm = world
            .get_resource::<crate::natal_alchemy::NatalAlchemyState>()
            .is_some_and(|na| !na.gu_roster.is_empty());
        let bagua_hex = world
            .get_resource::<crate::ecology_phenomena::EcologyPhenomenaState>()
            .and_then(|ep| ep.active_hexagram_idx)
            .unwrap_or(0);
        let pending_bond_event = world
            .get_resource::<crate::living_bonds::LivingBondsState>()
            .and_then(|lb| {
                lb.pending_events
                    .first()
                    .map(|ev| (ev.title.clone(), ev.summary.clone()))
            });

        Some(Self {
            day,
            seed,
            player_name,
            species,
            realm_order,
            heart_demon,
            karma,
            sanity,
            copper,
            active_epithet,
            has_official_title,
            legally_dead,
            estate_debt,
            mlm_active,
            unread_tabloid,
            has_weather_bet,
            rain_gear_count,
            weather,
            decree,
            in_night,
            sect_founded,
            current_site_id,
            current_faction,
            current_faction_name,
            ascended,
            current_world,
            active_nemesis,
            roaming_heir,
            sect_disciple,
            fallen_sect,
            active_oath_id,
            reincarnation_cycle,
            top_skills,
            has_gu_worm,
            bagua_hex,
            pending_bond_event,
        })
    }

    pub fn skill_lv(&self, sk: SkillId) -> u16 {
        self.top_skills.get(&sk).copied().unwrap_or(0)
    }
}

fn pick_twist(facts: &WorldFactSheet, rng: &mut SimRng) -> TwistModifier {
    let mut pool = Vec::new();
    if facts.decree != ImperialDecree::None {
        pool.push(TwistModifier::ImperialCrackdown(facts.decree));
    }
    if matches!(
        facts.weather,
        WeatherKind::Rainstorm | WeatherKind::Thunderstorm | WeatherKind::Blizzard
    ) {
        pool.push(TwistModifier::WeatherEscalation(facts.weather));
    }
    if let Some(ep) = &facts.active_epithet {
        pool.push(TwistModifier::StickyEpithetHeckler(ep.clone()));
    }
    if let Some(oid) = facts.active_oath_id {
        pool.push(TwistModifier::OathLoopholeHook(oid));
    }
    if facts.species != PlayableSpecies::Human {
        pool.push(TwistModifier::HiddenSpeciesSuspicion(facts.species));
    }
    if let Some((nid, ..)) = facts.active_nemesis {
        pool.push(TwistModifier::NemesisInterception(nid));
    }
    if facts.reincarnation_cycle >= 1 {
        pool.push(TwistModifier::PastLifeDejavu);
    }
    if facts.legally_dead {
        pool.push(TwistModifier::DiyuTaxExemption);
    }
    if facts.heart_demon >= 40 {
        pool.push(TwistModifier::HeartDemonWhisper);
    }
    if pool.is_empty() || !rng.chance(65) {
        return TwistModifier::None;
    }
    let idx = rng.below(pool.len() as u32) as usize;
    pool.remove(idx)
}

fn choice(
    label: impl Into<String>,
    hint: impl Into<String>,
    accent: bool,
    gate_tag: impl Into<String>,
    disabled: bool,
    result_text: impl Into<String>,
    effects: Vec<EventEffect>,
) -> (WorldEventChoice, ResolvedChoiceOutcome) {
    (
        WorldEventChoice {
            label: label.into(),
            hint: hint.into(),
            accent,
            gate_tag: gate_tag.into(),
            disabled,
        },
        ResolvedChoiceOutcome {
            result_text: result_text.into(),
            effects,
        },
    )
}

struct BlueprintMeta {
    id: &'static str,
    family: EventFamily,
    rarity: EventRarity,
    base_weight: u32,
}

fn blueprint_eligible(id: &str, ctx: EventTriggerContext, f: &WorldFactSheet) -> u32 {
    use EventTriggerContext as C;
    match (id, ctx) {
        // Family 1: Classic Xianxia Qiyu
        ("qiyu_cypress_sword_gourd", C::RoadTravel | C::DungeonSecretRealm) => {
            if f.fallen_sect.is_some() { 48 } else { 28 }
        }
        ("qiyu_sunken_stele", C::DungeonSecretRealm | C::RoadTravel) => 26,
        ("qiyu_crane_feather_note", C::RoadTravel | C::UpperContinentsHeaven) => 22,
        // Family 2: Qud-Weird Oddities
        ("weird_sentient_pill_boot", C::SettlementStroll | C::TeahouseVisit | C::RoadTravel) => {
            if f.has_gu_worm || f.species == PlayableSpecies::PlantSpirit { 42 } else { 28 }
        }
        ("weird_lantern_moth_merchant", C::RoadTravel | C::DungeonSecretRealm) => 24,
        ("weird_talking_milestone", C::RoadTravel) => 20,
        // Family 3: Nemesis Collisions
        ("nemesis_teahouse_balcony", C::TeahouseVisit | C::SettlementStroll | C::RoadTravel) => {
            if f.active_nemesis.is_some() { 55 } else { 0 }
        }
        ("nemesis_toll_ambush", C::RoadTravel | C::DungeonSecretRealm) => {
            if f.active_nemesis.is_some() { 40 } else { 0 }
        }
        // Family 4: Lineage & Bond Drama
        ("lineage_heir_checkpoint", C::RoadTravel | C::SettlementStroll) => {
            if f.roaming_heir.is_some() { 52 } else { 0 }
        }
        ("lineage_bond_crossroads", C::SettlementStroll | C::MeditationSeclusionCamp | C::TeahouseVisit) => {
            if f.pending_bond_event.is_some() { 60 } else { 0 }
        }
        // Family 5: Faction, Decree & Debt
        ("decree_road_customs", C::RoadTravel) => {
            if f.decree != ImperialDecree::None { 45 } else { 22 }
        }
        ("debt_yamen_bailiff", C::SettlementStroll | C::RoadTravel) => {
            if f.estate_debt > 0 { 65 } else { 0 }
        }
        // Family 6: Species Crossroads
        ("species_hidden_kin_signal", C::SettlementStroll | C::RoadTravel) => {
            if f.species != PlayableSpecies::Human { 50 } else { 18 }
        }
        // Family 7: Cultivation Mishaps & Seclusion Visions
        ("seclusion_ring_whisper", C::MeditationSeclusionCamp) => {
            if f.heart_demon >= 25 { 55 } else { 32 }
        }
        ("seclusion_meridian_resonance", C::MeditationSeclusionCamp) => 34,
        // Family 8: Jianghu Hustles (absorbs Part VII organically!)
        ("hustle_old_beggar_scam", C::RoadTravel | C::SettlementStroll | C::TeahouseVisit) => 26,
        ("hustle_haunted_inn", C::RoadTravel) => {
            if f.in_night || matches!(f.weather, WeatherKind::Rainstorm | WeatherKind::Thunderstorm | WeatherKind::Blizzard) { 48 } else { 24 }
        }
        ("hustle_tabloid_hawker", C::TeahouseVisit | C::SettlementStroll) => {
            if f.unread_tabloid { 58 } else { 18 }
        }
        ("hustle_mlm_pitch", C::SettlementStroll | C::TeahouseVisit) => {
            if f.mlm_active { 42 } else { 22 }
        }
        ("hustle_weather_bookie", C::TeahouseVisit | C::SettlementStroll) => {
            if !f.has_weather_bet { 34 } else { 0 }
        }
        ("hustle_umbrella_frenzy", C::SettlementStroll) => {
            if matches!(f.weather, WeatherKind::Rainstorm | WeatherKind::Thunderstorm) && f.rain_gear_count > 0 { 65 } else { 0 }
        }
        // Family 9: Sect Colony Crises
        ("sect_spy_signal_smoke", C::SectColony) => {
            if f.sect_founded && f.sect_disciple.is_some() { 55 } else { 0 }
        }
        ("sect_petition_traveler", C::SectColony) => {
            if f.sect_founded { 42 } else { 0 }
        }
        // Family 10: Planar Bureaucracy (Heaven & Diyu)
        ("heaven_irs_tax_auditor", C::UpperContinentsHeaven) => {
            if f.ascended { 52 } else { 0 }
        }
        ("heaven_weasel_prayer_vision", C::UpperContinentsHeaven) => {
            if f.ascended { 44 } else { 0 }
        }
        ("diyu_bureaucratic_clerk", C::DiyuUnderworld) => 60,
        // Batch 4: 12 Expanded Procedural Event Blueprints
        ("qiyu_wandering_talisman_peddler", C::RoadTravel | C::SettlementStroll) => 30,
        ("weird_mirror_puddle_double", C::RoadTravel | C::SettlementStroll) => 28,
        ("hustle_counterfeit_jade_ring", C::SettlementStroll | C::TeahouseVisit) => 32,
        ("decree_spirit_vein_surveyor", C::RoadTravel | C::SettlementStroll) => 28,
        ("qiyu_sealed_pill_cauldron", C::DungeonSecretRealm) => 34,
        ("weird_echoing_bone_chime", C::DungeonSecretRealm) => 30,
        ("qiyu_rival_expedition_parley", C::DungeonSecretRealm) => 32,
        ("seclusion_thunder_omen_dream", C::MeditationSeclusionCamp) => 36,
        ("seclusion_vein_echo_clarity", C::MeditationSeclusionCamp) => 34,
        ("sect_elder_stove_explosion", C::SectColony) if f.sect_founded => 44,
        ("sect_visiting_sword_envoy", C::SectColony) if f.sect_founded => 40,
        ("heaven_star_ferry_smuggler", C::UpperContinentsHeaven) if f.ascended => 46,
        _ => 0,
    }
}

const CATALOG: &[BlueprintMeta] = &[
    BlueprintMeta { id: "qiyu_cypress_sword_gourd", family: EventFamily::XianxiaQiyu, rarity: EventRarity::FatedQiyu, base_weight: 30 },
    BlueprintMeta { id: "qiyu_sunken_stele", family: EventFamily::XianxiaQiyu, rarity: EventRarity::Rare, base_weight: 26 },
    BlueprintMeta { id: "qiyu_crane_feather_note", family: EventFamily::XianxiaQiyu, rarity: EventRarity::Uncommon, base_weight: 24 },
    BlueprintMeta { id: "weird_sentient_pill_boot", family: EventFamily::QudWeird, rarity: EventRarity::Uncommon, base_weight: 28 },
    BlueprintMeta { id: "weird_lantern_moth_merchant", family: EventFamily::QudWeird, rarity: EventRarity::Rare, base_weight: 24 },
    BlueprintMeta { id: "weird_talking_milestone", family: EventFamily::QudWeird, rarity: EventRarity::Common, base_weight: 22 },
    BlueprintMeta { id: "nemesis_teahouse_balcony", family: EventFamily::NemesisCollision, rarity: EventRarity::Crisis, base_weight: 40 },
    BlueprintMeta { id: "nemesis_toll_ambush", family: EventFamily::NemesisCollision, rarity: EventRarity::Rare, base_weight: 34 },
    BlueprintMeta { id: "lineage_heir_checkpoint", family: EventFamily::LineageBond, rarity: EventRarity::Rare, base_weight: 38 },
    BlueprintMeta { id: "lineage_bond_crossroads", family: EventFamily::LineageBond, rarity: EventRarity::Uncommon, base_weight: 42 },
    BlueprintMeta { id: "decree_road_customs", family: EventFamily::FactionDecree, rarity: EventRarity::Common, base_weight: 28 },
    BlueprintMeta { id: "debt_yamen_bailiff", family: EventFamily::FactionDecree, rarity: EventRarity::Crisis, base_weight: 46 },
    BlueprintMeta { id: "species_hidden_kin_signal", family: EventFamily::SpeciesCrossroads, rarity: EventRarity::Uncommon, base_weight: 30 },
    BlueprintMeta { id: "seclusion_ring_whisper", family: EventFamily::CultivationMishap, rarity: EventRarity::Rare, base_weight: 36 },
    BlueprintMeta { id: "seclusion_meridian_resonance", family: EventFamily::CultivationMishap, rarity: EventRarity::Common, base_weight: 30 },
    BlueprintMeta { id: "hustle_old_beggar_scam", family: EventFamily::JianghuHustle, rarity: EventRarity::Common, base_weight: 26 },
    BlueprintMeta { id: "hustle_haunted_inn", family: EventFamily::JianghuHustle, rarity: EventRarity::Uncommon, base_weight: 30 },
    BlueprintMeta { id: "hustle_tabloid_hawker", family: EventFamily::JianghuHustle, rarity: EventRarity::Common, base_weight: 28 },
    BlueprintMeta { id: "hustle_mlm_pitch", family: EventFamily::JianghuHustle, rarity: EventRarity::Common, base_weight: 24 },
    BlueprintMeta { id: "hustle_weather_bookie", family: EventFamily::JianghuHustle, rarity: EventRarity::Common, base_weight: 24 },
    BlueprintMeta { id: "hustle_umbrella_frenzy", family: EventFamily::JianghuHustle, rarity: EventRarity::Uncommon, base_weight: 36 },
    BlueprintMeta { id: "sect_spy_signal_smoke", family: EventFamily::SectCrisis, rarity: EventRarity::Crisis, base_weight: 42 },
    BlueprintMeta { id: "sect_petition_traveler", family: EventFamily::SectCrisis, rarity: EventRarity::Uncommon, base_weight: 32 },
    BlueprintMeta { id: "heaven_irs_tax_auditor", family: EventFamily::PlanarBureaucracy, rarity: EventRarity::Crisis, base_weight: 38 },
    BlueprintMeta { id: "heaven_weasel_prayer_vision", family: EventFamily::PlanarBureaucracy, rarity: EventRarity::Rare, base_weight: 34 },
    BlueprintMeta { id: "diyu_bureaucratic_clerk", family: EventFamily::PlanarBureaucracy, rarity: EventRarity::Rare, base_weight: 40 },
    BlueprintMeta { id: "qiyu_wandering_talisman_peddler", family: EventFamily::XianxiaQiyu, rarity: EventRarity::Uncommon, base_weight: 30 },
    BlueprintMeta { id: "weird_mirror_puddle_double", family: EventFamily::QudWeird, rarity: EventRarity::Rare, base_weight: 28 },
    BlueprintMeta { id: "hustle_counterfeit_jade_ring", family: EventFamily::JianghuHustle, rarity: EventRarity::Common, base_weight: 30 },
    BlueprintMeta { id: "decree_spirit_vein_surveyor", family: EventFamily::FactionDecree, rarity: EventRarity::Uncommon, base_weight: 28 },
    BlueprintMeta { id: "qiyu_sealed_pill_cauldron", family: EventFamily::XianxiaQiyu, rarity: EventRarity::Rare, base_weight: 34 },
    BlueprintMeta { id: "weird_echoing_bone_chime", family: EventFamily::QudWeird, rarity: EventRarity::Uncommon, base_weight: 30 },
    BlueprintMeta { id: "qiyu_rival_expedition_parley", family: EventFamily::FactionDecree, rarity: EventRarity::Uncommon, base_weight: 32 },
    BlueprintMeta { id: "seclusion_thunder_omen_dream", family: EventFamily::CultivationMishap, rarity: EventRarity::Uncommon, base_weight: 36 },
    BlueprintMeta { id: "seclusion_vein_echo_clarity", family: EventFamily::XianxiaQiyu, rarity: EventRarity::Uncommon, base_weight: 34 },
    BlueprintMeta { id: "sect_elder_stove_explosion", family: EventFamily::SectCrisis, rarity: EventRarity::Uncommon, base_weight: 40 },
    BlueprintMeta { id: "sect_visiting_sword_envoy", family: EventFamily::SectCrisis, rarity: EventRarity::Rare, base_weight: 38 },
    BlueprintMeta { id: "heaven_star_ferry_smuggler", family: EventFamily::PlanarBureaucracy, rarity: EventRarity::Rare, base_weight: 38 },
];

fn build_event(
    event_id: u64,
    bp_id: &str,
    rarity: EventRarity,
    f: &WorldFactSheet,
    twist: TwistModifier,
) -> (PendingWorldEvent, BoundActor) {
    let mut actor = BoundActor::None;
    let twist_suffix = twist.short_label().map(|s| format!(" · {s}")).unwrap_or_default();
    let (badge, title, body, pairs) = match bp_id {
        "qiyu_cypress_sword_gourd" => {
            let (fig, sect, sid) = f
                .fallen_sect
                .clone()
                .unwrap_or_else(|| ("Patriarch Shen Mo".to_string(), "Iron-Lotus Valley".to_string(), None));
            actor = BoundActor::HistoricalFigure { name: fig.clone(), sect_name: sect.clone(), site_id: sid };
            let sw_lv = f.skill_lv(SkillId::Swordplay);
            let ap_lv = f.skill_lv(SkillId::Appraisal);
            let mut cs = Vec::new();
            if sw_lv >= 12 {
                cs.push(choice(
                    "Echo its sword-intent with your own",
                    "+12% stage progress & pin ancient ruin",
                    true,
                    format!("[Swordplay Lv.{sw_lv}]"),
                    false,
                    "Sword-intent sings between you and the cracked gourd, unveiling a hidden legacy trail!",
                    vec![
                        EventEffect::CultivationProgressPct(12),
                        EventEffect::PracticeSkill { skill: SkillId::Swordplay, xp: 30 },
                        EventEffect::DiscoverNearestRuin,
                        EventEffect::ScheduleChain(ScheduledChainEvent {
                            chain_id: "qiyu_patriarch_remnant".to_string(),
                            stage: 2,
                            total_stages: 2,
                            earliest_day: f.day + 1,
                            required_context: Some(EventTriggerContext::DungeonSecretRealm),
                            target_site_id: None,
                            actor: actor.clone(),
                            twist: twist.clone(),
                            immediate: false,
                        }),
                    ],
                ));
            } else if sw_lv >= 7 {
                cs.push(choice(
                    "Echo its sword-intent",
                    "Requires Swordplay Lv.12",
                    false,
                    "[Swordplay Lv.12]",
                    true,
                    "",
                    vec![],
                ));
            }
            if ap_lv >= 8 {
                cs.push(choice(
                    "Decode the kiln-mark seal",
                    "Unappraised antique + locate ruin",
                    true,
                    format!("[Appraisal Lv.{ap_lv}]"),
                    false,
                    "You identify the old sect foundry seal and pocket a dormant relic!",
                    vec![
                        EventEffect::GiveItem { item_id: "spirit_stone".to_string(), unappraised: true },
                        EventEffect::PracticeSkill { skill: SkillId::Appraisal, xp: 24 },
                        EventEffect::DiscoverNearestRuin,
                    ],
                ));
            }
            cs.push(choice(
                "Pry the stopper open by force",
                "High reward or qi backlash (-10% HP)",
                false,
                "",
                false,
                "The gourd bursts open in a flare of stale wine and sword-qi!",
                vec![
                    EventEffect::CultivationProgressPct(8),
                    EventEffect::PlayerDamagePct(10),
                ],
            ));
            cs.push(choice(
                "Re-bury it respectfully and move on",
                "+4 Karma, +4 Sanity",
                false,
                "",
                false,
                "You brush earth back over the relic; your mind feels strangely serene.",
                vec![EventEffect::KarmaDelta(4), EventEffect::SanityDelta(4)],
            ));
            (
                "FATED QIYU",
                format!("Blasted Cypress Reveals a {sect} Sword-Gourd"),
                format!("Roots split by ancient qi cradle a cracked gourd bearing the crest of {fig} ({sect}). Faint humming points toward a buried ruin."),
                cs,
            )
        }
        "qiyu_patriarch_remnant" => {
            let (fig, sect, _) = f
                .fallen_sect
                .clone()
                .unwrap_or_else(|| ("Patriarch Shen Mo".to_string(), "Iron-Lotus Valley".to_string(), None));
            (
                "FATED QIYU · STAGE 2/2",
                format!("The Gourd's True Owner Awaits ({sect})"),
                format!("Deep below the ruins, a jade remnant echo of {fig} bows before your stance: \"Claim my final sword stroke or leave your oath to avenge {sect}.\""),
                vec![
                    choice(
                        "Accept the remnant inheritance trial",
                        "+20% stage progress + spirit stone",
                        true,
                        "[Stage 2]",
                        false,
                        "Jade script surges into your meridians as the remnant fades smiling!",
                        vec![
                            EventEffect::CultivationProgressPct(20),
                            EventEffect::GiveItem { item_id: "mid_spirit_stone".to_string(), unappraised: false },
                            EventEffect::PushTabloidHook {
                                icon: "qiyu".to_string(),
                                headline: format!("{} inherits the lost remnant of {sect}!", f.player_name),
                            },
                        ],
                    ),
                    choice(
                        "Swear vengeance against the ruin-raiders",
                        "+12 Karma, +25 Faction Rep",
                        false,
                        "",
                        false,
                        "Your solemn vow echoes through the stone hall.",
                        vec![EventEffect::KarmaDelta(12), EventEffect::ClanRep(10)],
                    ),
                ],
            )
        }
        "qiyu_sunken_stele" => (
            "QIYU DISCOVERY",
            "Half-Submerged Dao Stele Hums Beneath Moss".to_string(),
            "Rain-carved calligraphy crawls along a tilted slate marker. Passersby dismissed it as old boundary rock, yet your qi resonates with the third stroke.".to_string(),
            vec![
                choice(
                    "Meditate on the third stroke",
                    "+10% stage progress, +3 Heart Demon risk",
                    true,
                    "",
                    false,
                    "Cold clarity flashes through your dantian as the runes dim.",
                    vec![
                        EventEffect::CultivationProgressPct(10),
                        EventEffect::HeartDemonDelta(3),
                        EventEffect::PracticeSkill { skill: SkillId::HeartCalm, xp: 20 },
                    ],
                ),
                choice(
                    "Make a clean rubbing to study later",
                    "+4% progress, +15 Inscription XP",
                    false,
                    "",
                    false,
                    "You press paper to stone and secure a crisp rubbing.",
                    vec![
                        EventEffect::CultivationProgressPct(4),
                        EventEffect::PracticeSkill { skill: SkillId::TalismanInscription, xp: 15 },
                    ],
                ),
                choice(
                    "Leave the marker undisturbed",
                    "+3 Sanity",
                    false,
                    "",
                    false,
                    "You walk on quietly without drawing envious eyes.",
                    vec![EventEffect::SanityDelta(3)],
                ),
            ],
        ),
        "qiyu_crane_feather_note" => (
            "QIYU TIDING",
            "A Wounded Spirit-Crane Drops a Silk Scroll".to_string(),
            "A silver crane glides low across the clouds, releases a rolled silk note stitched with faint astral ink, and circles once before vanishing.".to_string(),
            vec![
                choice(
                    "Tend the crane's wing with healing qi",
                    "+8 Karma, discover nearby ruin",
                    true,
                    "",
                    false,
                    "The crane trills gratefully and reveals a forgotten peak on your Atlas!",
                    vec![EventEffect::KarmaDelta(8), EventEffect::DiscoverNearestRuin],
                ),
                choice(
                    "Pocket the scroll and hurry onward",
                    "+6% stage progress, -2 Karma",
                    false,
                    "",
                    false,
                    "You read the crisp marginalia and absorb a sharp insight.",
                    vec![EventEffect::CultivationProgressPct(6), EventEffect::KarmaDelta(-2)],
                ),
            ],
        ),
        "weird_sentient_pill_boot" => {
            let ep_line = f
                .active_epithet
                .as_deref()
                .map(|e| format!(" \"Merciful {e}! Save me from the apothecary ladle!\""))
                .unwrap_or_else(|| " \"Merciful senior! Hide me before Master Lu eats my poem!\"".to_string());
            let mut cs = Vec::new();
            if f.species == PlayableSpecies::PlantSpirit || f.has_gu_worm {
                cs.push(choice(
                    "Shelter it in your spirit roots / Gu jar",
                    "+10% progress & +12 Sanity",
                    true,
                    "[Plant/Gu]",
                    false,
                    "The tiny golden pill giggles and exhales pure immortal dew inside your sleeve!",
                    vec![EventEffect::CultivationProgressPct(10), EventEffect::SanityDelta(12)],
                ));
            }
            if f.skill_lv(SkillId::FurnaceTamer) >= 10 {
                cs.push(choice(
                    "Bluff Master Lu and keep the pill",
                    "+Furnace XP & pill item",
                    true,
                    format!("[Furnace Lv.{}]", f.skill_lv(SkillId::FurnaceTamer)),
                    false,
                    "You coolly misdirect the furious alchemist and pocket your talking prize!",
                    vec![
                        EventEffect::GiveItem { item_id: "minor_healing_pill".to_string(), unappraised: false },
                        EventEffect::PracticeSkill { skill: SkillId::FurnaceTamer, xp: 24 },
                    ],
                ));
            }
            cs.push(choice(
                "Return the squeaking pill to Master Lu",
                "+55c, +8 local rep, -3 Karma",
                false,
                "",
                false,
                "Master Lu pays gladly while the pill curses your eyebrows from the jar.",
                vec![
                    EventEffect::WalletCopper(55),
                    EventEffect::FactionRep { faction: f.current_faction.clone(), delta: 8 },
                    EventEffect::KarmaDelta(-3),
                ],
            ));
            cs.push(choice(
                "Step aside and let it vault away",
                "+4 Sanity",
                false,
                "",
                false,
                "It springs onto a passing ox-cart wearing a thimble for a hat. Truly, the Jianghu is vast.",
                vec![EventEffect::SanityDelta(4)],
            ));
            (
                "STRANGE ODDITY",
                "A Ginseng-Legged Elixir Hides Inside Your Boot".to_string(),
                format!("A thumb-sized golden pill wearing a thimble sprints from an alley and dives into your boot-cuff:{ep_line}"),
                cs,
            )
        }
        "weird_lantern_moth_merchant" => (
            "STRANGE ODDITY",
            "A Lantern-Moth Peddler Trades in Regrets".to_string(),
            "Three shimmering moths weave a silk awning over the roadside and chatter in antique trade cant, offering to buy one dark thought or sell a dusty trinket.".to_string(),
            vec![
                choice(
                    "Sell 12 Heart Demon for moth-silver dust",
                    "-12 Heart Demon, +40c",
                    true,
                    "",
                    false,
                    "The moths sip your bitter memory like nectar and scatter bright copper coins.",
                    vec![EventEffect::HeartDemonDelta(-12), EventEffect::WalletCopper(40)],
                ),
                choice(
                    "Trade 45c for an unappraised spirit stone",
                    "-45c, +1 unappraised stone",
                    false,
                    "",
                    f.copper < 45,
                    "A fluttering wing presses a warm stone into your palm.",
                    vec![
                        EventEffect::WalletCopper(-45),
                        EventEffect::GiveItem { item_id: "spirit_stone".to_string(), unappraised: true },
                    ],
                ),
                choice(
                    "Wave them off and guard your thoughts",
                    "+3 Sanity",
                    false,
                    "",
                    false,
                    "The lantern glow blinks out, leaving only cool night air.",
                    vec![EventEffect::SanityDelta(3)],
                ),
            ],
        ),
        "weird_talking_milestone" => (
            "ROADSIDE ODDITY",
            "The Mile-Marker Gossips About Passing Cultivators".to_string(),
            "A mossy stone pillar clears its throat as you pass and critiques the footwork of everyone who walked this road today.".to_string(),
            vec![
                choice(
                    "Offer a sip of spirit tea for local secrets",
                    "+18 Qinggong XP, discover ruin",
                    true,
                    "",
                    false,
                    "The stone sighs happily and tells you which ridge hides an open cavern.",
                    vec![EventEffect::PracticeSkill { skill: SkillId::QinggongLightness, xp: 18 }, EventEffect::DiscoverNearestRuin],
                ),
                choice(
                    "Ignore the heckling rock",
                    "+2 Sanity",
                    false,
                    "",
                    false,
                    "You keep a brisk pace as it mutters about 'young people with zero posture'.",
                    vec![EventEffect::SanityDelta(2)],
                ),
            ],
        ),
        "nemesis_teahouse_balcony" => {
            let (nid, nname, nfac, grudge, scar) = f
                .active_nemesis
                .clone()
                .unwrap_or((0, "Rival Blade".to_string(), f.current_faction.clone(), 40, "pale scar".to_string()));
            actor = BoundActor::Nemesis { id: nid, name: nname.clone(), faction: nfac };
            let mut cs = Vec::new();
            if f.active_oath_id.is_some() {
                cs.push(choice(
                    "Exploit your oath loophole and strike first!",
                    "Spawns stunned rival right beside you",
                    true,
                    "[Oath Clause]",
                    false,
                    "You slip through the literal wording of your vow and catch your rival flat-footed!",
                    vec![
                        EventEffect::SpawnNemesis { nemesis_id: nid, stunned_turns: 2 },
                        EventEffect::MutateNemesis { nemesis_id: nid, grudge_delta: 12, reveal_trait: true },
                    ],
                ));
            }
            if f.skill_lv(SkillId::SilverTongue) >= 10 {
                cs.push(choice(
                    "Mock their scar before the gossips",
                    "+15 Grudge, reveal hidden weakness",
                    true,
                    format!("[Tongue Lv.{}]", f.skill_lv(SkillId::SilverTongue)),
                    false,
                    "The whole teahouse laughs! Your rival snaps a teacup and leaks their temper.",
                    vec![
                        EventEffect::MutateNemesis { nemesis_id: nid, grudge_delta: 15, reveal_trait: true },
                        EventEffect::PushTabloidHook {
                            icon: "duel".to_string(),
                            headline: format!("{} publicly humiliates rival {nname} over jasmine tea!", f.player_name),
                        },
                    ],
                ));
            }
            cs.push(choice(
                "Draw steel on the balcony right now!",
                "Spawn rival for an immediate brawl",
                false,
                "",
                false,
                "Tables overturn as cold steel rings across the balcony!",
                vec![EventEffect::SpawnNemesis { nemesis_id: nid, stunned_turns: 0 }],
            ));
            cs.push(choice(
                "Slip out the kitchen and eavesdrop",
                "Avoid fight, reveal 1 rival trait",
                false,
                "",
                false,
                "You slip away unnoticed after overhearing one telling combat habit.",
                vec![EventEffect::MutateNemesis { nemesis_id: nid, grudge_delta: 0, reveal_trait: true }],
            ));
            (
                "NEMESIS COLLISION",
                format!("{nname} Smirks Across the Balcony"),
                format!("Through rising steam, {nname} (Grudge {grudge}) nurses a {scar} and taps a porcelain saucer. \"Well met, junior. Care to settle old accounts here, or crawl out the back?\""),
                cs,
            )
        }
        "nemesis_toll_ambush" => {
            let (nid, nname, nfac, grudge, _) = f
                .active_nemesis
                .clone()
                .unwrap_or((0, "Rival".to_string(), f.current_faction.clone(), 40, String::new()));
            actor = BoundActor::Nemesis { id: nid, name: nname.clone(), faction: nfac };
            (
                "NEMESIS AMBUSH",
                format!("{nname} Blocks the Narrow Pass"),
                format!("A cold blade gleams across the misty path. {nname} (Grudge {grudge}) demands either a toll in face or blood."),
                vec![
                    choice(
                        "Meet them steel-to-steel!",
                        "Spawn rival right on your tile",
                        true,
                        "",
                        false,
                        "Qi explodes through the mist as battle erupts!",
                        vec![EventEffect::SpawnNemesis { nemesis_id: nid, stunned_turns: 0 }],
                    ),
                    choice(
                        "Toss 60c and swallow the insult",
                        "-60c, -12 Grudge",
                        false,
                        "",
                        f.copper < 60,
                        "They sneer, pocket the coin, and step aside for now.",
                        vec![
                            EventEffect::WalletCopper(-60),
                            EventEffect::MutateNemesis { nemesis_id: nid, grudge_delta: -12, reveal_trait: false },
                        ],
                    ),
                    choice(
                        "Veil your aura and backtrack",
                        "+12 Stealth XP, avoid ambush",
                        false,
                        "",
                        false,
                        "You fade into the reeds before they spot your breath.",
                        vec![EventEffect::PracticeSkill { skill: SkillId::BreathStealth, xp: 12 }],
                    ),
                ],
            )
        }
        "lineage_heir_checkpoint" => {
            let (hnid, hname, hreg) = f
                .roaming_heir
                .clone()
                .unwrap_or((0, "Your Heir".to_string(), "Central Plains".to_string()));
            actor = BoundActor::RoamingHeir { npc_id: hnid, name: hname.clone(), region: hreg.clone() };
            let mut cs = Vec::new();
            if f.has_official_title {
                cs.push(choice(
                    "Flash your Imperial Seal and free them",
                    "+12 Clan Rep, heir gifts 45c",
                    true,
                    "[Official Title]",
                    false,
                    "The ferry captain bows pale-faced and releases your heir immediately!",
                    vec![EventEffect::ClanRep(12), EventEffect::WalletCopper(45)],
                ));
            }
            if f.legally_dead {
                cs.push(choice(
                    "Wave your Diyu Death Certificate",
                    "Baffle clerk, free passage, +fame",
                    true,
                    "[Legally Dead]",
                    false,
                    "\"An estate-ghost isn't taxable!\" The clerk drops his brush in panic.",
                    vec![
                        EventEffect::AwardEpithet("legally_deceased_tax_dodger".to_string()),
                        EventEffect::ClanRep(8),
                    ],
                ));
            }
            cs.push(choice(
                "Pay the 80c inspection bond quietly",
                "-80c, +8 Clan Rep",
                false,
                "",
                f.copper < 80,
                "Your heir thanks you warmly and continues onward safely.",
                vec![EventEffect::WalletCopper(-80), EventEffect::ClanRep(8)],
            ));
            cs.push(choice(
                "Scatter the shakedown with drawn steel",
                "Local constable ambush, +16 Clan Rep",
                false,
                "",
                false,
                "Steel flashes at the ferry landing as you stand beside your bloodline!",
                vec![
                    EventEffect::SpawnLocalHostile {
                        preferred_id: "iron_badge_constable".to_string(),
                        name: "Overzealous Ferry Captain".to_string(),
                        hp_pct_of_player: 65,
                    },
                    EventEffect::SettlementHeat(35),
                    EventEffect::ClanRep(16),
                ],
            ));
            (
                "LINEAGE FLASHPOINT",
                format!("Constables Corner Your Heir {hname}"),
                format!("At the border ferry near {hreg}, bannermen surround roaming heir {hname} demanding an 80c transit bond."),
                cs,
            )
        }
        "lineage_bond_crossroads" => {
            let (bt, bs) = f
                .pending_bond_event
                .clone()
                .unwrap_or_else(|| ("Family Matter".to_string(), "A loved one awaits your counsel.".to_string()));
            (
                "COMPANION & LINEAGE",
                bt,
                bs,
                vec![
                    choice(
                        "Dedicate time and gifts generously",
                        "-30c, +12 Clan Rep, +6 Sanity",
                        true,
                        "",
                        f.copper < 30,
                        "Warmth deepens between you and your household.",
                        vec![EventEffect::WalletCopper(-30), EventEffect::ClanRep(12), EventEffect::SanityDelta(6)],
                    ),
                    choice(
                        "Share Dao pointers and steady vows",
                        "+5% stage progress, +6 Karma",
                        false,
                        "",
                        false,
                        "Joint reflection sharpens both your resolves.",
                        vec![EventEffect::CultivationProgressPct(5), EventEffect::KarmaDelta(6)],
                    ),
                    choice(
                        "Send warm word and stay focused on the road",
                        "No cost",
                        false,
                        "",
                        false,
                        "You seal a brief jade note and press onward.",
                        vec![],
                    ),
                ],
            )
        }
        "decree_road_customs" => {
            let mut cs = Vec::new();
            if f.legally_dead {
                cs.push(choice(
                    "Show your Diyu Death Certificate",
                    "Waive all tax legally!",
                    true,
                    "[Legally Dead]",
                    false,
                    "The stunned tax scribe waves you through without taking a single coin.",
                    vec![EventEffect::AwardEpithet("legally_deceased_tax_dodger".to_string())],
                ));
            }
            if f.skill_lv(SkillId::SilverTongue) >= 10 {
                cs.push(choice(
                    "Fast-talk your way past the checkpoint",
                    "Free passage + Silver Tongue XP",
                    true,
                    format!("[Tongue Lv.{}]", f.skill_lv(SkillId::SilverTongue)),
                    false,
                    "Your effortless court etiquette convinces the guards you are an inspection envoy!",
                    vec![EventEffect::PracticeSkill { skill: SkillId::SilverTongue, xp: 20 }],
                ));
            }
            cs.push(choice(
                "Pay the 35c road levy calmly",
                "-35c, +4 local faction rep",
                false,
                "",
                f.copper < 35,
                "The guards stamp your pass and bow politely.",
                vec![
                    EventEffect::WalletCopper(-35),
                    EventEffect::FactionRep { faction: f.current_faction.clone(), delta: 4 },
                ],
            ));
            cs.push(choice(
                "Slip around the barrier off-road",
                "+15 heat risk, +12 Stealth XP",
                false,
                "",
                false,
                "You circle wide through the reeds while lanterns sweep the main road.",
                vec![
                    EventEffect::SettlementHeat(15),
                    EventEffect::PracticeSkill { skill: SkillId::BreathStealth, xp: 12 },
                ],
            ));
            let decree_note = if f.decree == ImperialDecree::None {
                "standing road levy".to_string()
            } else {
                format!("active edict: {}", f.decree.label())
            };
            (
                "ROAD CHECKPOINT",
                format!("Border Patrol Enforces {}", f.current_faction_name),
                format!("Lanterns block the provincial pass under {decree_note}. Guards inspect passing cultivators for coin and seals."),
                cs,
            )
        }
        "debt_yamen_bailiff" => {
            let pay = f.estate_debt.min(200);
            let mut cs = Vec::new();
            if f.legally_dead {
                cs.push(choice(
                    "Claim corpse-tax exemption with Diyu papers",
                    "Wipes 200c estate debt!",
                    true,
                    "[Legally Dead]",
                    false,
                    "The bailiff shrieks as you wave your official death record and flees the alley!",
                    vec![EventEffect::ClearEstateDebt(200)],
                ));
            }
            cs.push(choice(
                format!("Settle {pay}c of estate debt on the spot"),
                format!("-{pay}c, clears debt balance"),
                true,
                "",
                f.copper < pay,
                "The bailiff stamps your ledger PAID with a disappointed sigh.",
                vec![EventEffect::WalletCopper(-(pay as i64)), EventEffect::ClearEstateDebt(pay)],
            ));
            cs.push(choice(
                "Stall with a crooked smirk and bolt",
                "+25 settlement heat, keep your coin",
                false,
                "",
                false,
                "You vault a courtyard wall while debt-notices flutter behind you!",
                vec![EventEffect::SettlementHeat(25)],
            ));
            (
                "DEBT BAILIFF",
                format!("Yamen Bailiff Waves Your {}c Estate Tab", f.estate_debt),
                "A red-sleeved clerk blocks your path clutching a thick bundle of unpaid estate-sale tabs and hammers his bamboo tally against his palm.".to_string(),
                cs,
            )
        }
        "species_hidden_kin_signal" => {
            let sp = f.species;
            actor = BoundActor::SpeciesKin { species: sp, name: format!("{} Scout", sp.label()) };
            (
                "KIN CROSSROADS",
                format!("Secret {} Sign Carved Beside the Well", sp.label()),
                "Three subtle claw-and-jade scratches glint beneath wet moss: a hidden traveler signals for safe passage or trade.".to_string(),
                vec![
                    choice(
                        "Answer the sign and share provisions",
                        "+8 Karma, +6% stage progress",
                        true,
                        format!("[{}]", sp.label()),
                        false,
                        "A shadowed figure nods deeply, sharing a murmured cultivation secret before melting away.",
                        vec![EventEffect::KarmaDelta(8), EventEffect::CultivationProgressPct(6)],
                    ),
                    choice(
                        "Leave a polite stone token and pass by",
                        "+3 Sanity",
                        false,
                        "",
                        false,
                        "Old road courtesy holds; neither side is exposed.",
                        vec![EventEffect::SanityDelta(3)],
                    ),
                ],
            )
        }
        "seclusion_ring_whisper" => (
            "SECLUSION VISION",
            "An Inner Demon Mimics a Gentle Elder's Voice".to_string(),
            format!("Mid-seclusion (Heart Demon {}), a silk-smooth voice offers a dizzying shortcut through your Governing Meridian. Its cadence feels subtly wrong.", f.heart_demon),
            vec![
                choice(
                    "Expose the whisper and refine it into clarity",
                    "-14 Heart Demon, +10% progress, +8 Soul",
                    true,
                    "",
                    false,
                    "Your Mind-Sea rings like bronze; the phantom shatters into pure insight!",
                    vec![
                        EventEffect::HeartDemonDelta(-14),
                        EventEffect::CultivationProgressPct(10),
                        EventEffect::SoulExp(8),
                    ],
                ),
                choice(
                    "Follow the forbidden shortcut anyway",
                    "+18% progress, +12 Heart Demon, -10% HP",
                    false,
                    "",
                    false,
                    "Lightning licks your spine as power floods forward at a bitter price!",
                    vec![
                        EventEffect::CultivationProgressPct(18),
                        EventEffect::HeartDemonDelta(12),
                        EventEffect::PlayerDamagePct(10),
                    ],
                ),
                choice(
                    "Snuff the incense and open your eyes",
                    "-4 Heart Demon, +4 Sanity",
                    false,
                    "",
                    false,
                    "You end seclusion cleanly and steady your breath.",
                    vec![EventEffect::HeartDemonDelta(-4), EventEffect::SanityDelta(4)],
                ),
            ],
        ),
        "seclusion_meridian_resonance" => (
            "SECLUSION INSIGHT",
            "Qi Cycles Lock Into Golden Rhythm".to_string(),
            "During quiet breathing, your pulse aligns effortlessly with underground spirit-veins. You can push body, soul, or calm qi.".to_string(),
            vec![
                choice(
                    "Temper flesh and marrow",
                    "+24 Body Crucible, +6% progress",
                    true,
                    "",
                    false,
                    "Warm iron heat hums through your bones.",
                    vec![EventEffect::BodyExp(24), EventEffect::CultivationProgressPct(6)],
                ),
                choice(
                    "Polish your sea of consciousness",
                    "+20 Soul EXP, +6 Sanity",
                    false,
                    "",
                    false,
                    "Your mind expands clear as autumn frost.",
                    vec![EventEffect::SoulExp(20), EventEffect::SanityDelta(6)],
                ),
            ],
        ),
        "hustle_old_beggar_scam" => (
            "ROADSIDE ROULETTE",
            "A Ragged Old Beggar Flashes Greasy Pamphlets".to_string(),
            "\"Junior! Your forehead shines with heavenly destiny! Pick a supreme art for ten copper before the secret slips back to heaven!\"".to_string(),
            vec![
                choice("Buy the Left Bamboo Scroll (10c)", "Mystery manual roll", true, if f.copper < 10 { "Need 10c" } else { "" }, f.copper < 10, "", vec![EventEffect::DelegateLegacyWacky { kind: WorldEventKind::OldBeggarScam, choice_idx: 0 }]),
                choice("Buy the Middle Oil-Stained Slip (50c)", "Mystery manual roll", false, if f.copper < 50 { "Need 50c" } else { "" }, f.copper < 50, "", vec![EventEffect::DelegateLegacyWacky { kind: WorldEventKind::OldBeggarScam, choice_idx: 1 }]),
                choice("Buy the Right Cracked Jade (200c)", "Mystery manual roll", false, if f.copper < 200 { "Need 200c" } else { "" }, f.copper < 200, "", vec![EventEffect::DelegateLegacyWacky { kind: WorldEventKind::OldBeggarScam, choice_idx: 2 }]),
                choice("Brush past him", "Safe exit", false, "", false, "You tuck your sleeve and move on.", vec![]),
            ],
        ),
        "hustle_haunted_inn" => (
            "NIGHTFALL INN",
            "A Red-Lantern Roadside Inn Appears in the Mist".to_string(),
            "Warm broth drifts from the shutters, though a fresh yellow slip beside the door warns: 'DO NOT LOOK UNDER ROOM 4.'".to_string(),
            vec![
                choice("Check in and face the house rules", "Enter Haunted Inn event", true, "", false, "", vec![EventEffect::DelegateLegacyWacky { kind: WorldEventKind::HauntedInnArrival, choice_idx: 0 }]),
                choice("Camp under the cold pines outside", "Safe exit", false, "", false, "You sleep lightly beneath the pines.", vec![]),
            ],
        ),
        "hustle_tabloid_hawker" => (
            "JIANGHU TABLOID",
            "Newsboy Shouts Fresh Scandal Broadsheets!".to_string(),
            "\"EXTRA! EXTRA! Read who blew up a cauldron, who got dumped, and which sect elder hates rain!\"".to_string(),
            vec![
                choice("Buy the fresh broadsheet (2c)", "Read & archive rumor hooks", true, if f.copper < 2 { "Need 2c" } else { "" }, f.copper < 2, "", vec![EventEffect::DelegateLegacyWacky { kind: WorldEventKind::TabloidHawker, choice_idx: 0 }]),
                choice("Ignore the shouting boy", "Walk on", false, "", false, "You keep walking past the flapping ink sheets.", vec![]),
            ],
        ),
        "hustle_mlm_pitch" => (
            "JIANGHU HUSTLE",
            "A Glowing Daoist Pitches the Ascension Pyramid".to_string(),
            "\"Why grind herbs alone? Buy one Starter Jade Slip and earn daily passive qi from your cousins' cousins!\"".to_string(),
            vec![
                choice("Join the downline pitch! (35c)", "Starter Kit roll", true, if f.copper < 35 { "Need 35c" } else { "" }, f.copper < 35, "", vec![EventEffect::DelegateLegacyWacky { kind: WorldEventKind::MlmPitch, choice_idx: 0 }]),
                choice("Decline with a wry grin", "Safe exit", false, "", false, "You tell him to pitch it to a wild boar.", vec![]),
            ],
        ),
        "hustle_weather_bookie" => (
            "TEAHOUSE BOOKIE",
            "A Rain-Cloaked Bookie Takes Bets on Tomorrow's Sky".to_string(),
            "\"Three-to-one odds on sudden thunder! Even money on clear sun!\"".to_string(),
            vec![
                choice("Bet 20c on Rainstorm (3:1)", "Natural storm payout", true, if f.copper < 20 { "Need 20c" } else { "" }, f.copper < 20, "", vec![EventEffect::DelegateLegacyWacky { kind: WorldEventKind::WeatherBookie, choice_idx: 0 }]),
                choice("Skip the wager", "Walk away", false, "", false, "You save your copper for honest tea.", vec![]),
            ],
        ),
        "hustle_umbrella_frenzy" => (
            "CARTEL OPPORTUNITY",
            "Soaked Nobles Scramble for Rain Gear!".to_string(),
            "Your dry oiled-paper umbrellas and bamboo hats suddenly look like peerless heavenly relics.".to_string(),
            vec![
                choice("Hawk rain gear at 300% markup!", "Cartel jackpot profit", true, "", false, "", vec![EventEffect::DelegateLegacyWacky { kind: WorldEventKind::UmbrellaFrenzy, choice_idx: 0 }]),
                choice("Keep your gear dry", "Walk on", false, "", false, "You keep your own hat squarely on your head.", vec![]),
            ],
        ),
        "sect_spy_signal_smoke" => {
            let (dsid, dname, is_spy) = f
                .sect_disciple
                .clone()
                .unwrap_or((0, "Chen Mufeng".to_string(), false));
            actor = BoundActor::SectDisciple { sid: dsid, name: dname.clone(), is_spy };
            (
                "SECT CRISIS · STAGE 1/2",
                format!("Blue Signal-Smoke Behind the Herb Terrace ({dname})"),
                format!("Under dense mist, patrol guards spot {dname} loitering near the outer protective array node with a half-unsealed jade message-bird."),
                vec![
                    choice(
                        "Invert the array node for a counter-sting",
                        "Stage 2 ambush, +120 stones potential",
                        true,
                        "[Sect Command]",
                        false,
                        format!("You quietly feed false patrol routes into {dname}'s message-bird!"),
                        vec![EventEffect::ScheduleChain(ScheduledChainEvent {
                            chain_id: "sect_spy_counter_sting".to_string(),
                            stage: 2,
                            total_stages: 2,
                            earliest_day: f.day + 2,
                            required_context: Some(EventTriggerContext::SectColony),
                            target_site_id: None,
                            actor: actor.clone(),
                            twist: twist.clone(),
                            immediate: false,
                        })],
                    ),
                    choice(
                        "Detain and inspect calmly",
                        "+10 Array Integrity, +8 Prestige",
                        false,
                        "",
                        false,
                        "Your elders inspect the seals promptly and patch two weak nodes.",
                        vec![EventEffect::SectResources { stones: 0, herbs: 0, array_delta: 10, prestige_delta: 8 }],
                    ),
                    choice(
                        "Ignore to keep outer courtyard calm",
                        "-10 Array Integrity",
                        false,
                        "",
                        false,
                        "Unchecked whispers cost your protective array some stability.",
                        vec![EventEffect::SectResources { stones: 0, herbs: 0, array_delta: -10, prestige_delta: 0 }],
                    ),
                ],
            )
        }
        "sect_spy_counter_sting" => (
            "SECT CRISIS · STAGE 2/2",
            "Rival Scouts Walk Straight Into Your Inverted Array!".to_string(),
            "Two masked riders drop through the decoy gap expecting slumbering outer guards and slam straight into your glowing defensive net.".to_string(),
            vec![
                choice(
                    "Claim their confiscated supply packs",
                    "+120 Sect Stones, +15 herbs, +16 Prestige",
                    true,
                    "[Stage 2]",
                    false,
                    "A textbook Mountain-Gate counter-sting fills your sect treasury!",
                    vec![EventEffect::SectResources { stones: 120, herbs: 15, array_delta: 5, prestige_delta: 16 }],
                ),
            ],
        ),
        "sect_petition_traveler" => (
            "SECT GATE PETITION",
            "A Wounded Alchemist Begs Shelter at Your Gate".to_string(),
            "Clutching a cracked bronze tripod, the traveler promises rare herb notes in exchange for refuge from mountain bandits.".to_string(),
            vec![
                choice(
                    "Grant sanctuary and share herbs",
                    "+14 Prestige, +8 herbs, +8 Karma",
                    true,
                    "",
                    false,
                    "Your gate's mercy spreads warmly across neighboring valleys!",
                    vec![
                        EventEffect::SectResources { stones: 0, herbs: 8, array_delta: 0, prestige_delta: 14 },
                        EventEffect::KarmaDelta(8),
                    ],
                ),
                choice(
                    "Charge 40 spirit-stone entry fee",
                    "+40 Sect Stones, -4 Prestige",
                    false,
                    "",
                    false,
                    "The alchemist pays stiffly and bows once before entering.",
                    vec![EventEffect::SectResources { stones: 40, herbs: 0, array_delta: 0, prestige_delta: -4 }],
                ),
                choice(
                    "Turn them away politely",
                    "No risk",
                    false,
                    "",
                    false,
                    "The gate seals remain quiet for tonight.",
                    vec![],
                ),
            ],
        ),
        "heaven_irs_tax_auditor" => (
            "CELESTIAL BUREAUCRACY",
            "Ascension-Bureau Auditor Waves a Jade Ledger".to_string(),
            "A pristine clerk descending on cloud-slippers cites Statute 419: 'Newly ascended immortals owe back-taxes on mortal lightning absorbed.'".to_string(),
            vec![
                choice(
                    "Pay 90c processing fee gracefully",
                    "-90c, +6 Karma",
                    true,
                    "",
                    f.copper < 90,
                    "The auditor stamps your jade slip 'COMPLIANT' and floats away.",
                    vec![EventEffect::WalletCopper(-90), EventEffect::KarmaDelta(6)],
                ),
                choice(
                    "Contest the clause using past-life statutes",
                    "+8% progress, +12 Sanity",
                    false,
                    "[Upper Realm]",
                    false,
                    "Caught off-guard by your legal nitpicking, the clerk adjourns for thirty celestial years!",
                    vec![EventEffect::CultivationProgressPct(8), EventEffect::SanityDelta(12)],
                ),
            ],
        ),
        "heaven_weasel_prayer_vision" => (
            "FAITH VISION",
            "A Mortal Shrine Echoes With a Weasel Fake-God!".to_string(),
            "Incense smoke curls upward showing a plump Weasel-Yao posing on your mortal altar collecting buns under your name.".to_string(),
            vec![
                choice(
                    "Franchise the shrine for 40% tribute",
                    "+120c, +8% stage progress, -4 Karma",
                    true,
                    "",
                    false,
                    "The terrified weasel squeaks gratefully and ships you crisp incense silver!",
                    vec![EventEffect::WalletCopper(120), EventEffect::CultivationProgressPct(8), EventEffect::KarmaDelta(-4)],
                ),
                choice(
                    "Project a stern warning bolt",
                    "+14 Karma, +4% stage progress",
                    false,
                    "",
                    false,
                    "The imposter drops the stolen buns and flees through the rafters!",
                    vec![EventEffect::KarmaDelta(14), EventEffect::CultivationProgressPct(4)],
                ),
            ],
        ),
        "qiyu_wandering_talisman_peddler" => (
            "QIYU PEDDLER",
            "A Soot-Stained Scribe Sells Thunder-Insurance Slips".to_string(),
            "Beneath a patched umbrella, an old talisman master offers a fresh earth-grounding ward at road discount before the next storm gathers.".to_string(),
            vec![
                choice(
                    "Buy the discounted Earth-Grounding Talisman (110c)",
                    "-110c, +1 Tribulation Insurance T1",
                    true,
                    "",
                    f.copper < 110,
                    "You tuck the warm cinnabar slip safely inside your lapel.",
                    vec![
                        EventEffect::WalletCopper(-110),
                        EventEffect::GiveItem { item_id: "earth_grounding_ward_talisman".to_string(), unappraised: false },
                    ],
                ),
                choice(
                    "Trade tea for thunder-ink brush pointers",
                    "+24 Inscription XP, +6% stage progress",
                    false,
                    "",
                    false,
                    "His cracked fingers trace a stroke that unlocks half a dozen seal shortcuts.",
                    vec![
                        EventEffect::PracticeSkill { skill: SkillId::TalismanInscription, xp: 24 },
                        EventEffect::CultivationProgressPct(6),
                    ],
                ),
            ],
        ),
        "weird_mirror_puddle_double" => {
            let mut cs = Vec::new();
            if f.skill_lv(SkillId::Appraisal) >= 8 {
                cs.push(choice(
                    "Inspect the ripple seam calmly",
                    "+22 Appraisal XP, -8 Heart Demon",
                    true,
                    format!("[Appraisal Lv.{}]", f.skill_lv(SkillId::Appraisal)),
                    false,
                    "You spot the inverted moon-rune hiding beneath the puddle and shatter its glamour.",
                    vec![
                        EventEffect::PracticeSkill { skill: SkillId::Appraisal, xp: 22 },
                        EventEffect::HeartDemonDelta(-8),
                    ],
                ));
            }
            cs.push(choice(
                "Trade one bitter memory with your reflection",
                "+28 Soul EXP, +4 Heart Demon",
                false,
                "",
                false,
                "Your double smiles a heartbeat late, lifts a stray shadow from your brow, and sinks away.",
                vec![EventEffect::SoulExp(28), EventEffect::HeartDemonDelta(4)],
            ));
            cs.push(choice(
                "Step squarely through the puddle",
                "+4 Sanity",
                false,
                "",
                false,
                "Only cold mud splashes your boots. You feel stubbornly solid.",
                vec![EventEffect::SanityDelta(4)],
            ));
            (
                "STRANGE ODDITY",
                "Your Reflection Refuses to Blink in a Roadside Puddle".to_string(),
                "Even after you step back from the rainwater pool, your mirror-self tilts its head, raises two fingers, and offers to barter a memory.".to_string(),
                cs,
            )
        }
        "hustle_counterfeit_jade_ring" => {
            let mut cs = Vec::new();
            if f.skill_lv(SkillId::Appraisal) >= 8 {
                cs.push(choice(
                    "Expose the glass-dye trick publicly",
                    "+12 Local Rep, +20 Appraisal XP",
                    true,
                    format!("[Appraisal Lv.{}]", f.skill_lv(SkillId::Appraisal)),
                    false,
                    "The 'heir' drops his silk tray and sprints into the crowd while locals cheer!",
                    vec![
                        EventEffect::FactionRep { faction: f.current_faction.clone(), delta: 12 },
                        EventEffect::PracticeSkill { skill: SkillId::Appraisal, xp: 20 },
                    ],
                ));
            }
            cs.push(choice(
                "Gamble 40c on the jade band",
                "-40c, +1 unappraised spirit stone",
                false,
                "",
                f.copper < 40,
                "You slip the heavy stone into your sleeve before anyone checks twice.",
                vec![
                    EventEffect::WalletCopper(-40),
                    EventEffect::GiveItem { item_id: "spirit_stone".to_string(), unappraised: true },
                ],
            ));
            cs.push(choice(
                "Laugh and keep walking",
                "Safe exit",
                false,
                "",
                false,
                "You nod politely at the theatrical weeping and continue onward.",
                vec![],
            ));
            (
                "JIANGHU HUSTLE",
                "A Weeping 'Disgraced Heir' Hawks Glowing Jade".to_string(),
                "Wrapped in borrowed brocade, a frantic youth waves a warm green band claiming it belonged to his grand-aunt's secret sect.".to_string(),
                cs,
            )
        }
        "decree_spirit_vein_surveyor" => (
            "GEOMANCY SURVEY",
            "An Imperial Geomancer Charts Hidden Earth-Veins".to_string(),
            "Bronze compass spinning wildly, a mud-spattered surveyor offers to trade ley-line readings for road rations or silver.".to_string(),
            vec![
                choice(
                    "Pay 50c for his annotated valley chart",
                    "-50c, discover nearby ruin, +6% progress",
                    true,
                    "",
                    f.copper < 50,
                    "He taps two ridges on your Atlas where dormant veins breathe softly.",
                    vec![
                        EventEffect::WalletCopper(-50),
                        EventEffect::DiscoverNearestRuin,
                        EventEffect::CultivationProgressPct(6),
                    ],
                ),
                choice(
                    "Share quiet spirit-sense observations",
                    "+35c stipend, +6 Local Rep",
                    false,
                    "",
                    false,
                    "Impressed by your steady reading, he marks your ledger for official coin.",
                    vec![
                        EventEffect::WalletCopper(35),
                        EventEffect::FactionRep { faction: f.current_faction.clone(), delta: 6 },
                    ],
                ),
            ],
        ),
        "qiyu_sealed_pill_cauldron" => {
            let mut cs = Vec::new();
            if f.skill_lv(SkillId::FurnaceTamer) >= 8 {
                cs.push(choice(
                    "Bleed pressure smoothly through the lid vents",
                    "+Qi Gathering Pill, +24 Furnace XP",
                    true,
                    format!("[Furnace Lv.{}]", f.skill_lv(SkillId::FurnaceTamer)),
                    false,
                    "Fragrant mist coils upward as a spotless pill rolls cleanly into your palm!",
                    vec![
                        EventEffect::GiveItem { item_id: "qi_gathering_pill".to_string(), unappraised: false },
                        EventEffect::PracticeSkill { skill: SkillId::FurnaceTamer, xp: 24 },
                    ],
                ));
            }
            cs.push(choice(
                "Crack the bronze clasp with brute force",
                "+10% progress, -8% HP backlash",
                false,
                "",
                false,
                "Ancient furnace steam blasts your sleeve while medicinal qi surges down your throat!",
                vec![EventEffect::CultivationProgressPct(10), EventEffect::PlayerDamagePct(8)],
            ));
            cs.push(choice(
                "Leave the relic cooled and sealed",
                "+4 Sanity",
                false,
                "",
                false,
                "You back off cleanly before waking any lurking dust-spirits.",
                vec![EventEffect::SanityDelta(4)],
            ));
            (
                "SECRET REALM QIYU",
                "A Warm Sealed Pill-Tripod Hums Inside the Alcove".to_string(),
                "Centuries after its owner vanished, faint ember-runes still pulse underneath a dust-caked bronze cauldron.".to_string(),
                cs,
            )
        }
        "weird_echoing_bone_chime" => (
            "RUIN ODDITY",
            "Stalactite Chimes Hum in Exact Meridian Pitch".to_string(),
            "Water dripping onto calcified chime-bones plays a piercing triad that rattles both bone marrow and dantian rhythm.".to_string(),
            vec![
                choice(
                    "Steady your ribs against the thunder note",
                    "+24 Thunder Marrow XP, +16 Body Exp",
                    true,
                    "",
                    false,
                    "Every strike rings through your marrow cleanly, hardening your frame.",
                    vec![
                        EventEffect::PracticeSkill { skill: SkillId::ThunderMarrow, xp: 24 },
                        EventEffect::BodyExp(16),
                    ],
                ),
                choice(
                    "Trace the soft undertone for qi flow",
                    "+22 Qi Control XP, +6% progress",
                    false,
                    "",
                    false,
                    "Your breathing falls effortlessly in step with the cavern echo.",
                    vec![
                        EventEffect::PracticeSkill { skill: SkillId::QiControl, xp: 22 },
                        EventEffect::CultivationProgressPct(6),
                    ],
                ),
            ],
        ),
        "qiyu_rival_expedition_parley" => (
            "EXPEDITION PARLEY",
            "A Rival Scout Raises a Jade Truce-Lantern".to_string(),
            "Across the stone span, a bruised disciple waves an unlit signal flare: \"Split the side-maps and nobody feeds the floor boss tonight.\"".to_string(),
            vec![
                choice(
                    "Swap map sketches in good faith",
                    "Discover ruin, +10 Local Rep",
                    true,
                    "",
                    false,
                    "Both sides mark safe passages and back away quietly.",
                    vec![
                        EventEffect::DiscoverNearestRuin,
                        EventEffect::FactionRep { faction: f.current_faction.clone(), delta: 10 },
                    ],
                ),
                choice(
                    "Demand their coin pouch at blade-point",
                    "+85c, rival ambush, -6 Karma",
                    false,
                    "",
                    false,
                    "Steel flashes beside the brazier as their partner leaps from behind a pillar!",
                    vec![
                        EventEffect::WalletCopper(85),
                        EventEffect::KarmaDelta(-6),
                        EventEffect::SpawnLocalHostile {
                            preferred_id: "jackal_bandit".to_string(),
                            name: "Rival Expedition Guard".to_string(),
                            hp_pct_of_player: 65,
                        },
                    ],
                ),
            ],
        ),
        "seclusion_thunder_omen_dream" => (
            "SECLUSION OMEN",
            "Violet Cloud-Rings Circle Your Dreaming Self".to_string(),
            "Between breaths, you dream of standing beneath an upside-down sea of silent silver lightning testing your spine.".to_string(),
            vec![
                choice(
                    "Endure the dream-bolt calmly",
                    "+26 Thunder Marrow XP, -10 Heart Demon",
                    true,
                    "",
                    false,
                    "You wake smelling faintly of ozone, steady as weathered stone.",
                    vec![
                        EventEffect::PracticeSkill { skill: SkillId::ThunderMarrow, xp: 26 },
                        EventEffect::HeartDemonDelta(-10),
                    ],
                ),
                choice(
                    "Drink the falling arc raw",
                    "+12% stage progress, +6 Heart Demon",
                    false,
                    "",
                    false,
                    "White heat blasts straight through your meridians before fading into static.",
                    vec![EventEffect::CultivationProgressPct(12), EventEffect::HeartDemonDelta(6)],
                ),
            ],
        ),
        "seclusion_vein_echo_clarity" => (
            "SECLUSION INSIGHT",
            "Deep Earth-Pulse Answers Your Breathing Mat".to_string(),
            "Far beneath the flagstones, an ancient mineral pulse rises in warm silver waves directly beneath your dantian.".to_string(),
            vec![
                choice(
                    "Condense a stray pocket of essence",
                    "+1 Spirit Stone, +6% progress",
                    true,
                    "",
                    false,
                    "By dawn a warm thumb-sized spirit stone rests quietly beside your knee.",
                    vec![
                        EventEffect::GiveItem { item_id: "spirit_stone".to_string(), unappraised: false },
                        EventEffect::CultivationProgressPct(6),
                    ],
                ),
                choice(
                    "Channel the pulse into sword-sinew",
                    "+22 Swordplay XP, +18 Body Exp",
                    false,
                    "",
                    false,
                    "Your wrist and shoulder hum with clean metallic resonance.",
                    vec![
                        EventEffect::PracticeSkill { skill: SkillId::Swordplay, xp: 22 },
                        EventEffect::BodyExp(18),
                    ],
                ),
            ],
        ),
        "sect_elder_stove_explosion" => {
            let mut cs = Vec::new();
            if f.skill_lv(SkillId::FurnaceTamer) >= 8 {
                cs.push(choice(
                    "Cool the slag core and salvage intact herbs",
                    "+18 herbs, +12 Prestige",
                    true,
                    format!("[Furnace Lv.{}]", f.skill_lv(SkillId::FurnaceTamer)),
                    false,
                    "Disciples erupt in applause as you pull unburnt stems straight from the smoke!",
                    vec![
                        EventEffect::SectResources { stones: 0, herbs: 18, array_delta: 0, prestige_delta: 12 },
                        EventEffect::PracticeSkill { skill: SkillId::FurnaceTamer, xp: 18 },
                    ],
                ));
            }
            cs.push(choice(
                "Fund fresh tiles from the treasury (35 stones)",
                "-35 Sect Stones, +10 Prestige, +4 Array",
                false,
                "",
                false,
                "The roof is patched cleanly before dusk, boosting courtyard morale.",
                vec![EventEffect::SectResources { stones: -35, herbs: 0, array_delta: 4, prestige_delta: 10 }],
            ));
            cs.push(choice(
                "Dock the negligent elder's stipend",
                "+25 Sect Stones, -6 Prestige",
                false,
                "",
                false,
                "The hall stays quiet, though soot clings to everyone's eyebrows all week.",
                vec![EventEffect::SectResources { stones: 25, herbs: 0, array_delta: 0, prestige_delta: -6 }],
            ));
            (
                "SECT MISHAP",
                "Pill Hall Roof Launches Into the Bamboo Grove".to_string(),
                "A violet mushroom cloud blooms over the alchemy courtyard; sheepish elders sweep scorched jujubes off the walkway.".to_string(),
                cs,
            )
        }
        "sect_visiting_sword_envoy" => {
            let mut cs = Vec::new();
            if f.skill_lv(SkillId::Swordplay) >= 10 {
                cs.push(choice(
                    "Answer with a three-move pointer duel",
                    "+22 Prestige, +65 Sect Stones",
                    true,
                    format!("[Swordplay Lv.{}]", f.skill_lv(SkillId::Swordplay)),
                    false,
                    "The envoy cups his fists grinning warmly and leaves a rich gift chest at the gate!",
                    vec![
                        EventEffect::SectResources { stones: 65, herbs: 0, array_delta: 4, prestige_delta: 22 },
                        EventEffect::PracticeSkill { skill: SkillId::Swordplay, xp: 24 },
                    ],
                ));
            }
            cs.push(choice(
                "Host an unhurried cloud-tea reception",
                "+12 Prestige, +6 Karma",
                false,
                "",
                false,
                "Courteous hospitality softens sharp pride without risking a cracked courtyard.",
                vec![
                    EventEffect::SectResources { stones: 0, herbs: 0, array_delta: 0, prestige_delta: 12 },
                    EventEffect::KarmaDelta(6),
                ],
            ));
            cs.push(choice(
                "Send outer disciples to stall respectfully",
                "-4 Prestige",
                false,
                "",
                false,
                "The envoy departs muttering about cautious mountain manners.",
                vec![EventEffect::SectResources { stones: 0, herbs: 0, array_delta: 0, prestige_delta: -4 }],
            ));
            (
                "SECT CHALLENGE",
                "A Proud Sword-Pavilion Envoy Knocks at the Gate".to_string(),
                "Bearing a lacquered bamboo case, the visiting cultivator bows stiffly and asks whether your hall keeps worthy blades.".to_string(),
                cs,
            )
        }
        "heaven_star_ferry_smuggler" => (
            "CELESTIAL FERRY",
            "A Lantern-Barge Smuggler Whispers Across Star-Mist".to_string(),
            "Under cover of drifting cloud-banks, an unscheduled ferryman trades high-grade astral stones for mortal rumors and discreet coin.".to_string(),
            vec![
                choice(
                    "Swap mortal tabloid ink for a High Spirit Stone",
                    "+1 High Spirit Stone, +6% progress",
                    true,
                    "[Upper Realm]",
                    false,
                    "Even immortals secretly love mortal gossip; he tosses a gleaming stone onto your deck.",
                    vec![
                        EventEffect::GiveItem { item_id: "high_spirit_stone".to_string(), unappraised: false },
                        EventEffect::CultivationProgressPct(6),
                    ],
                ),
                choice(
                    "Report the unlogged ferry to Court clerks",
                    "+16 Karma, +90c bounty",
                    false,
                    "",
                    false,
                    "A cloud-stamp flashes overhead and the bounty ledger chimes immediately.",
                    vec![EventEffect::KarmaDelta(16), EventEffect::WalletCopper(90)],
                ),
            ],
        ),
        _ => (
            "DIYU TRANSIT",
            "A Sleepless Hell-Clerk Offers a Paperwork Shortcut".to_string(),
            "Surrounded by floating ledgers along the Yellow Springs, an exhausted clerk whispers: 'Stamp two forms and I'll misfile your return-gate delay.'".to_string(),
            vec![
                choice(
                    "Slip 25c under his inkstone",
                    "-25c, +8% Soul progress",
                    true,
                    "",
                    f.copper < 25,
                    "Two swift brush-strokes vanish your name from the slow queue!",
                    vec![EventEffect::WalletCopper(-25), EventEffect::SoulExp(18)],
                ),
                choice(
                    "Walk the iron hall honestly",
                    "+6 Karma",
                    false,
                    "",
                    false,
                    "Even Yama's judges respect stubborn spine.",
                    vec![EventEffect::KarmaDelta(6)],
                ),
            ],
        ),
    };

    let (choices, outcomes): (Vec<WorldEventChoice>, Vec<ResolvedChoiceOutcome>) = pairs.into_iter().unzip();
    let body = match twist.flavor_line() {
        Some(fl) => format!("{body} {fl}"),
        None => body,
    };
    let actor_tag = match &actor {
        BoundActor::None => String::new(),
        BoundActor::Nemesis { name, .. } => format!("Rival: {name}{twist_suffix}"),
        BoundActor::RoamingHeir { name, region, .. } => format!("Heir: {name} ({region}){twist_suffix}"),
        BoundActor::SectDisciple { name, .. } => format!("Disciple: {name}{twist_suffix}"),
        BoundActor::HistoricalFigure { name, sect_name, .. } => format!("Trace: {name} ({sect_name}){twist_suffix}"),
        BoundActor::LocalFaction { faction_name, .. } => format!("{faction_name}{twist_suffix}"),
        BoundActor::SpeciesKin { name, .. } => format!("{name}{twist_suffix}"),
        BoundActor::Stranger { name, role } => format!("{name}, {role}{twist_suffix}"),
    };
    let ev = PendingWorldEvent {
        id: event_id,
        kind: WorldEventKind::Procedural,
        badge: badge.to_string(),
        title,
        body,
        choices,
        rarity: rarity.as_str().to_string(),
        actor_tag,
        chain_progress: if bp_id.ends_with("remnant") || bp_id.ends_with("counter_sting") {
            "STAGE 2/2".to_string()
        } else {
            String::new()
        },
        blueprint_id: bp_id.to_string(),
        outcomes,
    };
    (ev, actor)
}

/// Roll and queue a deterministic procedural world event for `ctx`.
/// Honors anti-spam 5-day budget, drought pity escalator, 3-layer dedup, and combat/tutorial guards.
pub fn maybe_trigger_proc_event(world: &mut World, ctx: EventTriggerContext) -> bool {
    if world.get_resource::<WackyMiniState>().is_none() {
        world.insert_resource(WackyMiniState::default());
    }
    if world.get_resource::<ProcEventState>().is_none() {
        world.insert_resource(ProcEventState::default());
    }
    if world.resource::<WackyMiniState>().pending_event.is_some() {
        return false;
    }
    // Tutorial guard: only block when actively running a tutorial chapter!
    if world
        .get_resource::<crate::tutorial::TutorialState>()
        .is_some_and(|t| t.active && !t.completed && t.chapter > 0 && t.chapter <= 15)
    {
        return false;
    }
    // Respect Diyu context strictly.
    let in_diyu = world
        .get_resource::<crate::continuity::DiyuContinuityState>()
        .is_some_and(|d| d.in_diyu_trial);
    if in_diyu && ctx != EventTriggerContext::DiyuUnderworld {
        return false;
    }
    if !in_diyu && ctx == EventTriggerContext::DiyuUnderworld {
        return false;
    }
    // Block non-sect popups while controlling CommanderCursor.
    let is_commander = world
        .iter_entities()
        .any(|er| er.contains::<crate::sect::CommanderCursor>());
    if is_commander && ctx != EventTriggerContext::SectColony {
        return false;
    }

    let Some(facts) = WorldFactSheet::extract(world) else {
        return false;
    };
    let player = world
        .iter_entities()
        .find(|e| e.contains::<DirectPlayerControl>() && e.get::<Dead>().is_none())
        .map(|e| e.id());
    if let Some(pe) = player
        && let Some(ppos) = world.get::<GridPos>(pe).copied()
    {
        let in_danger = world.iter_entities().any(|er| {
            er.id() != pe
                && er.get::<Dead>().is_none()
                && er.contains::<HostileAi>()
                && er.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 6)
        });
        if in_danger {
            return false;
        }
    }

    // Check due scheduled chain continuations first (exempt from 5-day rolling cap).
    let due_chain_idx = world
        .resource::<ProcEventState>()
        .scheduled_chains
        .iter()
        .position(|ch| {
            facts.day >= ch.earliest_day
                && (ch.required_context.is_none() || ch.required_context == Some(ctx))
                && (ch.target_site_id.is_none() || ch.target_site_id == Some(facts.current_site_id))
        });
    if let Some(idx) = due_chain_idx {
        let ch = world.resource_mut::<ProcEventState>().scheduled_chains.remove(idx);
        let ev_id = {
            let mut wm = world.resource_mut::<WackyMiniState>();
            wm.next_event_id = wm.next_event_id.saturating_add(1).max(1);
            wm.next_event_id
        };
        let (ev, _) = build_event(ev_id, &ch.chain_id, EventRarity::FatedQiyu, &facts, ch.twist);
        world.resource_mut::<WackyMiniState>().pending_event = Some(ev);
        if let Some(pe) = player
            && let Some(mut at) = world.get_mut::<crate::components::AutoTravel>(pe)
        {
            at.0 = None;
        }
        return true;
    }

    // Anti-spam pacing & drought pity check.
    let (steps, drought, last_day, last_tea, last_sec, last_sect, recent_5d_count, diyu_done) = {
        let mut ps = world.resource_mut::<ProcEventState>();
        ps.steps_since_event = ps.steps_since_event.saturating_add(1);
        ps.recent_event_days.retain(|&d| facts.day.saturating_sub(d) < 5);
        (
            ps.steps_since_event,
            ps.drought_misses,
            ps.last_event_day,
            ps.last_teahouse_event_day,
            ps.last_seclusion_event_day,
            ps.last_sect_event_day,
            ps.recent_event_days.len(),
            ps.diyu_event_fired_this_run,
        )
    };
    let exempt_budget = ctx == EventTriggerContext::TeahouseVisit;
    if !exempt_budget && recent_5d_count >= 2 {
        return false;
    }
    let base_pct = match ctx {
        EventTriggerContext::RoadTravel => {
            if steps < 18 && !(last_day == 0 && steps >= 1) {
                return false;
            }
            28u32
        }
        EventTriggerContext::SettlementStroll => {
            if steps < 20 || (facts.day <= last_day && last_day > 0) {
                return false;
            }
            24u32
        }
        EventTriggerContext::TeahouseVisit => {
            if facts.day <= last_tea && last_tea > 0 {
                return false;
            }
            70u32
        }
        EventTriggerContext::DungeonSecretRealm => 30u32,
        EventTriggerContext::MeditationSeclusionCamp => {
            if facts.day < last_sec.saturating_add(4) && last_sec > 0 {
                return false;
            }
            28u32
        }
        EventTriggerContext::SectColony => {
            if facts.day < last_sect.saturating_add(5) && last_sect > 0 {
                return false;
            }
            38u32
        }
        EventTriggerContext::UpperContinentsHeaven => {
            if steps < 16 {
                return false;
            }
            32u32
        }
        EventTriggerContext::DiyuUnderworld => {
            if diyu_done {
                return false;
            }
            60u32
        }
    };
    let roll_counter = {
        let mut ps = world.resource_mut::<ProcEventState>();
        ps.roll_counter = ps.roll_counter.wrapping_add(1);
        ps.roll_counter
    };
    let mut rng = SimRng::derive(
        facts.seed ^ roll_counter.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (facts.day as u64),
        streams::PROC_EVENTS,
    );
    let eff_pct = (base_pct + drought as u32 * 4).min(68);
    if !rng.chance(eff_pct) {
        let mut ps = world.resource_mut::<ProcEventState>();
        ps.drought_misses = ps.drought_misses.saturating_add(1);
        return false;
    }

    // Weighted selection with 3-layer dedup (14-day blueprint repeat cooldown, recent 16 blueprints, recent 3 families, 10-day actor cooldown).
    let ps_snap = world.resource::<ProcEventState>().clone();
    let mut fresh_weighted: Vec<(&BlueprintMeta, u32)> = Vec::new();
    let mut recycled_weighted: Vec<(&BlueprintMeta, u32)> = Vec::new();
    for bp in CATALOG {
        let elig = blueprint_eligible(bp.id, ctx, &facts);
        if elig == 0 {
            continue;
        }
        if ps_snap
            .blueprint_cooldowns
            .get(bp.id)
            .is_some_and(|&d| facts.day < d.saturating_add(14))
        {
            continue;
        }
        let mut w = (bp.base_weight + elig) / 2;
        if ps_snap.recent_families.iter().rev().take(3).any(|&fam| fam == bp.family) {
            w = (w * 15 / 100).max(1);
        }
        // Subtle Bagua hexagram resonance.
        if (facts.bagua_hex == 1 && bp.family == EventFamily::XianxiaQiyu)
            || (facts.bagua_hex == 5 && bp.family == EventFamily::NemesisCollision)
        {
            w = w * 140 / 100;
        }
        if ps_snap.recent_blueprints.iter().any(|b| b == bp.id) {
            recycled_weighted.push((bp, (w / 4).max(1)));
        } else {
            fresh_weighted.push((bp, w));
        }
    }
    let mut weighted = if !fresh_weighted.is_empty() {
        fresh_weighted
    } else {
        recycled_weighted
    };
    if weighted.is_empty() {
        return false;
    }
    let twist = pick_twist(&facts, &mut rng);
    let ev_id = {
        let mut wm = world.resource_mut::<WackyMiniState>();
        wm.next_event_id = wm.next_event_id.saturating_add(1).max(1);
        wm.next_event_id
    };
    let mut picked: Option<(&BlueprintMeta, PendingWorldEvent, BoundActor)> = None;
    for _attempt in 0..weighted.len().min(6) {
        let Some((cand_bp, _)) = rng.pick_weighted(&weighted, |(_, w)| *w).copied() else {
            break;
        };
        let (cand_ev, cand_actor) = build_event(ev_id, cand_bp.id, cand_bp.rarity, &facts, twist.clone());
        let cd_key = format!("{}:{}", cand_bp.id, cand_actor.key());
        let on_cooldown = ps_snap
            .actor_cooldowns
            .get(&cd_key)
            .is_some_and(|&d| facts.day < d.saturating_add(10));
        if !on_cooldown {
            picked = Some((cand_bp, cand_ev, cand_actor));
            break;
        }
        weighted.retain(|(b, _)| b.id != cand_bp.id);
    }
    let Some((chosen_bp, ev, actor)) = picked else {
        return false;
    };

    {
        let mut ps = world.resource_mut::<ProcEventState>();
        ps.drought_misses = 0;
        ps.steps_since_event = 0;
        ps.last_event_day = facts.day;
        ps.total_events_generated = ps.total_events_generated.saturating_add(1);
        if !exempt_budget {
            ps.recent_event_days.push(facts.day);
            if ps.recent_event_days.len() > 5 {
                ps.recent_event_days.remove(0);
            }
        }
        match ctx {
            EventTriggerContext::TeahouseVisit => ps.last_teahouse_event_day = facts.day,
            EventTriggerContext::MeditationSeclusionCamp => ps.last_seclusion_event_day = facts.day,
            EventTriggerContext::SectColony => ps.last_sect_event_day = facts.day,
            EventTriggerContext::DiyuUnderworld => ps.diyu_event_fired_this_run = true,
            _ => {}
        }
        ps.recent_blueprints.push(chosen_bp.id.to_string());
        if ps.recent_blueprints.len() > 16 {
            ps.recent_blueprints.remove(0);
        }
        ps.recent_families.push(chosen_bp.family);
        if ps.recent_families.len() > 3 {
            ps.recent_families.remove(0);
        }
        ps.actor_cooldowns
            .insert(format!("{}:{}", chosen_bp.id, actor.key()), facts.day);
        ps.blueprint_cooldowns
            .insert(chosen_bp.id.to_string(), facts.day);
    }
    world.resource_mut::<WackyMiniState>().last_organic_event_day = facts.day;
    world.resource_mut::<WackyMiniState>().pending_event = Some(ev);
    if let Some(pe) = player
        && let Some(mut at) = world.get_mut::<crate::components::AutoTravel>(pe)
    {
        at.0 = None;
    }
    true
}

/// Apply typed systemic effects from a resolved procedural event choice.
pub fn resolve_proc_event(sim: &mut Simulation, ev: &PendingWorldEvent, choice_idx: u8) -> Result<String, String> {
    let idx = choice_idx as usize;
    let outcome = ev
        .outcomes
        .get(idx)
        .ok_or("Invalid procedural encounter choice.")?
        .clone();
    if ev.choices.get(idx).is_some_and(|c| c.disabled) {
        return Err("That option is currently locked.".to_string());
    }
    let player = sim.player().ok_or("No active protagonist.")?;
    let ppos = sim.player_pos().unwrap_or(GridPos::new(10, 10));
    let mut notes = Vec::new();
    if !outcome.result_text.is_empty() {
        notes.push(outcome.result_text);
    }

    for eff in outcome.effects {
        match eff {
            EventEffect::WalletCopper(delta) => {
                if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
                    if delta >= 0 {
                        w.receive_copper_value(delta as u64);
                    } else {
                        let _ = w.pay_copper_value((-delta) as u64);
                    }
                }
            }
            EventEffect::CultivationProgressPct(pct) => {
                let req = sim
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|c| sim.content().realms.get(&c.realm))
                    .map_or(80, |r| r.progress_per_stage);
                let gain = (req * pct / 100).max(8);
                if crate::cultivation::can_progress(sim.world(), player) {
                    crate::cultivation::add_progress(sim.world_mut(), player, gain);
                }
            }
            EventEffect::CultivationProgressFlat(amt) => {
                if amt > 0 && crate::cultivation::can_progress(sim.world(), player) {
                    crate::cultivation::add_progress(sim.world_mut(), player, amt as u32);
                }
            }
            EventEffect::SoulExp(amt) => {
                sim.world_mut().resource_mut::<crate::ascension_paths::AscensionPathsState>().soul.soul_exp += amt;
            }
            EventEffect::BodyExp(amt) => {
                sim.world_mut().resource_mut::<crate::ascension_paths::AscensionPathsState>().tixiu.crucible_progress += amt;
            }
            EventEffect::HeartDemonDelta(delta) => {
                if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                    if delta >= 0 {
                        c.heart_demon = c.heart_demon.saturating_add(delta as u32).min(100);
                    } else {
                        c.heart_demon = c.heart_demon.saturating_sub((-delta) as u32);
                    }
                }
            }
            EventEffect::KarmaDelta(delta) => {
                if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                    c.karma = (c.karma + delta).clamp(-100, 100);
                }
            }
            EventEffect::SanityDelta(delta) => {
                if let Some(mut ps) = sim.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                    let v = (ps.sanity as i32 + delta).clamp(0, 100);
                    ps.sanity = v as u8;
                }
            }
            EventEffect::PracticeSkill { skill, xp } => {
                crate::skills::practice(sim.world_mut(), player, skill, xp);
            }
            EventEffect::GiveItem { item_id, unappraised } => {
                if sim.content().items.contains_key(&item_id)
                    && let Ok(ie) = sim.spawn_item(&item_id, ppos)
                {
                    sim.world_mut().entity_mut(ie).remove::<GridPos>();
                    if unappraised
                        && let Some(mut inst) = sim.world_mut().get_mut::<crate::components::ItemInstance>(ie)
                    {
                        inst.unappraised = true;
                    }
                    if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(ie);
                    }
                }
            }
            EventEffect::SpawnLocalHostile { preferred_id, name, hp_pct_of_player } => {
                let spot = sim.nearest_free_cell_except(GridPos::new(ppos.x + 1, ppos.y), &[player]).unwrap_or(ppos);
                let p_hp = sim.world().get::<crate::components::Health>(player).map_or(40, |h| h.max.max(20));
                if let Ok(he) = sim
                    .spawn_creature(&preferred_id, spot, false)
                    .or_else(|_| sim.spawn_creature("jackal_bandit", spot, false))
                {
                    sim.world_mut().entity_mut(he).remove::<NeutralAi>().insert((
                        HostileAi,
                        DisplayName(name),
                        ProperName,
                    ));
                    if let Some(mut h) = sim.world_mut().get_mut::<crate::components::Health>(he) {
                        let target_hp = (p_hp * hp_pct_of_player as i32 / 100).max(16);
                        h.max = target_hp;
                        h.current = target_hp;
                    }
                }
            }
            EventEffect::SpawnNemesis { nemesis_id, stunned_turns } => {
                let (name, cid, fac) = sim
                    .world()
                    .resource::<NemesisBoard>()
                    .get(nemesis_id)
                    .map(|r| (r.name.clone(), r.creature.clone(), r.faction.clone()))
                    .unwrap_or_else(|| ("Rival".to_string(), "jackal_bandit".to_string(), "bandits".to_string()));
                let spot = sim.nearest_free_cell_except(GridPos::new(ppos.x + 1, ppos.y), &[player]).unwrap_or(ppos);
                if let Ok(ne) = sim
                    .spawn_creature(&cid, spot, false)
                    .or_else(|_| sim.spawn_creature("jackal_bandit", spot, false))
                {
                    sim.world_mut().entity_mut(ne).remove::<NeutralAi>().insert((
                        HostileAi,
                        DisplayName(name),
                        ProperName,
                        NemesisMark(nemesis_id),
                        crate::components::Faction(fac),
                    ));
                    if stunned_turns > 0 {
                        sim.world_mut().entity_mut(ne).insert(crate::components::CombatStatus {
                            stunned_turns,
                            rooted_turns: 0,
                        });
                    }
                }
            }
            EventEffect::MutateNemesis { nemesis_id, grudge_delta, reveal_trait } => {
                let mut nb = sim.world_mut().resource_mut::<NemesisBoard>();
                if let Some(rec) = nb.get_mut(nemesis_id) {
                    rec.grudge = (rec.grudge + grudge_delta).clamp(0, 100);
                    if reveal_trait {
                        rec.revealed = rec.revealed.saturating_add(1).min(rec.traits.len() as u8);
                    }
                }
            }
            EventEffect::DiscoverNearestRuin => {
                let mut ws = sim.world_mut().resource_mut::<WorldState>();
                let (px, py) = ws.player_overworld_pos();
                if let Some(s) = ws
                    .sites
                    .iter_mut()
                    .filter(|s| !s.discovered)
                    .min_by_key(|s| (s.x - px).abs() + (s.y - py).abs())
                {
                    s.discovered = true;
                    let sname = s.name.clone();
                    notes.push(format!("Discovered [{sname}] on the World Atlas!"));
                }
            }
            EventEffect::FactionRep { faction, delta } => {
                crate::social::add_reputation(sim.world_mut(), &faction, delta);
            }
            EventEffect::ClanRep(delta) => {
                let mut clan = sim.world_mut().resource_mut::<crate::family::ClanState>();
                clan.reputation += delta;
            }
            EventEffect::SettlementHeat(amt) => {
                let key = crate::crime_justice::current_settlement_key(sim.world());
                let mut cj = sim.world_mut().resource_mut::<crate::crime_justice::CrimeJusticeState>();
                let ledger = cj.ledgers.entry(key).or_default();
                ledger.unmasked_heat_copper = ledger.unmasked_heat_copper.saturating_add(amt);
            }
            EventEffect::AwardEpithet(ep_id) => {
                crate::titles_epithets::award_player_epithet(sim.world_mut(), &ep_id);
            }
            EventEffect::ClearEstateDebt(amt) => {
                let mut wm = sim.world_mut().resource_mut::<WackyMiniState>();
                wm.estate_debt_copper = wm.estate_debt_copper.saturating_sub(amt);
            }
            EventEffect::SectResources { stones, herbs, array_delta, prestige_delta } => {
                let mut st = sim.world_mut().resource_mut::<crate::sect::SectState>();
                st.spirit_stones = (st.spirit_stones + stones).max(0);
                st.herb_stock = (st.herb_stock + herbs).max(0);
                st.array_integrity = (st.array_integrity + array_delta).clamp(0, 100);
                st.prestige = (st.prestige + prestige_delta).max(0);
            }
            EventEffect::PushTabloidHook { icon, headline } => {
                crate::wacky_mini::push_tabloid_hook(sim.world_mut(), &icon, headline);
            }
            EventEffect::DelegateLegacyWacky { kind, choice_idx: lc } => {
                let m = sim.resolve_legacy_wacky_event(kind, lc)?;
                notes.push(m);
            }
            EventEffect::ScheduleChain(ch) => {
                sim.world_mut().resource_mut::<ProcEventState>().scheduled_chains.push(ch);
            }
            EventEffect::PlayerDamagePct(pct) => {
                let max_hp = sim.world().get::<crate::components::Health>(player).map_or(40, |h| h.max.max(20));
                let dmg = (max_hp * pct as i32 / 100).max(2);
                if let Some(mut h) = sim.world_mut().get_mut::<crate::components::Health>(player) {
                    h.current = (h.current - dmg).max(1);
                }
            }
        }
    }

    let msg = notes.join(" ");
    push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}
