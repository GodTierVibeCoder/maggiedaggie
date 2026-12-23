//! Dwarf-Fortress-inspired deterministic pre-game World History Weaver (`streams::WORLD_HISTORY`).
//!
//! Steps year-by-year (`150 / 400 / 1,000` years or paused interactively during World Creation)
//! so stepping incrementally by `10` years yields the exact same ledger, ruins, terrain scars,
//! relics, remnant ring souls, and Turn-1 clan blood feuds as running all years at once.

use crate::content::ContentRegistry;
use crate::names;
use crate::rng::{RngState, SimRng, streams};
use crate::world_sim::{OverworldSite, SiteKind};
use crate::worldgen::{OverworldGrid, OverworldTerrain};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Structured provenance tracked across crafting, combat kills, heirlooms, and centuries of lore.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ItemHistory {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_title: Option<String>,
    pub creator: String,
    pub forged_year: u32,
    pub era_name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub past_owners: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notable_kills: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provenance_events: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoricalEra {
    pub id: u16,
    pub name: String,
    pub start_year: u32,
    pub end_year: u32,
    pub theme: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FigureFate {
    LivingElder { site_id: u16 },
    SlainPatriarchInRuin { site_id: u16, sect_name: String },
    RemnantRingSoul { relic_name: String, grudge_against: String },
    SealedAncient { site_id: u16, sealer_faction: String },
    AscendedImmortal,
    PassedOfAge,
}

impl FigureFate {
    pub fn label(&self) -> String {
        match self {
            Self::LivingElder { .. } => "Living Grand Elder".to_string(),
            Self::SlainPatriarchInRuin { sect_name, .. } => format!("Fallen Patriarch ({sect_name} Ruins)"),
            Self::RemnantRingSoul { relic_name, .. } => format!("Remnant Soul ({relic_name})"),
            Self::SealedAncient { sealer_faction, .. } => format!("Sealed by {sealer_faction}"),
            Self::AscendedImmortal => "Ascended to the Immortal Realm".to_string(),
            Self::PassedOfAge => "Entered the Yellow Springs".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoricalFigure {
    pub id: u32,
    pub name: String,
    pub clan: String,
    pub faction: String,
    pub dao: String,
    pub peak_realm: String,
    pub birth_year: u32,
    pub death_year: Option<u32>,
    #[serde(default)]
    pub epithets: Vec<String>,
    #[serde(default)]
    pub deeds: Vec<String>,
    #[serde(default)]
    pub nemesis_of: Option<u32>,
    pub fate: FigureFate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerrainScarKind {
    SwordScarCanyon,
    ThunderCrater,
}

impl TerrainScarKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::SwordScarCanyon => "Sword-Scar Canyon",
            Self::ThunderCrater => "Thunder Crater",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoricalConflict {
    pub id: u16,
    pub name: String,
    pub kind: String,
    pub year: u32,
    pub era_name: String,
    pub attackers: String,
    pub defenders: String,
    pub x: i32,
    pub y: i32,
    #[serde(default)]
    pub scar: Option<TerrainScarKind>,
    #[serde(default)]
    pub site_id: Option<u16>,
    pub outcome: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FallenSectRecord {
    pub id: u16,
    pub sect_name: String,
    pub patriarch_id: u32,
    pub patriarch_name: String,
    pub dao: String,
    pub lost_manual_name: String,
    pub relic_name: String,
    pub founded_year: u32,
    pub fall_year: u32,
    pub destroyer_faction: String,
    pub x: i32,
    pub y: i32,
    pub site_id: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoricalRelic {
    pub id: u16,
    pub title: String,
    pub base_item_id: String,
    pub grade: String,
    pub creator_name: String,
    pub forged_year: u32,
    pub current_rumor: String,
    #[serde(default)]
    pub site_id: Option<u16>,
    pub history: ItemHistory,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BloodFeudRecord {
    pub clan_a: String,
    pub clan_b: String,
    pub faction_a: String,
    pub faction_b: String,
    pub origin_year: u32,
    pub cause: String,
    pub intensity: i32,
}

/// Guiding ethos / tradition for a player-authored Custom Sect in World Forge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CustomSectTradition {
    #[default]
    Orthodox,
    Demonic,
    Monastic,
    Beggar,
}

impl CustomSectTradition {
    pub const ALL: [Self; 4] = [Self::Orthodox, Self::Demonic, Self::Monastic, Self::Beggar];

    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "demonic" | "unorthodox" | "blood" => Self::Demonic,
            "monastic" | "monk" | "buddhist" | "fomen" => Self::Monastic,
            "beggar" | "gaibang" | "vagrant" => Self::Beggar,
            _ => Self::Orthodox,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Orthodox => "orthodox",
            Self::Demonic => "demonic",
            Self::Monastic => "monastic",
            Self::Beggar => "beggar",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Orthodox => "Orthodox Sword/Dao",
            Self::Demonic => "Unorthodox / Demonic",
            Self::Monastic => "Monastic (Fomen)",
            Self::Beggar => "Beggars' Sect (Gaibang)",
        }
    }

    pub fn faction_prefix(self) -> &'static str {
        match self {
            Self::Orthodox => "custom_orthodox",
            Self::Demonic => "custom_demonic",
            Self::Monastic => "custom_monastery",
            Self::Beggar => "custom_beggar",
        }
    }

    pub fn biome_id(self) -> &'static str {
        match self {
            Self::Orthodox | Self::Monastic => "azure_cloud_sect",
            Self::Demonic => "black_wind_stronghold",
            Self::Beggar => "market_town",
        }
    }
}

/// Whether a custom sect is guaranteed to survive pre-game history or can fall into an explorable ruin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CustomSectFatePolicy {
    ProtectedAnchor,
    #[default]
    OrganicHistory,
}

impl CustomSectFatePolicy {
    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "protected" | "protected_anchor" | "anchor" | "survive" => Self::ProtectedAnchor,
            _ => Self::OrganicHistory,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::ProtectedAnchor => "protected_anchor",
            Self::OrganicHistory => "organic_history",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ProtectedAnchor => "Protected Anchor (Survives)",
            Self::OrganicHistory => "Organic History (Grow or Ruin)",
        }
    }
}

/// Player-authored custom sect configuration from Stage 5 World Forge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomSectSpec {
    pub name: String,
    pub tradition: CustomSectTradition,
    pub element: crate::content::Element,
    pub emergence_year: u32,
    pub fate_policy: CustomSectFatePolicy,
}

