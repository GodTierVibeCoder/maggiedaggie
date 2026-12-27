//! Batch F: Top 6 Procedural World Systems for Xianlu.
//!
//! 1. Procedural Secret Realms & Pocket Anomalies (6 themes x 8 laws x 4 puzzles x 6 mutators x 5 rewards = 5,760 combos)
//! 2. Procedural Relics, Cursed Curios & Lost Jade Slips (10 Qud-style powers x 8 drawbacks + Dao Forge jade slips)
//! 3. Procedural Rumor Chains (6 3-stage chains), Compositional Rumor Renderer & World Crises (5 escalating crises)
//! 4. Procedural Haunted Inn Mechanical Rules (12 rules + red-ink fake rules), 6 Tribulation Mutators & 6 Diyu Hall Decrees
//! 5. Per-World Sect/Faction Quirks & Taboos (8 taboos x 6 econ quirks rolled per world seed)
//! 6. Wandering Oddities & Mutated Spirit Flora-Fauna (combinatorial peddlers & high-Qi creature/herb mutations)
//!
//! All generators use isolated `SimRng::derive` streams, `#[serde(default)]` save safety,
//! `BTreeMap`/`BTreeSet` deterministic ordering, ZERO new Bevy schedule systems, and ZERO button dashboards.

use std::collections::BTreeMap;

use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

use crate::components::{DisplayName, ItemInstance};
use crate::rng::{SimRng, WorldSeed, streams};
use crate::surfaces::SurfaceKind;

// =============================================================================
// SYSTEM #1: PROCEDURAL SECRET REALMS & POCKET ANOMALIES
// =============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RealmEpochTheme {
    ShatteredSwordSect,
    FloodedPillGrotto,
    AsuraBloodPagoda,
    MohistClockworkVault,
    FrozenStarObservatory,
    SwallowedYaoBelly,
}