impl Default for CustomSectSpec {
    fn default() -> Self {
        Self {
            name: "Misty Bamboo Pavilion".to_string(),
            tradition: CustomSectTradition::Orthodox,
            element: crate::content::Element::Wood,
            emergence_year: 0,
            fate_policy: CustomSectFatePolicy::OrganicHistory,
        }
    }
}

/// Live evolved historical record for a custom sect inside [`WorldHistoryLedger`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomSectEntry {
    pub id: u16,
    pub faction_id: String,
    pub spec: CustomSectSpec,
    pub founded: bool,
    pub fallen_ruin: bool,
    pub site_id: Option<u16>,
    pub power: i32,
    pub tile_span: usize,
    pub status: String,
}

impl Default for CustomSectEntry {
    fn default() -> Self {
        Self {
            id: 0,
            faction_id: String::new(),
            spec: CustomSectSpec::default(),
            founded: false,
            fallen_ruin: false,
            site_id: None,
            power: 65,
            tile_span: 1,
            status: "Awaiting Founding".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldHistoryLedger {
    pub seed: u64,
    pub rng: RngState,
    pub current_year: u32,
    pub target_years: u32,
    #[serde(default)]
    pub eras: Vec<HistoricalEra>,
    #[serde(default)]
    pub figures: Vec<HistoricalFigure>,
    #[serde(default)]
    pub conflicts: Vec<HistoricalConflict>,
    #[serde(default)]
    pub fallen_sects: Vec<FallenSectRecord>,
    #[serde(default)]
    pub relics: Vec<HistoricalRelic>,
    #[serde(default)]
    pub blood_feuds: Vec<BloodFeudRecord>,
    #[serde(default)]
    pub timeline: Vec<(u32, String)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_sects: Vec<CustomSectEntry>,
}

impl Default for WorldHistoryLedger {
    fn default() -> Self {
        Self::new(1, 400)
    }
}

const ERA_TITLES: &[(&str, &str)] = &[
    ("Age of Dawning Meridians", "Wandering lineages awaken ancient Qi springs"),
    ("Crimson Lotus Schism", "Demonic arts splinter orthodox sects across the provinces"),
    ("Imperial Golden Peace", "Jade charters calm post roads while hidden sects scheme"),
    ("War of Sundered Peaks", "Apex Sword Immortals cleave valleys and topple sects"),
    ("Age of Whispering Veins", "Ancient seals weaken beneath rising spiritual tides"),
    ("Twilight of Scattered Embers", "Survivors sift causal ruins and heirloom oaths"),
];

const CLANS: &[&str] = &[
    "Shen", "Gu", "Bai", "Ouyang", "Murong", "Xiao", "Ye", "Lin", "Qin", "Duan", "Su", "Lu",
];

const EPITHETS: &[&str] = &[
    "Severer of Mountains", "Jade-Veil Sage", "Ashen Palm", "Hundred-Step Ghost",
    "Vermilion Lantern", "Nine-Tribulation Bastard", "Cloud-Cleaving Matriarch", "Sovereign Remnant",
];

const SECT_ADJ: &[&str] = &[
    "Silver Frost", "Ten-Thousand Sword", "Sunken Dragon", "Crimson Bell",
    "Cloud-Weaving", "Withered Bodhi", "Starfall", "Black River", "Jade-Spring", "Violet Lightning",
];

const SECT_NOUN: &[&str] = &["Sect", "Pavilion", "Valley", "Hall", "Monastery", "Grotto"];
const DAOS: &[&str] = &["sword", "flame", "soul", "seal", "blood", "lightning", "alchemy"];
const RELIC_TYPES: &[(&str, &str, &str)] = &[
    ("Jian", "spirit_iron_jian", "earth"),
    ("Jade Hairpin", "jade_hairpin", "earth"),
    ("Ring", "ancient_soul_ring", "heaven"),
    ("Scroll", "weeping_jade_sutra", "earth"),
    ("Bell", "silk_face_veil", "earth"),
];
const REALMS_HIST: &[&str] = &[
    "Foundation Establishment", "Core Formation", "Nascent Soul", "Soul Transformation", "Tribulation Transcendence",
];

impl WorldHistoryLedger {
    pub fn new(seed: u64, target_years: u32) -> Self {
        let mut rng = SimRng::derive(seed, streams::WORLD_HISTORY);
        let first_idx = (rng.below(ERA_TITLES.len() as u32)) as usize;
        let first = ERA_TITLES[first_idx];
        let era0 = HistoricalEra {
            id: 0,
            name: first.0.to_string(),
            start_year: 0,
            end_year: target_years.max(1),
            theme: first.1.to_string(),
            summary: format!("Year 0: The {} opens across the six provinces.", first.0),
        };
        Self {
            seed,
            rng: rng.state(),
            current_year: 0,
            target_years,
            eras: vec![era0],
            figures: Vec::new(),
            conflicts: Vec::new(),
            fallen_sects: Vec::new(),
            relics: Vec::new(),
            blood_feuds: Vec::new(),
            timeline: vec![(0, format!("Dawn of the {}.", first.0))],
            custom_sects: Vec::new(),
        }
    }

    /// Attach player-authored Custom Sects to this ledger, founding `emergence_year == 0` sects
    /// immediately on an isolated RNG sub-stream so default history remains bit-identical.
    pub fn attach_custom_sects(
        &mut self,
        specs: &[CustomSectSpec],
        reg: &ContentRegistry,
        grid: &mut OverworldGrid,
        sites: &mut Vec<OverworldSite>,
        size: crate::worldgen::ContinentSize,
    ) {
        self.custom_sects.clear();
        for (idx, raw) in specs.iter().take(8).enumerate() {
            let mut spec = raw.clone();
            let trimmed = spec.name.trim();
            spec.name = if trimmed.is_empty() {
                format!("Custom Sect #{}", idx + 1)
            } else {
                trimmed.to_string()
            };
            spec.emergence_year = spec.emergence_year.min(self.target_years.max(1000));
            let faction_id = format!("{}_{}", spec.tradition.faction_prefix(), idx + 1);
            let mut entry = CustomSectEntry {
                id: idx as u16,
                faction_id,
                spec,
                founded: false,
                fallen_ruin: false,
                site_id: None,
                power: 68,
                tile_span: 1,
                status: format!("Awaiting Yr {}", raw.emergence_year),
            };
            if entry.spec.emergence_year == 0 {
                self.found_custom_sect_entry(&mut entry, reg, grid, sites, 0);
            }
            self.custom_sects.push(entry);
        }
        if !self.custom_sects.is_empty() {
            if self.target_years == 0 {
                for cs in &mut self.custom_sects {
                    if cs.founded && !cs.fallen_ruin && cs.spec.fate_policy == CustomSectFatePolicy::ProtectedAnchor {
                        cs.power = cs.power.max(155);
                    }
                }
            }
            let pwr_map = self.custom_sect_faction_map();
            crate::worldgen::refresh_site_footprints(grid, sites, Some(&pwr_map), size, Some(reg));
            self.sync_custom_sect_spans(sites);
        }
    }

    fn custom_sect_faction_map(&self) -> std::collections::BTreeMap<String, crate::world_sim::FactionState> {
        let mut m = std::collections::BTreeMap::new();
        for cs in &self.custom_sects {
            if cs.founded && !cs.fallen_ruin {
                m.insert(
                    cs.faction_id.clone(),
                    crate::world_sim::FactionState {
                        id: cs.faction_id.clone(),
                        name: cs.spec.name.clone(),
                        goal: crate::content::FactionGoal::SecludedDao,
                        power: cs.power,
                        wealth: 60 + cs.power / 2,
                        grudges: std::collections::BTreeMap::new(),
                        wars: BTreeSet::new(),
                    },
                );
            }
        }
        m
    }

    pub(crate) fn sync_custom_sect_spans(&mut self, sites: &[OverworldSite]) {
        for cs in &mut self.custom_sects {
            if cs.fallen_ruin {
                cs.tile_span = 1;
                continue;
            }
            if let Some(sid) = cs.site_id
                && let Some(site) = sites.iter().find(|s| s.id == sid)
            {
                cs.tile_span = site.tile_span();
                if cs.power >= 145 {
                    cs.status = format!("Ascendant Grand Sect ({}T)", cs.tile_span);
                } else if cs.power >= 95 {
                    cs.status = format!("Thriving ({}T)", cs.tile_span);
                } else {
                    cs.status = format!("Founding ({}T)", cs.tile_span);
                }
            }
        }
    }

    fn found_custom_sect_entry(
        &mut self,
        entry: &mut CustomSectEntry,
        reg: &ContentRegistry,
        grid: &mut OverworldGrid,
        sites: &mut Vec<OverworldSite>,
        yr: u32,
    ) {
        if entry.founded || grid.is_empty() {
            return;
        }
        let mut crng = SimRng::derive(
            self.seed ^ ((entry.id as u64 + 1).wrapping_mul(0x51F7_A921)),
            streams::WORLD_HISTORY + 901,
        );
        let spot = find_open_wild_spot(grid, sites, &mut crng);
        let pref_biome = entry.spec.tradition.biome_id();
        let biome_id = if reg.biomes.contains_key(pref_biome) {
            pref_biome.to_string()
        } else {
            reg.biomes.keys().next().map_or_else(|| "azure_cloud_sect".to_string(), Clone::clone)
        };
        let sid = sites.len() as u16;
        sites.push(OverworldSite {
            id: sid,
            name: entry.spec.name.clone(),
            kind: SiteKind::Sect,
            faction: entry.faction_id.clone(),
            biome_id,
            realm_biome: None,
            x: spot.0,
            y: spot.1,
            danger: if entry.spec.tradition == CustomSectTradition::Demonic { 4 } else { 2 },
            prosperity: 82,
            cleared: false,
            active_event: None,
            snapshot: None,
            discovered: true,
            procedural_tag: Some(format!("custom_sect:{}", entry.id)),
            gate_rung_cleared: 0,
            footprint: Vec::new(),
        });
        let max_cs_road = (grid.width().max(grid.height()) / 2).max(75);
        if entry.spec.tradition != CustomSectTradition::Demonic
            && let Some(nearest_xy) = sites
                .iter()
                .filter(|s| s.id != sid && s.kind != SiteKind::BanditFortress && s.kind != SiteKind::SecretRealm)
                .map(|s| ((s.x - spot.0).abs() + (s.y - spot.1).abs(), (s.x, s.y)))
                .filter(|(dist, _)| *dist <= max_cs_road)
                .min_by_key(|(dist, _)| *dist)
                .map(|(_, xy)| xy)
        {
            let mut scratch = crate::worldgen::RoadPathScratch::new(grid.width(), grid.height());
            crate::worldgen::carve_overworld_road(grid, spot, nearest_xy, &mut scratch);
        }
        entry.founded = true;
        entry.site_id = Some(sid);
        entry.power = 72;
        entry.status = "Founding (1T)".to_string();
        self.timeline.push((
            yr,
            format!(
                "{} ({} · {}) raised its mountain gate at [{},{}]!",
                entry.spec.name,
                entry.spec.tradition.label(),
                entry.spec.element.label(),
                spot.0,
                spot.1
            ),
        ));
    }

    pub fn active_era_name(&self) -> &str {
        self.eras.last().map_or("Age of Dawning Meridians", |e| e.name.as_str())
    }

    pub fn active_era_theme(&self) -> &str {
        self.eras.last().map_or("", |e| e.theme.as_str())
    }

    /// Deterministically advance history by `delta_years`, carving causal ruins and terrain scars
    /// directly onto `grid` & `sites`. Calling `step_years(..., 10)` N times matches calling
    /// `step_years(..., 10*N)` identically.
    pub fn step_years(
        &mut self,
        reg: &ContentRegistry,
        grid: &mut OverworldGrid,
        sites: &mut Vec<OverworldSite>,
        delta_years: u32,
    ) {
        if delta_years == 0 {
            return;
        }
        let mut rng = SimRng::from_state(self.rng);
        let pool = reg.name_pools.get("jianghu_person");
        let faction_ids: Vec<(String, String)> = reg
            .factions
            .values()
            .filter(|f| f.id != "beasts" && f.id != "undead")
            .map(|f| (f.id.clone(), f.name.clone()))
            .collect();
        let fallback_fac = ("azure_cloud_sect".to_string(), "Azure Cloud Sect".to_string());

        for _ in 0..delta_years {
            self.current_year += 1;
            let yr = self.current_year;

            // Advance Era every 120 years cleanly.
            if yr.is_multiple_of(120) {
                if let Some(prev) = self.eras.last_mut() {
                    prev.end_year = yr;
                }
                let eid = self.eras.len() as u16;
                let pick = (eid as usize + rng.below(ERA_TITLES.len() as u32) as usize) % ERA_TITLES.len();
                let (ename, etheme) = ERA_TITLES[pick];
                let end_est = (yr + 120).max(self.target_years);
                self.eras.push(HistoricalEra {
                    id: eid,
                    name: ename.to_string(),
                    start_year: yr,
                    end_year: end_est,
                    theme: etheme.to_string(),
                    summary: format!("Year {yr}: The {ename} begins ({etheme})."),
                });
                self.timeline.push((yr, format!("A new epoch dawns: {ename}.")));
            }

            // Spawn historical prodigy / patriarch every 14 years (capped for bounded save size).
            if yr == 1 || (yr.is_multiple_of(14) && self.figures.len() < 42) {
                let clan = CLANS[rng.below(CLANS.len() as u32) as usize].to_string();
                let given = pool
                    .map(|p| names::generate(p, &mut rng))
                    .unwrap_or_else(|| format!("Elder {}", self.figures.len() + 1));
                let suffix = given.split_whitespace().last().unwrap_or(&given);
                let full_name = format!("{clan} {suffix}");
                let (fac_id, _fac_name) = faction_ids
                    .get(rng.below(faction_ids.len().max(1) as u32) as usize)
                    .unwrap_or(&fallback_fac)
                    .clone();
                let dao = DAOS[rng.below(DAOS.len() as u32) as usize].to_string();
                let realm = REALMS_HIST[rng.below(REALMS_HIST.len() as u32) as usize].to_string();
                let ep = EPITHETS[rng.below(EPITHETS.len() as u32) as usize].to_string();
                let site_id = sites
                    .get(rng.below(sites.len().max(1) as u32) as usize)
                    .map_or(0, |s| s.id);
                let fid = self.figures.len() as u32 + 1;
                self.figures.push(HistoricalFigure {
                    id: fid,
                    name: full_name.clone(),
                    clan,
                    faction: fac_id,
                    dao: dao.clone(),
                    peak_realm: realm.clone(),
                    birth_year: yr.saturating_sub(18),
                    death_year: None,
                    epithets: vec![ep.clone()],
                    deeds: vec![format!("Year {yr}: Emerged at {realm} along the {dao} Dao.")],
                    nemesis_of: None,
                    fate: FigureFate::LivingElder { site_id },
                });
                if yr == 1 || yr.is_multiple_of(28) {
                    self.timeline.push((yr, format!("{full_name} ('{ep}') rose in the {dao} Dao.")));
                }
            }

            // Year 32/95/etc.: Forge historical relic with provenance.
            if yr.is_multiple_of(48) && self.relics.len() < 16 {
                let creator_name = self
                    .figures
                    .last()
                    .map_or_else(|| "Old Artisan Lu".to_string(), |f| f.name.clone());
                let creator_dao = self.figures.last().map_or("sword", |f| f.dao.as_str());
                let (noun, base_item_id, grade) = RELIC_TYPES[rng.below(RELIC_TYPES.len() as u32) as usize];
                let adj = SECT_ADJ[rng.below(SECT_ADJ.len() as u32) as usize];
                let title = format!("{adj} {}", capitalize_first(noun));
                let era_name = self.active_era_name().to_string();
                let rid = self.relics.len() as u16;
                let site_id = sites
                    .get(rng.below(sites.len().max(1) as u32) as usize)
                    .map(|s| s.id);
                let site_name = site_id
                    .and_then(|sid| sites.get(sid as usize))
                    .map_or_else(|| "undiscovered vaults".to_string(), |s| s.name.clone());
                let hist = ItemHistory {
                    artifact_title: Some(title.clone()),
                    creator: creator_name.clone(),
                    forged_year: yr,
                    era_name: era_name.clone(),
                    past_owners: vec![creator_name.clone()],
                    notable_kills: Vec::new(),
                    provenance_events: vec![format!("Year {yr} ({era_name}): Forged in the {creator_dao} vein.")],
                };
                self.relics.push(HistoricalRelic {
                    id: rid,
                    title: title.clone(),
                    base_item_id: base_item_id.to_string(),
                    grade: grade.to_string(),
                    creator_name: creator_name.clone(),
                    forged_year: yr,
                    current_rumor: format!("Last rumored sealed near {site_name}."),
                    site_id,
                    history: hist,
                });
                self.timeline.push((yr, format!("{creator_name} quenched the {title} ({grade} grade).")));
            }

            // Year % 72: Apex Duel or Sect War leaving causal Terrain Scars & Clan Blood Feuds!
            if yr.is_multiple_of(72) && self.conflicts.len() < 12 && !grid.is_empty() {
                let is_crater = rng.chance(45);
                let scar = if is_crater {
                    TerrainScarKind::ThunderCrater
                } else {
                    TerrainScarKind::SwordScarCanyon
                };
                let spot = find_open_wild_spot(grid, sites, &mut rng);
                let cid = self.conflicts.len() as u16;
                let f1 = faction_ids
                    .get(rng.below(faction_ids.len().max(1) as u32) as usize)
                    .unwrap_or(&fallback_fac)
                    .clone();
                let f2 = faction_ids
                    .get((rng.below(faction_ids.len().max(1) as u32) as usize + 1) % faction_ids.len().max(1))
                    .unwrap_or(&fallback_fac)
                    .clone();
                let champion = self
                    .figures
                    .iter()
                    .rev()
                    .find(|f| f.death_year.is_none())
                    .map(|f| f.name.clone())
                    .unwrap_or_else(|| "a nameless Sword Immortal".to_string());
                let (cname, tag, site_label) = if is_crater {
                    (
                        format!("Calamity of {} Strike", SECT_ADJ[rng.below(SECT_ADJ.len() as u32) as usize]),
                        format!("thunder_crater:{cid}"),
                        format!("Thunder Crater ({yr} Yrs)"),
                    )
                } else {
                    (
                        format!("Cleaving of {champion}"),
                        format!("sword_scar_canyon:{cid}"),
                        format!("Sword-Scar Canyon of {champion}"),
                    )
                };

                etch_terrain_scar(grid, spot, scar);
                let sid = sites.len() as u16;
                let prov = grid.province_at(spot.0, spot.1);
                let biome_id = reg
                    .biomes
                    .get(prov.local_biome_id())
                    .or_else(|| reg.biomes.values().next())
                    .map_or_else(|| "misty_bamboo_forest".to_string(), |b| b.id.clone());
                sites.push(OverworldSite {
                    id: sid,
                    name: site_label.clone(),
                    kind: SiteKind::Wilds,
                    faction: "jianghu".to_string(),
                    biome_id,
                    realm_biome: None,
                    x: spot.0,
                    y: spot.1,
                    danger: 4,
                    prosperity: 15,
                    cleared: false,
                    active_event: None,
                    snapshot: None,
                    discovered: cid < 2,
                    procedural_tag: Some(tag),
                    gate_rung_cleared: 0,
                    footprint: Vec::new(),
                });

                let era_name = self.active_era_name().to_string();
                self.conflicts.push(HistoricalConflict {
                    id: cid,
                    name: cname.clone(),
                    kind: if is_crater { "Heavenly Calamity" } else { "Apex Clash" }.to_string(),
                    year: yr,
                    era_name,
                    attackers: f1.1.clone(),
                    defenders: f2.1.clone(),
                    x: spot.0,
                    y: spot.1,
                    scar: Some(scar),
                    site_id: Some(sid),
                    outcome: format!("{} forged in {} [{},{}].", scar.label(), prov.name(), spot.0, spot.1),
                });
                self.timeline.push((
                    yr,
                    format!("{cname}: {} scarred [{},{}] ({}).", scar.label(), spot.0, spot.1, f1.1),
                ));

                // Forge a generational clan blood feud if distinct factions clashed.
                if f1.0 != f2.0 && self.blood_feuds.len() < 8 {
                    let c_a = CLANS[rng.below(CLANS.len() as u32) as usize].to_string();
                    let mut c_b = CLANS[rng.below(CLANS.len() as u32) as usize].to_string();
                    if c_a == c_b {
                        c_b = "Gu".to_string();
                    }
                    self.blood_feuds.push(BloodFeudRecord {
                        clan_a: c_a.clone(),
                        clan_b: c_b.clone(),
                        faction_a: f1.0,
                        faction_b: f2.0,
                        origin_year: yr,
                        cause: format!("Elders slain during the {cname}"),
                        intensity: 65 + (yr % 25) as i32,
                    });
                }
            }

            // Year % 85: Razed Sect -> causal ruin on the overworld map + dead Patriarch + lost manual!
            if yr.is_multiple_of(85) && self.fallen_sects.len() < 8 && !grid.is_empty() {
                let adj = SECT_ADJ[(self.fallen_sects.len() + rng.below(SECT_ADJ.len() as u32) as usize) % SECT_ADJ.len()];
                let noun = SECT_NOUN[rng.below(SECT_NOUN.len() as u32) as usize];
                let sect_name = format!("{adj} {noun}");
                let spot = find_open_wild_spot(grid, sites, &mut rng);
                let rec_id = self.fallen_sects.len() as u16;
                let site_id = sites.len() as u16;
                let ruin_biome = if reg.biomes.contains_key("fallen_immortal_ruins") {
                    "fallen_immortal_ruins"
                } else {
                    reg.biomes.keys().next().map_or("misty_bamboo_forest", String::as_str)
                };

                // Assign or mint the Patriarch figure who died defending this sect.
                let (pid, pname, pdao) = if let Some(fig) = self.figures.iter_mut().find(|f| f.death_year.is_none()) {
                    fig.death_year = Some(yr);
                    fig.fate = FigureFate::SlainPatriarchInRuin { site_id, sect_name: sect_name.clone() };
                    fig.deeds.push(format!("Year {yr}: Slain defending {sect_name}; soul sealed beside their manual."));
                    (fig.id, fig.name.clone(), fig.dao.clone())
                } else {
                    let pname = format!("{} Ancestor", CLANS[rng.below(CLANS.len() as u32) as usize]);
                    let pdao = DAOS[rng.below(DAOS.len() as u32) as usize].to_string();
                    let pid = self.figures.len() as u32 + 1;
                    self.figures.push(HistoricalFigure {
                        id: pid,
                        name: pname.clone(),
                        clan: "Shen".to_string(),
                        faction: "jianghu".to_string(),
                        dao: pdao.clone(),
                        peak_realm: "Nascent Soul".to_string(),
                        birth_year: yr.saturating_sub(90),
                        death_year: Some(yr),
                        epithets: vec!["Slain Patriarch".to_string()],
                        deeds: vec![format!("Year {yr}: Perished as {sect_name} burned.")],
                        nemesis_of: None,
                        fate: FigureFate::SlainPatriarchInRuin { site_id, sect_name: sect_name.clone() },
                    });
                    (pid, pname, pdao)
                };

                let destroyer = faction_ids
                    .get(rng.below(faction_ids.len().max(1) as u32) as usize)
                    .unwrap_or(&fallback_fac)
                    .1
                    .clone();
                let lost_manual_name = format!("{adj} {} Scripture", capitalize_first(&pdao));
                let relic_name = format!("Patriarch {pname}'s {adj} Blade");
                let relic_id = self.relics.len() as u16;
                let era_name = self.active_era_name().to_string();

                sites.push(OverworldSite {
                    id: site_id,
                    name: format!("Ruins of {sect_name}"),
                    kind: SiteKind::SecretRealm,
                    faction: "undead".to_string(),
                    biome_id: ruin_biome.to_string(),
                    realm_biome: None,
                    x: spot.0,
                    y: spot.1,
                    danger: 5,
                    prosperity: 10,
                    cleared: false,
                    active_event: None,
                    snapshot: None,
                    discovered: rec_id < 2,
                    procedural_tag: Some(format!("causal_ruin:{rec_id}")),
                    gate_rung_cleared: 0,
                    footprint: Vec::new(),
                });

                self.fallen_sects.push(FallenSectRecord {
                    id: rec_id,
                    sect_name: sect_name.clone(),
                    patriarch_id: pid,
                    patriarch_name: pname.clone(),
                    dao: pdao.clone(),
                    lost_manual_name: lost_manual_name.clone(),
                    relic_name: relic_name.clone(),
                    founded_year: yr.saturating_sub(rng.range_inclusive(40, 80) as u32),
                    fall_year: yr,
                    destroyer_faction: destroyer.clone(),
                    x: spot.0,
                    y: spot.1,
                    site_id,
                });

                self.relics.push(HistoricalRelic {
                    id: relic_id,
                    title: relic_name.clone(),
                    base_item_id: "spirit_iron_jian".to_string(),
                    grade: "earth".to_string(),
                    creator_name: pname.clone(),
                    forged_year: yr.saturating_sub(15),
                    current_rumor: format!("Entombed in Ruins of {sect_name} [{},{}].", spot.0, spot.1),
                    site_id: Some(site_id),
                    history: ItemHistory {
                        artifact_title: Some(relic_name.clone()),
                        creator: pname.clone(),
                        forged_year: yr.saturating_sub(15),
                        era_name,
                        past_owners: vec![pname.clone()],
                        notable_kills: vec![format!("Defended {sect_name} gates (Yr {yr})")],
                        provenance_events: vec![format!("Year {yr}: Buried beneath Ruins of {sect_name} after {destroyer} siege.")],
                    },
                });
                self.timeline.push((
                    yr,
                    format!("{sect_name} razed by {destroyer}! Patriarch {pname} fell at [{},{}].", spot.0, spot.1),
                ));
            }

            // Periodically turn surviving elders into Ring Souls, Sealed Ancients, or Ascended Immortals.
            if yr.is_multiple_of(55)
                && let Some(idx) = self
                    .figures
                    .iter()
                    .position(|f| f.death_year.is_none() && yr.saturating_sub(f.birth_year) >= 45)
            {
                let roll = rng.below(100);
                let sid = sites
                    .get(rng.below(sites.len().max(1) as u32) as usize)
                    .map_or(0, |s| s.id);
                let sealer = faction_ids
                    .get(rng.below(faction_ids.len().max(1) as u32) as usize)
                    .unwrap_or(&fallback_fac)
                    .1
                    .clone();
                let fig = &mut self.figures[idx];
                fig.death_year = Some(yr);
                if roll < 38 {
                    let ring_title = format!("Antique Soul Ring of {}", fig.name);
                    fig.fate = FigureFate::RemnantRingSoul {
                        relic_name: ring_title,
                        grudge_against: sealer,
                    };
                    fig.deeds.push(format!("Year {yr}: Body shattered; residual soul retreated into an antique ring."));
                    self.timeline.push((yr, format!("{}'s shattered spirit fused into an antique ring.", fig.name)));
                } else if roll < 72 {
                    fig.fate = FigureFate::SealedAncient { site_id: sid, sealer_faction: sealer.clone() };
                    fig.deeds.push(format!("Year {yr}: Bound beneath Nine-Chain Seals by {sealer}."));
                    self.timeline.push((yr, format!("{} was sealed underground by {sealer}.", fig.name)));
                } else if roll < 88 {
                    fig.fate = FigureFate::AscendedImmortal;
                    fig.deeds.push(format!("Year {yr}: Pierced the Nine Heavens under Violet Tribulation."));
                    self.timeline.push((yr, format!("{} ascended into the Immortal Planes.", fig.name)));
                } else {
                    fig.fate = FigureFate::PassedOfAge;
                    fig.deeds.push(format!("Year {yr}: Exhausted lifespan in quiet seclusion."));
                }
            }
            // Step player-authored Custom Sects on an isolated RNG sub-stream (zero drift when empty!).
            if !self.custom_sects.is_empty() {
                let mut founded_this_yr = Vec::new();
                let mut evolve_this_yr = Vec::new();
                for (i, cs) in self.custom_sects.iter().enumerate() {
                    if !cs.founded && yr >= cs.spec.emergence_year {
                        founded_this_yr.push(i);
                    } else if cs.founded && !cs.fallen_ruin && yr > cs.spec.emergence_year && (yr - cs.spec.emergence_year).is_multiple_of(40) {
                        evolve_this_yr.push(i);
                    }
                }
                for i in founded_this_yr {
                    let mut entry = self.custom_sects[i].clone();
                    self.found_custom_sect_entry(&mut entry, reg, grid, sites, yr);
                    self.custom_sects[i] = entry;
                }
                for i in evolve_this_yr {
                    let mut crng = SimRng::derive(
                        self.seed ^ ((i as u64 + 1).wrapping_mul(0x9E37_79B9)) ^ (yr as u64).wrapping_mul(0xBF58_476D),
                        streams::WORLD_HISTORY + 977,
                    );
                    let policy = self.custom_sects[i].spec.fate_policy;
                    let sname = self.custom_sects[i].spec.name.clone();
                    let elem = self.custom_sects[i].spec.element.label().to_string();
                    let sid_opt = self.custom_sects[i].site_id;
                    let fac_id = self.custom_sects[i].faction_id.clone();
                    let age_yrs = yr.saturating_sub(self.custom_sects[i].spec.emergence_year);
                    let should_fall = policy == CustomSectFatePolicy::OrganicHistory
                        && age_yrs >= 40
                        && crng.chance(18);
                    if should_fall && let Some(sid) = sid_opt {
                        let rec_id = self.fallen_sects.len() as u16;
                        let ruin_biome = if reg.biomes.contains_key("fallen_immortal_ruins") {
                            "fallen_immortal_ruins"
                        } else {
                            reg.biomes.keys().next().map_or("misty_bamboo_forest", String::as_str)
                        };
                        let (sx, sy) = if let Some(s) = sites.iter_mut().find(|s| s.id == sid) {
                            s.name = format!("Ruins of {sname}");
                            s.kind = SiteKind::SecretRealm;
                            s.faction = "undead".to_string();
                            s.biome_id = ruin_biome.to_string();
                            s.danger = 6;
                            s.footprint.clear();
                            s.procedural_tag = Some(format!("causal_ruin:{rec_id}"));
                            (s.x, s.y)
                        } else {
                            (0, 0)
                        };
                        let pname = format!("{} Ancestor", CLANS[crng.below(CLANS.len() as u32) as usize]);
                        let pid = self.figures.len() as u32 + 1;
                        self.figures.push(HistoricalFigure {
                            id: pid,
                            name: pname.clone(),
                            clan: pname.split_whitespace().next().unwrap_or("Shen").to_string(),
                            faction: fac_id,
                            dao: elem.to_ascii_lowercase(),
                            peak_realm: "Core Formation".to_string(),
                            birth_year: yr.saturating_sub(80),
                            death_year: Some(yr),
                            epithets: vec!["Slain Founder".to_string()],
                            deeds: vec![format!("Year {yr}: Fell defending {sname}.")],
                            nemesis_of: None,
                            fate: FigureFate::SlainPatriarchInRuin { site_id: sid, sect_name: sname.clone() },
                        });
                        let lost_manual_name = format!("{sname} {elem} Scripture");
                        let relic_name = format!("{sname} Founder's Blade");
                        let founded_year = self.custom_sects[i].spec.emergence_year;
                        let destroyer = faction_ids
                            .get(crng.below(faction_ids.len().max(1) as u32) as usize)
                            .unwrap_or(&fallback_fac)
                            .1
                            .clone();
                        self.fallen_sects.push(FallenSectRecord {
                            id: rec_id,
                            sect_name: sname.clone(),
                            patriarch_id: pid,
                            patriarch_name: pname.clone(),
                            dao: elem.to_ascii_lowercase(),
                            lost_manual_name: lost_manual_name.clone(),
                            relic_name: relic_name.clone(),
                            founded_year,
                            fall_year: yr,
                            destroyer_faction: destroyer.clone(),
                            x: sx,
                            y: sy,
                            site_id: sid,
                        });
                        let relic_id = self.relics.len() as u16;
                        let era_name = self.active_era_name().to_string();
                        self.relics.push(HistoricalRelic {
                            id: relic_id,
                            title: relic_name.clone(),
                            base_item_id: "spirit_iron_jian".to_string(),
                            grade: "earth".to_string(),
                            creator_name: pname.clone(),
                            forged_year: yr.saturating_sub(12),
                            current_rumor: format!("Entombed in Ruins of {sname} [{sx},{sy}]."),
                            site_id: Some(sid),
                            history: ItemHistory {
                                artifact_title: Some(relic_name),
                                creator: pname,
                                forged_year: yr.saturating_sub(12),
                                era_name,
                                past_owners: vec![sname.clone()],
                                notable_kills: Vec::new(),
                                provenance_events: vec![format!("Year {yr}: Lost when {destroyer} razed {sname}.")],
                            },
                        });
                        self.custom_sects[i].fallen_ruin = true;
                        self.custom_sects[i].tile_span = 1;
                        self.custom_sects[i].status = "Fallen Ruin (Explorable)".to_string();
                        self.timeline.push((
                            yr,
                            format!("{sname} fell to {destroyer}! Its ruins at [{sx},{sy}] now guard {lost_manual_name}."),
                        ));
                    } else {
                        let growth = if policy == CustomSectFatePolicy::ProtectedAnchor { 28 } else { 32 };
                        self.custom_sects[i].power = (self.custom_sects[i].power + growth).min(185);
                        if crng.chance(50) {
                            self.timeline.push((
                                yr,
                                format!("{sname} hosted a grand {elem}-Dao assembly (Power {}).", self.custom_sects[i].power),
                            ));
                        }
                    }
                }
            }
        }

        if !self.custom_sects.is_empty() && !grid.is_empty() {
            if self.current_year >= self.target_years || self.target_years == 0 {
                for cs in &mut self.custom_sects {
                    if cs.founded && !cs.fallen_ruin && cs.spec.fate_policy == CustomSectFatePolicy::ProtectedAnchor {
                        cs.power = cs.power.max(155);
                    }
                }
            }
            let sz = match grid.width() {
                0..=120 => crate::worldgen::ContinentSize::Compact,
                121..=250 => crate::worldgen::ContinentSize::Continental,
                251..=350 => crate::worldgen::ContinentSize::Grand,
                _ => crate::worldgen::ContinentSize::Mythic,
            };
            let pwr_map = self.custom_sect_faction_map();
            crate::worldgen::refresh_site_footprints(grid, sites, Some(&pwr_map), sz, Some(reg));
            self.sync_custom_sect_spans(sites);
        }

        if let Some(last) = self.eras.last_mut()
            && self.current_year > last.end_year
        {
            last.end_year = self.current_year;
        }
        self.rng = rng.state();
    }

    /// Format any of the 5 Legends Encyclopedia categories (`0..5`) for modal/UI display.
    /// Returns `(text, is_highlight)`.
    pub fn encyclopedia_lines(&self, category: usize) -> Vec<(String, bool)> {
        let mut lines = Vec::new();
        match category % 5 {
            0 => {
                lines.push((format!("World Chronicle, Year {} (Era: {})", self.current_year, self.active_era_name()), true));
                for era in &self.eras {
                    lines.push((format!("  [Yr {}..{}] {}, {}", era.start_year, era.end_year, era.name, era.theme), false));
                }
                lines.push((String::new(), false));
                lines.push(("Landmark Historical Events:".to_string(), true));
                for (yr, ev) in self.timeline.iter().rev().take(24) {
                    lines.push((format!("  [Yr {yr:>3}] {ev}"), false));
                }
            }
            1 => {
                lines.push((format!("Historical Figures & Bloodline Clans ({} recorded):", self.figures.len()), true));
                for f in self.figures.iter().rev().take(20) {
                    let span = match f.death_year {
                        Some(d) => format!("Yr {}–{}", f.birth_year, d),
                        None => format!("Yr {}–Present", f.birth_year),
                    };
                    let ep = f.epithets.first().map_or("", String::as_str);
                    lines.push((format!("  {} '{}' [{}; Clan {}; {} · {span}]", f.name, ep, f.peak_realm, f.clan, f.dao), true));
                    lines.push((format!("    Status: {}", f.fate.label()), false));
                }
                if !self.blood_feuds.is_empty() {
                    lines.push((String::new(), false));
                    lines.push(("Inherited Multi-Generational Clan Blood Feuds:".to_string(), true));
                    for fe in &self.blood_feuds {
                        lines.push((format!("  Clan {} vs Clan {} (Yr {} · Intensity {}): {}", fe.clan_a, fe.clan_b, fe.origin_year, fe.intensity, fe.cause), false));
                    }
                }
            }
            2 => {
                lines.push((format!("Wars, Calamities & Etched Terrain Scars ({} conflicts):", self.conflicts.len()), true));
                if self.conflicts.is_empty() {
                    lines.push(("  No major calamities etched yet, advance past Year 72.".to_string(), false));
                }
                for c in self.conflicts.iter().rev() {
                    let scar = c.scar.map_or("No scar", TerrainScarKind::label);
                    lines.push((format!("  [Yr {} · {}] {} ({} vs {})", c.year, c.era_name, c.name, c.attackers, c.defenders), true));
                    lines.push((format!("    Scar [{},{}] ({scar}): {}", c.x, c.y, c.outcome), false));
                }
            }
            3 => {
                lines.push((format!("Fallen Sects, Dynasties & Explorable Ruins ({} razed):", self.fallen_sects.len()), true));
                if self.fallen_sects.is_empty() {
                    lines.push(("  No sects razed yet, advance past Year 85.".to_string(), false));
                }
                for fs in self.fallen_sects.iter().rev() {
                    lines.push((format!("  Ruins of {} [{},{}], Founded Yr {}, Razed Yr {} by {}", fs.sect_name, fs.x, fs.y, fs.founded_year, fs.fall_year, fs.destroyer_faction), true));
                    lines.push((format!("    Slain Patriarch: {} ({} Dao) | Lost Manual: {} | Relic: {}", fs.patriarch_name, fs.dao, fs.lost_manual_name, fs.relic_name), false));
                }
            }
            _ => {
                lines.push((format!("Famous Relics, Lost Manuals & Provenance Rumors ({}):", self.relics.len()), true));
                for r in self.relics.iter().rev().take(18) {
                    lines.push((format!("  {} [{} grade · Forged Yr {} by {}]", r.title, r.grade, r.forged_year, r.creator_name), true));
                    lines.push((format!("    Rumor: {}", r.current_rumor), false));
                }
            }
        }
        lines
    }
}

fn capitalize_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
    }
}

fn find_open_wild_spot(grid: &OverworldGrid, sites: &[OverworldSite], rng: &mut SimRng) -> (i32, i32) {
    let (w, h) = (grid.width(), grid.height());
    let occupied: BTreeSet<(i32, i32)> = sites.iter().map(|s| (s.x, s.y)).collect();
    for _ in 0..80 {
        let x = rng.range_inclusive(4, (w - 5).max(5));
        let y = rng.range_inclusive(4, (h - 5).max(5));
        if !occupied.contains(&(x, y)) && grid.get(x, y).walkable_on_foot() {
            return (x, y);
        }
    }
    ((w / 2 + 6).min(w - 3), (h / 2 + 4).min(h - 3))
}

fn etch_terrain_scar(grid: &mut OverworldGrid, center: (i32, i32), kind: TerrainScarKind) {
    let (w, h) = (grid.width(), grid.height());
    match kind {
        TerrainScarKind::SwordScarCanyon => {
            for step in -3..=3 {
                let x = (center.0 + step).clamp(1, w - 2);
                let y = (center.1 + step / 2).clamp(1, h - 2);
                if step == 0 {
                    grid.set(x, y, OverworldTerrain::SpiritValley);
                } else {
                    grid.set(x, y, OverworldTerrain::Hills);
                }
                if y + 1 < h - 1 && step.abs() <= 2 {
                    grid.set(x, y + 1, OverworldTerrain::HighPeaks);
                }
            }
        }
        TerrainScarKind::ThunderCrater => {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let x = (center.0 + dx).clamp(1, w - 2);
                    let y = (center.1 + dy).clamp(1, h - 2);
                    if dx == 0 && dy == 0 {
                        grid.set(x, y, OverworldTerrain::SpiritValley);
                    } else {
                        grid.set(x, y, OverworldTerrain::Hills);
                    }
                }
            }
        }
    }
}