impl RealmEpochTheme {
    pub const ALL: [Self; 6] = [
        Self::ShatteredSwordSect,
        Self::FloodedPillGrotto,
        Self::AsuraBloodPagoda,
        Self::MohistClockworkVault,
        Self::FrozenStarObservatory,
        Self::SwallowedYaoBelly,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::ShatteredSwordSect => "Shattered Sword Sect",
            Self::FloodedPillGrotto => "Flooded Pill Grotto",
            Self::AsuraBloodPagoda => "Asura Blood Pagoda",
            Self::MohistClockworkVault => "Mohist Clockwork Vault",
            Self::FrozenStarObservatory => "Frozen Star Observatory",
            Self::SwallowedYaoBelly => "Swallowed Yao Belly",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RealmAncientLaw {
    CrushingGravity,
    InvertedWuXing,
    SilentMeridians,
    BloodTithe,
    MirrorEcho,
    AgeGateLock,
    WeepingMiasma,
    GreedyVaults,
}

impl RealmAncientLaw {
    pub const ALL: [Self; 8] = [
        Self::CrushingGravity,
        Self::InvertedWuXing,
        Self::SilentMeridians,
        Self::BloodTithe,
        Self::MirrorEcho,
        Self::AgeGateLock,
        Self::WeepingMiasma,
        Self::GreedyVaults,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::CrushingGravity => "Crushing Gravity (+60% Body XP, heavy steps)",
            Self::InvertedWuXing => "Inverted Wu Xing (element counters flip)",
            Self::SilentMeridians => "Silent Meridians (+50% Qi cost, +25% physical)",
            Self::BloodTithe => "Blood Tithe (kills heal 12% HP, +2 Heart Demon)",
            Self::MirrorEcho => "Mirror Echo (periodic cross-thunder echoes)",
            Self::AgeGateLock => "Age-Gate Lock (veterans suppressed, +1 relic)",
            Self::WeepingMiasma => "Weeping Miasma (poison/frost pockets)",
            Self::GreedyVaults => "Greedy Vaults (double loot, fierce rivals)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RealmPuzzleKind {
    ArrayNodeSeal,
    FivePhaseBrazierOrder,
    CursedSteleBargain,
    SealedElderStandoff,
}

impl RealmPuzzleKind {
    pub const ALL: [Self; 4] = [
        Self::ArrayNodeSeal,
        Self::FivePhaseBrazierOrder,
        Self::CursedSteleBargain,
        Self::SealedElderStandoff,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::ArrayNodeSeal => "Array Node Seal",
            Self::FivePhaseBrazierOrder => "Five-Phase Brazier Order",
            Self::CursedSteleBargain => "Cursed Stele Bargain",
            Self::SealedElderStandoff => "Sealed Elder Standoff",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardianMutator {
    ElementalShifting,
    TwinPhantoms,
    CorpseSwarmCaller,
    TelegraphArtillery,
    VampiricRelicWielder,
    UnsealedOldMonster,
}

impl GuardianMutator {
    pub const ALL: [Self; 6] = [
        Self::ElementalShifting,
        Self::TwinPhantoms,
        Self::CorpseSwarmCaller,
        Self::TelegraphArtillery,
        Self::VampiricRelicWielder,
        Self::UnsealedOldMonster,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::ElementalShifting => "Elemental Shifting",
            Self::TwinPhantoms => "Twin Phantoms",
            Self::CorpseSwarmCaller => "Corpse-Swarm Caller",
            Self::TelegraphArtillery => "Telegraph Artillery",
            Self::VampiricRelicWielder => "Vampiric Relic Wielder",
            Self::UnsealedOldMonster => "Unsealed Old Monster",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RealmRewardFocus {
    LostJadeSlip,
    CursedCurio,
    MutantReagentCache,
    RemnantRingSoul,
    HistoricalRelic,
}

impl RealmRewardFocus {
    pub const ALL: [Self; 5] = [
        Self::LostJadeSlip,
        Self::CursedCurio,
        Self::MutantReagentCache,
        Self::RemnantRingSoul,
        Self::HistoricalRelic,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::LostJadeSlip => "Lost Jade Slip",
            Self::CursedCurio => "Cursed Curio",
            Self::MutantReagentCache => "Mutant Reagent Cache",
            Self::RemnantRingSoul => "Remnant Ring Soul",
            Self::HistoricalRelic => "Historical Relic",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretRealmProfile {
    pub epoch_theme: RealmEpochTheme,
    pub ancient_law: RealmAncientLaw,
    pub puzzle_kind: RealmPuzzleKind,
    pub guardian_mutator: GuardianMutator,
    pub reward_focus: RealmRewardFocus,
}

impl SecretRealmProfile {
    pub fn generate(world_seed: u64, site_id: u16) -> Self {
        let mut rng = SimRng::derive(
            world_seed ^ (site_id as u64).wrapping_mul(0x517C_C1B7),
            streams::MAPGEN + 501,
        );
        Self {
            epoch_theme: RealmEpochTheme::ALL[rng.below(RealmEpochTheme::ALL.len() as u32) as usize],
            ancient_law: RealmAncientLaw::ALL[rng.below(RealmAncientLaw::ALL.len() as u32) as usize],
            puzzle_kind: RealmPuzzleKind::ALL[rng.below(RealmPuzzleKind::ALL.len() as u32) as usize],
            guardian_mutator: GuardianMutator::ALL[rng.below(GuardianMutator::ALL.len() as u32) as usize],
            reward_focus: RealmRewardFocus::ALL[rng.below(RealmRewardFocus::ALL.len() as u32) as usize],
        }
    }

    pub fn summary_line(&self) -> String {
        format!(
            "{} | Law: {} | {} | Boss: {}",
            self.epoch_theme.label(),
            self.ancient_law.label(),
            self.puzzle_kind.label(),
            self.guardian_mutator.label()
        )
    }

    pub fn hazard_surface(&self) -> SurfaceKind {
        match self.epoch_theme {
            RealmEpochTheme::FloodedPillGrotto => SurfaceKind::PoisonMist,
            RealmEpochTheme::AsuraBloodPagoda => SurfaceKind::BloodPuddle,
            RealmEpochTheme::FrozenStarObservatory => SurfaceKind::IceSheet,
            RealmEpochTheme::SwallowedYaoBelly => SurfaceKind::AlcoholSpill,
            _ => SurfaceKind::Fire,
        }
    }
}

// =============================================================================
// SYSTEM #2: PROCEDURAL RELICS, CURSED CURIOS & LOST JADE SLIPS
// =============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurioPower {
    BloodthirstyEdge,
    SurfacePainter(SurfaceKind),
    PhaseBlinkOnHit,
    SpiritSiphon,
    WeiyaNullifier,
    TribulationAttractor,
    SoulWhisperer,
    GuFeeder,
    CorpseEcho,
    DaoResonator(String),
}

impl CurioPower {
    pub fn label(&self) -> String {
        match self {
            Self::BloodthirstyEdge => "Bloodthirsty Edge (+20% ATK res, heal on kill)".to_string(),
            Self::SurfacePainter(s) => format!("Surface Painter ({} on crit)", s.label()),
            Self::PhaseBlinkOnHit => "Phase-Blink on Hit (15% shift)".to_string(),
            Self::SpiritSiphon => "Spirit Siphon (+Qi on hit)".to_string(),
            Self::WeiyaNullifier => "Weiya Nullifier (pierces 1 tier)".to_string(),
            Self::TribulationAttractor => "Thunder Reservoir (+25% Trib Ward)".to_string(),
            Self::SoulWhisperer => "Soul Whisperer (+4 sense, reveals hidden kin)".to_string(),
            Self::GuFeeder => "Gu Feeder (kills nourish aperture Gu)".to_string(),
            Self::CorpseEcho => "Corpse Echo (extra reagent chance)".to_string(),
            Self::DaoResonator(d) => format!("Dao Resonator (+18% {d} mastery)"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurioDrawback {
    HungersForCopper,
    WhispersHeartDemon,
    RepelsOrthodox,
    ScorchesBareHand,
    AttractsLightning,
    RefusesCowards,
    SpreadsRumors,
    JealousSpirit,
}

impl CurioDrawback {
    pub const ALL: [Self; 8] = [
        Self::HungersForCopper,
        Self::WhispersHeartDemon,
        Self::RepelsOrthodox,
        Self::ScorchesBareHand,
        Self::AttractsLightning,
        Self::RefusesCowards,
        Self::SpreadsRumors,
        Self::JealousSpirit,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::HungersForCopper => "Hungers for Copper (5c/day)",
            Self::WhispersHeartDemon => "Whispers Heart Demon (+2 per fight)",
            Self::RepelsOrthodox => "Repels Orthodox (-10% town favor)",
            Self::ScorchesBareHand => "Scorches Hand (2 HP backlash on miss)",
            Self::AttractsLightning => "Attracts Lightning (+1 Tribulation wave)",
            Self::RefusesCowards => "Refuses Cowards (jams on flee)",
            Self::SpreadsRumors => "Spreads Rumors (tabloid magnet)",
            Self::JealousSpirit => "Jealous Spirit (clashes with twin curios)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProceduralCurio {
    pub epithet: String,
    pub origin_tag: String,
    pub power: CurioPower,
    pub quirk_drawback: Option<CurioDrawback>,
    #[serde(default)]
    pub revealed: bool,
}

const CURIO_EPITHETS: &[&str] = &[
    "Bone-Drinker",
    "Weeping Bell",
    "Nine-Shadow",
    "Cinder-Vein",
    "Moon-Splinter",
    "Jade-Fanged",
    "Quiet-Thunder",
    "Ash-Lantern",
    "Shattered-Oath",
    "Hollow-Crown",
];

impl ProceduralCurio {
    pub fn generate(world_seed: u64, salt: u64, origin_tag: String) -> Self {
        let mut rng = SimRng::derive(
            world_seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15),
            streams::COMMERCE + 601,
        );
        let epithet = CURIO_EPITHETS[rng.below(CURIO_EPITHETS.len() as u32) as usize].to_string();
        let power = match rng.below(10) {
            0 => CurioPower::BloodthirstyEdge,
            1 => CurioPower::SurfacePainter(SurfaceKind::Fire),
            2 => CurioPower::PhaseBlinkOnHit,
            3 => CurioPower::SpiritSiphon,
            4 => CurioPower::WeiyaNullifier,
            5 => CurioPower::TribulationAttractor,
            6 => CurioPower::SoulWhisperer,
            7 => CurioPower::GuFeeder,
            8 => CurioPower::CorpseEcho,
            _ => CurioPower::DaoResonator("sword".to_string()),
        };
        let quirk_drawback = if rng.chance(75) {
            Some(CurioDrawback::ALL[rng.below(CurioDrawback::ALL.len() as u32) as usize])
        } else {
            None
        };
        Self {
            epithet,
            origin_tag,
            power,
            quirk_drawback,
            revealed: false,
        }
    }
}

/// Synthesize a one-of-a-kind procedural Lost Jade Slip through the Dao Forge registry.
pub fn synthesize_procedural_jade_slip(
    world: &mut World,
    salt: u64,
    tier: u8,
    dao_hint: &str,
    creator_name: &str,
) -> Option<String> {
    let seed = world.get_resource::<WorldSeed>().map_or(23, |s| s.0);
    let mut rng = SimRng::derive(seed ^ salt.wrapping_mul(0xBF58_476D), streams::SKILLS + 607);
    let prefixes = ["Lost", "Cracked", "Sunken", "Crimson", "Lunar", "Ashen", "Cloud-Severing", "Iron-Lotus"];
    let nouns = ["Palm", "Slash", "Gaze", "Step", "Roar", "Tide", "Bell", "Needle"];
    let art_name = format!(
        "{} {} {}",
        prefixes[rng.below(prefixes.len() as u32) as usize],
        dao_hint.to_uppercase(),
        nouns[rng.below(nouns.len() as u32) as usize]
    );
    let art_id = format!("proc_slip_{}", salt & 0xFFFF_FFFF);
    let delivery = match rng.below(4) {
        0 => crate::dao_creation::ArtDelivery::SingleStrike,
        1 => crate::dao_creation::ArtDelivery::PiercingLine,
        2 => crate::dao_creation::ArtDelivery::NovaRing,
        _ => crate::dao_creation::ArtDelivery::ChainArc,
    };
    let payload = match rng.below(4) {
        0 => crate::dao_creation::ArtPayload::ArmorWeiyaPierce,
        1 => crate::dao_creation::ArtPayload::HeavyKnockback,
        2 => crate::dao_creation::ArtPayload::LifeSiphon,
        _ => crate::dao_creation::ArtPayload::QiSiphon,
    };
    let base_dmg = 8 + tier as i32 * 5;
    let tdef = crate::dao_creation::CustomTechniqueDef {
        id: art_id.clone(),
        name: art_name,
        description: format!("Lost slip attributed to {creator_name} ({dao_hint} dao)."),
        effect: delivery.to_effect(),
        qi_cost: 6 + tier as i32 * 2,
        damage: Some(crate::content::IntRange { min: base_dmg, max: base_dmg + 8 }),
        heal: 0,
        range: if delivery == crate::dao_creation::ArtDelivery::SingleStrike { 1 } else { 4 },
        accuracy_bonus: 8,
        min_realm: None,
        element: None,
        dao: Some(dao_hint.to_string()),
        meridian: None,
        grade: if tier >= 3 { "heaven" } else if tier == 2 { "earth" } else { "spirit" }.to_string(),
        perfection: 72u8 + (rng.below(20) as u8),
        flaws: vec![crate::dao_creation::ArtFlaw::LeakyQiCost],
        creator_name: creator_name.to_string(),
        revisions: 0,
        delivery,
        payloads: vec![payload],
        vows: Vec::new(),
        power_scale: 105 + tier as u16 * 12,
        vfx_motif: crate::dao_creation::ArtVfxMotif::SwordCrescent,
        vfx_color: 30,
        callout: String::new(),
        budget_used: 0,
        budget_cap: 0,
        practice_uses: 0,
        evolution_milestone: String::new(),
        secondary_dao: None,
        fused_from: Vec::new(),
        fame_kills: 0,
    };
    world
        .resource_mut::<crate::dao_creation::CustomArtsRegistry>()
        .techniques
        .insert(art_id.clone(), tdef);
    Some(art_id)
}

/// Stamp a `ProceduralCurio` onto an existing item entity (used by Secret Realms, Auctions, Estate Boxes).
pub fn attach_procedural_curio(world: &mut World, item_e: Entity, salt: u64, origin_tag: String) {
    let seed = world.get_resource::<WorldSeed>().map_or(23, |s| s.0);
    let curio = ProceduralCurio::generate(seed, salt, origin_tag);
    let ep = curio.epithet.clone();
    if let Some(mut inst) = world.get_mut::<ItemInstance>(item_e) {
        inst.unappraised = true;
        inst.curio = Some(curio);
    }
    if let Some(mut dn) = world.get_mut::<DisplayName>(item_e)
        && !dn.0.contains(&ep)
    {
        dn.0 = format!("[{ep}] {}", dn.0);
    }
}

// =============================================================================
// SYSTEM #3: PROCEDURAL RUMOR CHAINS, COMPOSITIONAL RUMORS & WORLD CRISES
// =============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RumorChainKind {
    StolenRelicTrail,
    HiddenNonHumanRefuge,
    RogueElderSecretRealm,
    NemesisConspiracy,
    CultivationPlagueOrQiTide,
    FallenSectInheritance,
}

impl RumorChainKind {
    pub const ALL: [Self; 6] = [
        Self::StolenRelicTrail,
        Self::HiddenNonHumanRefuge,
        Self::RogueElderSecretRealm,
        Self::NemesisConspiracy,
        Self::CultivationPlagueOrQiTide,
        Self::FallenSectInheritance,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::StolenRelicTrail => "Stolen Relic Trail",
            Self::HiddenNonHumanRefuge => "Hidden Non-Human Refuge",
            Self::RogueElderSecretRealm => "Rogue Elder Secret Realm",
            Self::NemesisConspiracy => "Nemesis Conspiracy",
            Self::CultivationPlagueOrQiTide => "Spirit-Plague & Qi Tide",
            Self::FallenSectInheritance => "Fallen Sect Inheritance",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RumorChain {
    pub id: u32,
    pub stage: u8,
    pub kind: RumorChainKind,
    pub title: String,
    pub summary: String,
    pub actor_faction: String,
    pub target_site_id: u16,
    pub reward_seed: u64,
    pub expires_day: u32,
}

impl Default for RumorChain {
    fn default() -> Self {
        Self {
            id: 0,
            stage: 0,
            kind: RumorChainKind::StolenRelicTrail,
            title: String::new(),
            summary: String::new(),
            actor_faction: String::new(),
            target_site_id: 0,
            reward_seed: 0,
            expires_day: 30,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorldCrisisKind {
    YaoKingMigrationCrisis,
    DemonicRelicBiddingWar,
    ImperialTaxRebellion,
    HeavenfallRiftStorm,
    SectSchismSuccession,
}

impl WorldCrisisKind {
    pub const ALL: [Self; 5] = [
        Self::YaoKingMigrationCrisis,
        Self::DemonicRelicBiddingWar,
        Self::ImperialTaxRebellion,
        Self::HeavenfallRiftStorm,
        Self::SectSchismSuccession,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::YaoKingMigrationCrisis => "Yao-King Migration Crisis",
            Self::DemonicRelicBiddingWar => "Demonic Relic Bidding War",
            Self::ImperialTaxRebellion => "Imperial Tax Rebellion",
            Self::HeavenfallRiftStorm => "Heavenfall Rift Storm",
            Self::SectSchismSuccession => "Sect Schism Succession",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldCrisis {
    pub kind: WorldCrisisKind,
    pub stage: u8,
    pub province: String,
    pub faction_a: String,
    pub faction_b: String,
    pub headline: String,
    pub started_day: u32,
    pub expires_day: u32,
    #[serde(default)]
    pub target_site_id: Option<u16>,
    #[serde(default)]
    pub target_x: i32,
    #[serde(default)]
    pub target_y: i32,
}

impl Default for WorldCrisis {
    fn default() -> Self {
        Self {
            kind: WorldCrisisKind::YaoKingMigrationCrisis,
            stage: 0,
            province: "Central Jade Plains".to_string(),
            faction_a: String::new(),
            faction_b: String::new(),
            headline: String::new(),
            started_day: 1,
            expires_day: 21,
            target_site_id: None,
            target_x: 0,
            target_y: 0,
        }
    }
}

/// Compositional rumor renderer replacing the 3 hardcoded templates in `duels.rs`.
pub fn compose_jianghu_rumor(deed: &str, distortion: u8, hero: &str, seed: u64, day: u32) -> String {
    let mut rng = SimRng::derive(seed ^ (day as u64).wrapping_mul(0x517C_C1B7), streams::WORLD_SIM + 811);
    let speakers = [
        "Teahouse gossips",
        "A soot-faced blacksmith",
        "Two traveling caravan guards",
        "A tipsy storyteller",
        "A barefoot beggar elder",
        "A silk-robed gossip scribe",
        "An eavesdropping herbalist",
        "The ferryman at Willow Bend",
    ];
    let verbs = [
        "whisper that",
        "swear on their jade tokens that",
        "insist between cups of wine that",
        "bet twenty copper that",
        "murmur nervously that",
    ];
    let sp = speakers[rng.below(speakers.len() as u32) as usize];
    let vb = verbs[rng.below(verbs.len() as u32) as usize];
    match distortion {
        0 => format!("{sp} {vb} {hero} {deed}."),
        1 => format!("{sp} {vb} {hero} single-handedly {deed} without smudging a sleeve!"),
        _ => format!("{sp} {vb} a glowing three-headed {hero} rode a thunder-crane and {deed}!"),
    }
}

/// Seed and advance Rumor Chains & World Crises organically on daily background ticks.
pub fn tick_rumor_chains_and_crisis(world: &mut World, day: u32) {
    let seed = world.get_resource::<WorldSeed>().map_or(23, |s| s.0);
    let mut rng = SimRng::derive(seed ^ day as u64, streams::WORLD_SIM + 817);
    let (site_info, site_coords, discovered_sites): (Option<(u16, String, String)>, Vec<(u16, String, i32, i32, String)>, Vec<u16>) =
        world
            .get_resource::<crate::world_sim::WorldState>()
            .map(|ws| {
                let first = ws
                    .sites
                    .iter()
                    .find(|s| !s.discovered)
                    .or_else(|| ws.sites.first())
                    .map(|s| (s.id, s.name.clone(), s.faction.clone()));
                let all_sites = ws
                    .sites
                    .iter()
                    .map(|s| (s.id, s.name.clone(), s.x, s.y, ws.grid.province_at(s.x, s.y).name().to_string()))
                    .collect();
                let disc = ws.sites.iter().filter(|s| s.discovered).map(|s| s.id).collect();
                (first, all_sites, disc)
            })
            .unwrap_or((None, Vec::new(), Vec::new()));
    let Some(mut intel) = world.get_resource_mut::<crate::atlas_intel::AtlasIntelState>() else {
        return;
    };
    intel.active_chains.retain(|c| c.expires_day > day);
    // Advance active RumorChain stages organically (0 -> 1 -> 2 -> 3) as days pass or target site is visited.
    for ch in &mut intel.active_chains {
        let elapsed = day.saturating_sub(ch.expires_day.saturating_sub(28));
        let time_stage = (elapsed / 5).min(3) as u8;
        let discovered_bonus = if discovered_sites.contains(&ch.target_site_id) { 1u8 } else { 0u8 };
        let next_stage = ch.stage.max(time_stage).max(discovered_bonus).min(3);
        if next_stage > ch.stage {
            ch.stage = next_stage;
            ch.summary = match ch.stage {
                1 => format!("Follow-up scouts confirm {} activity linked to {}.", ch.actor_faction, ch.title),
                2 => format!("Corroborated letters reveal key coordinates behind {}!", ch.title),
                _ => format!("Final stage open! Resolve {} at its site before Day {}.", ch.title, ch.expires_day),
            };
        }
    }
    if intel.active_chains.is_empty() && let Some((sid, sname, fac)) = site_info {
        intel.next_rumor_id = intel.next_rumor_id.wrapping_add(1);
        let id = intel.next_rumor_id;
        let kind = RumorChainKind::ALL[rng.below(RumorChainKind::ALL.len() as u32) as usize];
        intel.active_chains.push(RumorChain {
            id,
            stage: 0,
            kind,
            title: format!("{} near {sname}", kind.label()),
            summary: format!("Unverified whispers tie {fac} to a developing {} at {sname}.", kind.label()),
            actor_faction: fac,
            target_site_id: sid,
            reward_seed: seed ^ id as u64,
            expires_day: day + 28,
        });
    }
    if let Some(c) = intel.active_crisis.as_mut() {
        if c.expires_day <= day {
            intel.active_crisis = None;
        } else {
            let elapsed = day.saturating_sub(c.started_day);
            c.stage = (elapsed / 5).min(3) as u8;
        }
    }
    if intel.active_crisis.is_none() && day >= 5 && rng.chance(12) {
        let kind = WorldCrisisKind::ALL[rng.below(WorldCrisisKind::ALL.len() as u32) as usize];
        let (target_site_id, target_x, target_y, prov) = if !site_coords.is_empty() {
            let (sid, _sname, sx, sy, pname) = &site_coords[rng.below(site_coords.len() as u32) as usize];
            (Some(*sid), *sx, *sy, pname.clone())
        } else {
            let provinces = ["Central Jade Plains", "Northern Frost Wastes", "Southern Miasma Rainforest", "Eastern Azure Coast"];
            (None, 0, 0, provinces[rng.below(provinces.len() as u32) as usize].to_string())
        };
        intel.active_crisis = Some(WorldCrisis {
            kind,
            stage: 0,
            province: prov.clone(),
            faction_a: "azure_cloud_sect".to_string(),
            faction_b: "black_wind_bandits".to_string(),
            headline: format!("{} erupts across {prov}!", kind.label()),
            started_day: day,
            expires_day: day + 21,
            target_site_id,
            target_x,
            target_y,
        });
    }
}

// =============================================================================
// SYSTEM #4: PROCEDURAL HAUNTED INN RULES, TRIBULATION MUTATORS & DIYU HALLS
// =============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HauntedRuleSpec {
    pub text: String,
    pub is_red_ink_fake: bool,
    pub reward_hint: String,
    pub penalty_hp_pct: u32,
}

const HAUNTED_RULE_ATOMS: &[(&str, &str, u32)] = &[
    ("Do not answer if someone calls your name twice after midnight.", "+6 Soul, +4 Sanity", 8),
    ("Leave one rice bowl outside Room 4 before snuffing the lamp.", "+1 curio clue", 10),
    ("Never look at the innkeeper's shadow when pouring tea.", "+5 Sanity", 8),
    ("Knock three times on the bedpost if the bronze bell rings backwards.", "+8 Soul", 10),
    ("Do not open the window for anyone claiming to deliver warm buns.", "+4 Sanity", 6),
    ("Keep both boots facing the door or wear a bamboo hat in bed.", "+6 Qinggong XP", 8),
    ("Pay the toll-ghost in copper, never in freshly bitten pills.", "+10c refund", 10),
    ("If a candle turns jade-green, hold your breath until three chimes pass.", "+12 Qi clarity", 12),
    ("Do not read aloud any guest ledger written in red vermilion.", "+8 Appraisal XP", 10),
    ("Fold your blanket into a crane if frost crawls under the door.", "+6 Heart Calm", 8),
    ("Slide a spoon of salt or pill slag beneath the Room-4 saucer.", "Loophole jackpot!", 12),
    ("Never sit with your back to the paper screen depicting a crane.", "+5 Sanity", 8),
];

pub fn roll_haunted_inn_rules(world_seed: u64, stay_id: u64, high_tier: bool) -> Vec<HauntedRuleSpec> {
    let mut rng = SimRng::derive(world_seed ^ stay_id.wrapping_mul(0x9E37_79B9), streams::GAMEPLAY + 701);
    let mut pool: Vec<usize> = (0..HAUNTED_RULE_ATOMS.len()).collect();
    let mut out = Vec::new();
    for i in 0..3 {
        let pick = rng.below(pool.len() as u32) as usize;
        let idx = pool.remove(pick);
        let (txt, rew, pen) = HAUNTED_RULE_ATOMS[idx];
        let is_fake = high_tier && i == 2 && rng.chance(35);
        out.push(HauntedRuleSpec {
            text: if is_fake {
                format!("[RED INK] {}", txt)
            } else {
                txt.to_string()
            },
            is_red_ink_fake: is_fake,
            reward_hint: rew.to_string(),
            penalty_hp_pct: pen,
        });
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TribulationModifier {
    NineHeavensWindBlade,
    CrimsonKarmaPyre,
    HeartDemonMirror,
    YinFrostEclipse,
    TreasureBaneThunder,
    SpatialRiftPull,
}

impl TribulationModifier {
    pub const ALL: [Self; 6] = [
        Self::NineHeavensWindBlade,
        Self::CrimsonKarmaPyre,
        Self::HeartDemonMirror,
        Self::YinFrostEclipse,
        Self::TreasureBaneThunder,
        Self::SpatialRiftPull,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::NineHeavensWindBlade => "Nine-Heavens Wind Blade",
            Self::CrimsonKarmaPyre => "Crimson Karma Pyre",
            Self::HeartDemonMirror => "Heart-Demon Mirror",
            Self::YinFrostEclipse => "Yin-Frost Eclipse",
            Self::TreasureBaneThunder => "Treasure-Bane Thunder",
            Self::SpatialRiftPull => "Spatial Rift Pull",
        }
    }
}

pub fn roll_tribulation_modifiers(world_seed: u64, realm_order: u32, count: usize) -> Vec<TribulationModifier> {
    let mut rng = SimRng::derive(world_seed ^ (realm_order as u64).wrapping_mul(0xBF58_476D), streams::GAMEPLAY + 709);
    let mut pool: Vec<TribulationModifier> = TribulationModifier::ALL.to_vec();
    let mut out = Vec::new();
    for _ in 0..count.min(pool.len()) {
        let pick = rng.below(pool.len() as u32) as usize;
        out.push(pool.remove(pick));
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiyuHallDecree {
    BladeMountainHall,
    BoilingOilCauldronHall,
    IcePoolHall,
    MirrorOfSinsHall,
    WeightOfKarmaHall,
    GhostLanternMazeHall,
}

impl DiyuHallDecree {
    pub const ALL: [Self; 6] = [
        Self::BladeMountainHall,
        Self::BoilingOilCauldronHall,
        Self::IcePoolHall,
        Self::MirrorOfSinsHall,
        Self::WeightOfKarmaHall,
        Self::GhostLanternMazeHall,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::BladeMountainHall => "Hall of Blade Mountains",
            Self::BoilingOilCauldronHall => "Hall of Boiling Oil Cauldrons",
            Self::IcePoolHall => "Hall of Frozen Mirrors",
            Self::MirrorOfSinsHall => "Hall of the Mirror of Sins",
            Self::WeightOfKarmaHall => "Hall of Karmic Scales",
            Self::GhostLanternMazeHall => "Hall of Ghost-Lantern Mists",
        }
    }
    pub fn floor_surface(self) -> SurfaceKind {
        match self {
            Self::BoilingOilCauldronHall => SurfaceKind::MagmaPool,
            Self::IcePoolHall => SurfaceKind::IceSheet,
            Self::GhostLanternMazeHall => SurfaceKind::PoisonMist,
            Self::BladeMountainHall => SurfaceKind::BloodPuddle,
            _ => SurfaceKind::SteamFog,
        }
    }
}

pub fn roll_diyu_hall_decree(world_seed: u64, escapes: u32) -> DiyuHallDecree {
    let mut rng = SimRng::derive(world_seed ^ (escapes as u64).wrapping_mul(0x517C_C1B7), streams::GAMEPLAY + 719);
    DiyuHallDecree::ALL[rng.below(DiyuHallDecree::ALL.len() as u32) as usize]
}

// =============================================================================
// SYSTEM #5: PER-WORLD SECT/FACTION QUIRKS & TABOOS
// =============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactionTaboo {
    NoDrawnBladesInTown,
    NoFireOrDemonicArts,
    SilenceAtNight,
    TributeOfHerbs,
    DuelToSettleDebts,
    OpenNonHumanSanctuary,
    AlchemicalPurity,
    HonorTheElders,
}

impl FactionTaboo {
    pub const ALL: [Self; 8] = [
        Self::NoDrawnBladesInTown,
        Self::NoFireOrDemonicArts,
        Self::SilenceAtNight,
        Self::TributeOfHerbs,
        Self::DuelToSettleDebts,
        Self::OpenNonHumanSanctuary,
        Self::AlchemicalPurity,
        Self::HonorTheElders,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::NoDrawnBladesInTown => "No Drawn Blades in Town",
            Self::NoFireOrDemonicArts => "No Fire or Demonic Arts",
            Self::SilenceAtNight => "Silence After Midnight",
            Self::TributeOfHerbs => "Herb-Gate Tribute",
            Self::DuelToSettleDebts => "Duel to Settle Debts",
            Self::OpenNonHumanSanctuary => "Open Non-Human Sanctuary",
            Self::AlchemicalPurity => "Alchemical Purity (Low Toxicity)",
            Self::HonorTheElders => "Honor the Elders",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactionEconQuirk {
    OreGlut,
    HerbFamine,
    BlackMarketTolerance,
    ArtifactAppraisalHub,
    GuSmugglingRing,
    CaravanHub,
}

impl FactionEconQuirk {
    pub const ALL: [Self; 6] = [
        Self::OreGlut,
        Self::HerbFamine,
        Self::BlackMarketTolerance,
        Self::ArtifactAppraisalHub,
        Self::GuSmugglingRing,
        Self::CaravanHub,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::OreGlut => "Ore Glut (-25% forge/metal)",
            Self::HerbFamine => "Herb Famine (+40% herb sells)",
            Self::BlackMarketTolerance => "Black-Market Tolerance (75% fence)",
            Self::ArtifactAppraisalHub => "Appraisal Hub (cheap curio reveal)",
            Self::GuSmugglingRing => "Gu Smuggling Ring (rare diets)",
            Self::CaravanHub => "Caravan Hub (extra escorts)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionWorldQuirk {
    pub taboo: FactionTaboo,
    pub econ_quirk: FactionEconQuirk,
    pub founder_eccentricity: String,
    #[serde(default)]
    pub signature_art_id: Option<String>,
}

const FOUNDER_ECCENTRICITIES: &[&str] = &[
    "Founded by a blind smith who only respected left-handed duels.",
    "Forbids wearing mismatched boots inside the ancestral hall.",
    "Taxes visiting sword-cultivators in freshly picked sour plums.",
    "Awards extra merit to disciples who survive lightning in bathrobes.",
    "Keeps a sleeping spirit-tortoise as its honorary second elder.",
    "Requires all apologies to be delivered in five-character verse.",
];

pub fn seed_faction_quirks(world_seed: u64, faction_ids: &[String]) -> BTreeMap<String, FactionWorldQuirk> {
    let mut out = BTreeMap::new();
    for (i, fid) in faction_ids.iter().enumerate() {
        let mut rng = SimRng::derive(
            world_seed ^ (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15),
            streams::WORLD_HISTORY + 953,
        );
        out.insert(
            fid.clone(),
            FactionWorldQuirk {
                taboo: FactionTaboo::ALL[rng.below(FactionTaboo::ALL.len() as u32) as usize],
                econ_quirk: FactionEconQuirk::ALL[rng.below(FactionEconQuirk::ALL.len() as u32) as usize],
                founder_eccentricity: FOUNDER_ECCENTRICITIES[rng.below(FOUNDER_ECCENTRICITIES.len() as u32) as usize].to_string(),
                signature_art_id: None,
            },
        );
    }
    out
}

// =============================================================================
// SYSTEM #6: WANDERING ODDITIES & MUTATED SPIRIT FLORA-FAUNA
// =============================================================================

#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatureMutantVariant {
    pub prefix: String,
    pub element: String,
    pub bonus_hp_pct: u32,
    pub death_surface: SurfaceKind,
}

const MUTANT_SPECS: &[(&str, &str, u32, SurfaceKind)] = &[
    ("Thunder-Scaled", "thunder", 25, SurfaceKind::Fire),
    ("Void-Maw", "void", 20, SurfaceKind::SteamFog),
    ("Cinder-Spore", "fire", 18, SurfaceKind::PoisonMist),
    ("Frost-Vein", "water", 22, SurfaceKind::IceSheet),
    ("Blood-Briar", "wood", 28, SurfaceKind::BloodPuddle),
    ("Gilded-Carapace", "metal", 30, SurfaceKind::Fire),
];

pub fn roll_creature_mutant(world_seed: u64, entity_salt: u64) -> Option<CreatureMutantVariant> {
    let mut rng = SimRng::derive(world_seed ^ entity_salt.wrapping_mul(0xBF58_476D), streams::SPAWNING + 613);
    if !rng.chance(12) {
        return None;
    }
    let (prefix, element, bonus_hp_pct, death_surface) =
        MUTANT_SPECS[rng.below(MUTANT_SPECS.len() as u32) as usize];
    Some(CreatureMutantVariant {
        prefix: prefix.to_string(),
        element: element.to_string(),
        bonus_hp_pct,
        death_surface,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WanderingOddity {
    pub id: u64,
    pub archetype: String,
    pub weird_currency: String,
    pub offer_label: String,
    pub twist: String,
}

pub fn generate_wandering_oddity(world_seed: u64, salt: u64) -> WanderingOddity {
    let mut rng = SimRng::derive(world_seed ^ salt.wrapping_mul(0x517C_C1B7), streams::WORLD_SIM + 781);
    let archetypes = [
        "Blind Bone-Appraiser",
        "Three-Legged Cauldron Peddler",
        "Exiled Celestial Tax-Clerk",
        "Talking Spirit-Fox Scholar",
        "Clockwork Mohist Tinker",
        "Ragged Sword-Saint Incognito",
    ];
    let currencies = [
        "3 Years of Lifespan",
        "15 Heart Demon",
        "1 Secret Map Pin",
        "10 Karma",
        "1 Unappraised Curio",
        "40 Copper Cash",
    ];
    let offers = [
        "Procedural Cursed Curio",
        "Lost Jade Slip",
        "Rare Gu Diet Cache",
        "Mutated Reagent Pouch",
        "Pocket Anomaly Coordinates",
        "Forgotten Clan Seal",
    ];
    let twists = ["Honest Sage", "Trickster Counterfeit", "Test of Character", "Hunted by Nemesis"];
    WanderingOddity {
        id: salt,
        archetype: archetypes[rng.below(archetypes.len() as u32) as usize].to_string(),
        weird_currency: currencies[rng.below(currencies.len() as u32) as usize].to_string(),
        offer_label: offers[rng.below(offers.len() as u32) as usize].to_string(),
        twist: twists[rng.below(twists.len() as u32) as usize].to_string(),
    }
}
