//! The Jianghu: overworld map, regional zones, faction dynamics, off-screen NPC lives,
//! world events (tournaments, beast tides, secret realms, heavenfall), and chronicles.
//!
//! `WorldState` owns an isolated `RngState` derived from `streams::WORLD_SIM` so background
//! world events never perturb local chunk gameplay/mapgen RNG for existing seeds.

use crate::components::*;
use crate::content::{BiomeKind, ContentRegistry, FactionGoal, Tier};
use crate::dungeon::{Dungeon, rows_to_tileset, tileset_rows};
use crate::fov::TileSet;
use crate::grid::{GridPos, Tile, TileMap};
use crate::names;
use crate::rng::{RngState, SimRng, streams};
use crate::save::{EntitySave, save_entity, spawn_entities};
use crate::sim::{ActiveBiome, Simulation, ZoneName};
use crate::surfaces::SurfaceMap;
use crate::systems::{GameTime, PlayerVision, TICKS_PER_DAY, push_log};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub use crate::worldgen::{OVERWORLD_H, OVERWORLD_W};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SiteKind {
    Village,
    MarketTown,
    ImperialCapital,
    Sect,
    BanditFortress,
    SecretRealm,
    Wilds,
}

impl SiteKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Village => "Village",
            Self::MarketTown => "Market Town",
            Self::ImperialCapital => "Imperial Capital",
            Self::Sect => "Sect",
            Self::BanditFortress => "Stronghold",
            Self::SecretRealm => "Secret Realm",
            Self::Wilds => "Spirit Wilds",
        }
    }

    pub fn symbol(self) -> char {
        match self {
            Self::Village => 'V',
            Self::MarketTown => 'M',
            Self::ImperialCapital => 'K',
            Self::Sect => 'S',
            Self::BanditFortress => 'B',
            Self::SecretRealm => 'R',
            Self::Wilds => 'W',
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SiteSnapshot {
    pub biome: String,
    pub zone_name: String,
    pub dungeon: Dungeon,
    pub active_map: Vec<String>,
    pub active_explored: Vec<String>,
    pub active_entities: Vec<EntitySave>,
    pub active_surfaces: SurfaceMap,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WildernessCellSnapshot {
    pub x: i32,
    pub y: i32,
    pub snapshot: SiteSnapshot,
}

#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct PendingOverlandStep(pub Option<(i32, i32, GridPos)>);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OverworldSite {
    pub id: u16,
    pub name: String,
    pub kind: SiteKind,
    pub faction: String,
    pub biome_id: String,
    pub realm_biome: Option<String>,
    pub x: i32,
    pub y: i32,
    pub danger: u8,
    pub prosperity: i32,
    pub cleared: bool,
    pub active_event: Option<String>,
    pub snapshot: Option<SiteSnapshot>,
    #[serde(default)]
    pub discovered: bool,
    #[serde(default)]
    pub procedural_tag: Option<String>,
    #[serde(default)]
    pub gate_rung_cleared: u8,
    /// Extra claimed overworld `(x, y)` tiles beyond `(self.x, self.y)` for growing sects & Imperial Capitals.
    #[serde(default)]
    pub footprint: Vec<(i32, i32)>,
}

impl OverworldSite {
    /// True if `(tx, ty)` is the core anchor or any claimed multi-tile district cell of this site.
    pub fn occupies(&self, tx: i32, ty: i32) -> bool {
        (self.x == tx && self.y == ty) || self.footprint.iter().any(|&(fx, fy)| fx == tx && fy == ty)
    }

    /// Total overworld tile span (`1` base + extra claimed district tiles).
    pub fn tile_span(&self) -> usize {
        1 + self.footprint.len()
    }

    /// Resolve the overworld pixel-art sprite key and optional district label for cell `(tx, ty)`.
    pub fn district_info(&self, tx: i32, ty: i32, is_immortal: bool) -> Option<(&'static str, &'static str)> {
        if tx == self.x && ty == self.y {
            return Some(match self.kind {
                SiteKind::ImperialCapital => ("ow_capital_palace", "Forbidden Dragon-Throne Palace"),
                SiteKind::Sect if is_immortal => ("ow_immortal_palace", "Celestial Sanctuary"),
                SiteKind::Sect if self.faction == "golden_bell_monastery" || self.faction.starts_with("custom_monastery_") => {
                    ("ow_monastery", "Golden Bell Pagoda & Precept Courtyard")
                }
                SiteKind::Sect if self.faction == "beggars_sect" || self.faction.starts_with("custom_beggar_") => {
                    ("ow_beggar_camp", "Nine-Knot Assembly & Bonfire Court")
                }
                SiteKind::Sect if self.faction.starts_with("custom_demonic_") => {
                    ("ow_bandit_stronghold", "Unorthodox Bastion & Blood Gate")
                }
                SiteKind::Sect => ("ow_sect_gate", "Mountain Gate & Main Peak"),
                SiteKind::BanditFortress => ("ow_bandit_stronghold", "Chieftain's Stronghold Hall"),
                SiteKind::Village => ("ow_village", ""),
                SiteKind::MarketTown => ("ow_market_town", ""),
                SiteKind::SecretRealm | SiteKind::Wilds if self.danger >= 7 => {
                    ("ow_forbidden_ground", "Forbidden Ground Rift")
                }
                SiteKind::SecretRealm | SiteKind::Wilds => ("ow_secret_realm", ""),
            });
        }
        let idx = self.footprint.iter().position(|&(fx, fy)| fx == tx && fy == ty)?;
        let (dx, dy) = (tx - self.x, ty - self.y);
        Some(match self.kind {
            SiteKind::ImperialCapital => match (dx, dy) {
                (0, 1) => ("ow_capital_gate", "Vermilion South Gate"),
                (0, -1) => ("ow_capital_gate", "Northern Xuanwu Gate"),
                (-1, 0) => ("ow_capital_ministry", "Six-Ministries Yamen Ward"),
                (1, 0) => ("ow_capital_ministry", "Grand Imperial Bazaar"),
                _ => ("ow_capital_tower", "Imperial Wall & Watchtower"),
            },
            SiteKind::BanditFortress => ("ow_bandit_bastion", "Raider Palisade Bastion"),
            SiteKind::Sect => match idx % 3 {
                0 => ("ow_sect_hall", "Elder & Scripture Hall"),
                1 => ("ow_sect_forge_pill", "Alchemy & Forge Peak"),
                _ => ("ow_sect_quarters", "Disciple Courtyard Ward"),
            },
            _ => ("ow_market_town", "Outer Ward"),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionState {
    pub id: String,
    pub name: String,
    pub goal: FactionGoal,
    pub power: i32,
    pub wealth: i32,
    pub grudges: BTreeMap<String, i32>,
    pub wars: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundNpc {
    pub id: u64,
    pub name: String,
    pub faction: String,
    pub site_id: u16,
    pub realm_idx: usize,
    pub age: u32,
    pub lifespan: u32,
    pub spouse: Option<u64>,
    pub children: Vec<u64>,
    pub rival: Option<u64>,
    pub alive: bool,
    pub titles: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChronicleEntry {
    pub day: u32,
    pub category: String,
    pub text: String,
}

#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldState {
    pub rng: RngState,
    pub current_site: u16,
    #[serde(default)]
    pub overland_active: bool,
    #[serde(default)]
    pub overworld_pos: Option<(i32, i32)>,
    #[serde(default)]
    pub active_district: Option<(i32, i32)>,
    #[serde(default)]
    pub district_snapshots: Vec<WildernessCellSnapshot>,
    #[serde(default)]
    pub wilderness_snapshots: Vec<WildernessCellSnapshot>,
    #[serde(default)]
    pub wilderness_dirty: bool,
    pub last_simulated_day: u32,
    pub next_npc_id: u64,
    pub day_age_accum: u32,
    pub sites: Vec<OverworldSite>,
    pub factions: BTreeMap<String, FactionState>,
    pub npcs: Vec<BackgroundNpc>,
    pub chronicles: Vec<ChronicleEntry>,
    pub legends: Vec<String>,
    pub pending_heavenfall_site: Option<u16>,
    #[serde(default)]
    pub grid: crate::worldgen::OverworldGrid,
    #[serde(default)]
    pub in_overworld_map: bool,
    #[serde(default)]
    pub sword_flight: bool,
    #[serde(default)]
    pub flight_step_parity: u8,
    #[serde(default)]
    pub overworld_explored: Vec<String>,
    #[serde(default)]
    pub overworld_party: Vec<EntitySave>,
    #[serde(default)]
    pub roving_parties: Vec<crate::overworld_map::RovingParty>,
    #[serde(default)]
    pub active_skirmish: Option<(i32, i32)>,
    #[serde(default)]
    pub deeded_cells: BTreeSet<(i32, i32)>,
    #[serde(default)]
    pub dongfu_parcels: Vec<(i32, i32, u16)>,
    #[serde(default)]
    pub dongfu_vein_tiers: Vec<(i32, i32, u8)>,
    #[serde(default)]
    pub dongfu_resonance_element: Option<crate::content::Element>,
    #[serde(default)]
    pub dongfu_resonance_tier: u8,
    #[serde(default)]
    pub dongfu_vein_last_harvest_day: Vec<(i32, i32, u32)>,
    #[serde(default)]
    pub ancestral_dongfu_notes: Vec<String>,
    #[serde(default)]
    pub active_duel: Option<crate::duels::ActiveHonorDuel>,
    #[serde(default)]
    pub active_tournament: Option<crate::duels::ActiveTournament>,
    #[serde(default)]
    pub pending_sore_loser_ambush: Option<String>,
    #[serde(default)]
    pub has_impostor_decoy: bool,
    #[serde(default)]
    pub rumors: Vec<crate::duels::RumorEntry>,
    #[serde(default)]
    pub deeds_recorded: Vec<String>,
    #[serde(default)]
    pub history: crate::world_history::WorldHistoryLedger,
    #[serde(default = "one_u32_ws")]
    pub next_basement_id: u32,
    #[serde(default)]
    pub basements: BTreeMap<u32, SiteSnapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basement_return: Option<(u32, GridPos, SiteSnapshot)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auction_hall_return: Option<(GridPos, SiteSnapshot)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palace_return: Option<(GridPos, SiteSnapshot)>,
    #[serde(default)]
    pub minor_roads_stitched: bool,
    #[serde(default)]
    pub ambush_cooldown_steps: u8,
    /// Batch F: Per-world procedural sect/faction quirks, taboos & eccentricities.
    #[serde(default)]
    pub faction_quirks: BTreeMap<String, crate::proc_systems::FactionWorldQuirk>,
    /// Batch F: Per-site combinatorial Secret Realm profiles (`site_id -> profile`).
    #[serde(default)]
    pub realm_profiles: BTreeMap<u16, crate::proc_systems::SecretRealmProfile>,
    /// Batch C: Daily teahouse rumor cooldown (`last_teahouse_day`).
    #[serde(default)]
    pub last_teahouse_day: u32,
    /// Batch C: Pending siege warning probing `player_sect` (`(attacker_name, day)`).
    #[serde(default)]
    pub pending_sect_siege: Option<(String, u32)>,
}

fn one_u32_ws() -> u32 {
    1
}

impl Default for WorldState {
    fn default() -> Self {
        let mut rng = SimRng::derive(1, streams::WORLD_SIM);
        Self {
            rng: rng.state(),
            current_site: 0,
            overland_active: false,
            overworld_pos: None,
            active_district: None,
            district_snapshots: Vec::new(),
            wilderness_snapshots: Vec::new(),
            wilderness_dirty: false,
            last_simulated_day: 0,
            next_npc_id: 1_000_000,
            day_age_accum: 0,
            sites: Vec::new(),
            factions: BTreeMap::new(),
            npcs: Vec::new(),
            chronicles: Vec::new(),
            legends: Vec::new(),
            pending_heavenfall_site: {
                let _ = rng.range_inclusive(0, 1);
                None
            },
            grid: crate::worldgen::OverworldGrid::default(),
            in_overworld_map: false,
            sword_flight: false,
            flight_step_parity: 0,
            overworld_explored: Vec::new(),
            overworld_party: Vec::new(),
            roving_parties: Vec::new(),
            active_skirmish: None,
            deeded_cells: BTreeSet::new(),
            dongfu_parcels: Vec::new(),
            dongfu_vein_tiers: Vec::new(),
            dongfu_resonance_element: None,
            dongfu_resonance_tier: 0,
            dongfu_vein_last_harvest_day: Vec::new(),
            ancestral_dongfu_notes: Vec::new(),
            next_basement_id: 1,
            basements: BTreeMap::new(),
            basement_return: None,
            auction_hall_return: None,
            palace_return: None,
            active_duel: None,
            active_tournament: None,
            pending_sore_loser_ambush: None,
            has_impostor_decoy: false,
            rumors: Vec::new(),
            deeds_recorded: Vec::new(),
            history: crate::world_history::WorldHistoryLedger::default(),
            minor_roads_stitched: false,
            ambush_cooldown_steps: 0,
            faction_quirks: BTreeMap::new(),
            realm_profiles: BTreeMap::new(),
            last_teahouse_day: 0,
            pending_sect_siege: None,
        }
    }
}

impl WorldState {
    /// Build the Jianghu overworld map, factions, and named off-screen cultivators cleanly
    /// using an isolated `WORLD_SIM` RNG stream so local floor/combat RNG stays unchanged.
    pub fn seeded(seed: u64, start_biome_id: &str, start_zone_name: &str, reg: &ContentRegistry) -> Self {
        Self::seeded_with_size(
            seed,
            start_biome_id,
            start_zone_name,
            reg,
            crate::worldgen::ContinentSize::Continental,
        )
    }

    pub fn seeded_with_size(
        seed: u64,
        start_biome_id: &str,
        start_zone_name: &str,
        reg: &ContentRegistry,
        continent_size: crate::worldgen::ContinentSize,
    ) -> Self {
        Self::seeded_full(seed, start_biome_id, start_zone_name, reg, continent_size, 400)
    }

    pub fn seeded_full(
        seed: u64,
        start_biome_id: &str,
        start_zone_name: &str,
        reg: &ContentRegistry,
        continent_size: crate::worldgen::ContinentSize,
        history_years: u32,
    ) -> Self {
        Self::seeded_full_configured(
            seed,
            start_biome_id,
            start_zone_name,
            reg,
            continent_size,
            history_years,
            crate::worldgen::WorldGenDensity::default(),
            &[],
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn seeded_full_configured(
        seed: u64,
        start_biome_id: &str,
        start_zone_name: &str,
        reg: &ContentRegistry,
        continent_size: crate::worldgen::ContinentSize,
        history_years: u32,
        density: crate::worldgen::WorldGenDensity,
        custom_sects: &[crate::world_history::CustomSectSpec],
    ) -> Self {
        let mut rng = SimRng::derive(seed, streams::WORLD_SIM);

        let mut factions = BTreeMap::new();
        for f in reg.factions.values() {
            let mut grudges = BTreeMap::new();
            for r in &f.rivals {
                grudges.insert(r.clone(), 40);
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

        let start_kind = reg
            .biomes
            .get(start_biome_id)
            .map_or(SiteKind::Village, |b| match b.kind {
                BiomeKind::Settlement => SiteKind::Village,
                BiomeKind::Realm => SiteKind::SecretRealm,
            });
        let start_faction = match start_biome_id {
            "azure_cloud_sect" => "azure_cloud_sect",
            "market_town" => "emerald_market",
            "black_wind_stronghold" => "black_wind_bandits",
            "misty_bamboo_forest" => "beasts",
            "river_village" => "willow_ford",
            _ => "undead",
        };
        let realm_fallback = reg
            .biomes
            .values()
            .find(|b| b.kind == BiomeKind::Realm && b.spawn_weight > 0)
            .map(|b| b.id.clone());

        let start_realm_biome = if start_kind == SiteKind::Village {
            realm_fallback
        } else {
            None
        };
        let (mut grid, mut sites) = crate::worldgen::generate_world_map_configured(
            seed,
            start_zone_name,
            start_kind,
            start_faction,
            start_biome_id,
            start_realm_biome,
            reg,
            continent_size,
            density,
        );
        // Seed roving parties & base Jianghu roster before weaving history so WORLD_SIM RNG stays isolated.
        let mut roving_parties = crate::overworld_map::seed_roving_parties(&grid, &sites, &mut rng);

        let mortal_realms: Vec<_> = reg.realm_ladder().into_iter().filter(|r| r.tier == Tier::Mortal).collect();
        let pool = reg.name_pools.get("jianghu_person");
        let npc_factions = ["azure_cloud_sect", "emerald_market", "willow_ford", "black_wind_bandits", "jianghu"];
        let mut npcs = Vec::new();
        let mut next_npc_id = 1_000_000u64;
        for i in 0..16u64 {
            let fac = npc_factions[(i as usize) % npc_factions.len()];
            let name = pool.map_or_else(|| format!("Cultivator #{i}"), |p| names::generate(p, &mut rng));
            let max_idx = mortal_realms.len().saturating_sub(1).min(4);
            let realm_idx = rng.range_inclusive(0, max_idx.max(1) as i32) as usize;
            let lifespan = mortal_realms.get(realm_idx).map_or(80, |r| r.lifespan);
            let age = rng.range_inclusive(18, (lifespan * 4 / 5).max(20) as i32) as u32;
            let site_id = sites
                .iter()
                .find(|s| s.faction == fac)
                .map_or(0, |s| s.id);
            npcs.push(BackgroundNpc {
                id: next_npc_id,
                name,
                faction: fac.to_string(),
                site_id,
                realm_idx,
                age,
                lifespan,
                spouse: None,
                children: Vec::new(),
                rival: None,
                alive: true,
                titles: Vec::new(),
            });
            next_npc_id += 1;
        }

        let mut history = crate::world_history::WorldHistoryLedger::new(seed, history_years);
        if !custom_sects.is_empty() {
            history.attach_custom_sects(custom_sects, reg, &mut grid, &mut sites, continent_size);
        }
        history.step_years(reg, &mut grid, &mut sites, history_years);
        // Register surviving custom sects into live factions & refresh multi-tile footprints.
        if !history.custom_sects.is_empty() {
            for cs in &history.custom_sects {
                if cs.founded && !cs.fallen_ruin {
                    factions.insert(
                        cs.faction_id.clone(),
                        FactionState {
                            id: cs.faction_id.clone(),
                            name: cs.spec.name.clone(),
                            goal: match cs.spec.tradition {
                                crate::world_history::CustomSectTradition::Orthodox
                                | crate::world_history::CustomSectTradition::Monastic => crate::content::FactionGoal::RighteousOrder,
                                crate::world_history::CustomSectTradition::Demonic => crate::content::FactionGoal::Dominate,
                                crate::world_history::CustomSectTradition::Beggar => crate::content::FactionGoal::SecludedDao,
                            },
                            power: cs.power,
                            wealth: 60 + cs.power / 2,
                            grudges: BTreeMap::new(),
                            wars: BTreeSet::new(),
                        },
                    );
                }
            }
        }
        let mut minor_chronicles = Vec::new();
        crate::regional_factions::register_regional_minor_factions(
            seed,
            history_years,
            reg,
            &grid,
            &mut sites,
            &mut factions,
            &mut npcs,
            &mut next_npc_id,
            &mut minor_chronicles,
        );
        crate::non_human_world::seed_non_human_enclaves(
            seed,
            reg,
            &mut grid,
            &mut sites,
            &mut factions,
            &mut npcs,
            &mut next_npc_id,
        );
        crate::worldgen::refresh_site_footprints(&mut grid, &mut sites, Some(&factions), continent_size, Some(reg));
        if !history.custom_sects.is_empty() {
            history.sync_custom_sect_spans(&sites);
        }
        // Apply liveliness density on an isolated sub-stream (zero drift when default 100%).
        let clamped_live = density.clamped().liveliness_pct;
        if clamped_live != 100 {
            let mut lrng = SimRng::derive(seed, streams::WORLD_SIM + 449);
            if clamped_live > 100 {
                let extra_npcs = (((clamped_live - 100) as usize) / 10).clamp(1, 14);
                for j in 0..extra_npcs {
                    let fac = npc_factions[(j + lrng.below(npc_factions.len() as u32) as usize) % npc_factions.len()];
                    let name = pool.map_or_else(|| format!("Roamer #{j}"), |p| names::generate(p, &mut lrng));
                    let max_idx = mortal_realms.len().saturating_sub(1).min(4);
                    let realm_idx = lrng.range_inclusive(0, max_idx.max(1) as i32) as usize;
                    let lifespan = mortal_realms.get(realm_idx).map_or(80, |r| r.lifespan);
                    let age = lrng.range_inclusive(18, (lifespan * 4 / 5).max(20) as i32) as u32;
                    let site_id = sites
                        .get(lrng.below(sites.len().max(1) as u32) as usize)
                        .map_or(0, |s| s.id);
                    npcs.push(BackgroundNpc {
                        id: next_npc_id,
                        name,
                        faction: fac.to_string(),
                        site_id,
                        realm_idx,
                        age,
                        lifespan,
                        spouse: None,
                        children: Vec::new(),
                        rival: None,
                        alive: true,
                        titles: vec!["Jianghu Traveler".to_string()],
                    });
                    next_npc_id += 1;
                }
                let extra_parties = crate::overworld_map::seed_roving_parties(&grid, &sites, &mut lrng);
                let take_n = (((clamped_live - 100) as usize) / 35).clamp(1, extra_parties.len());
                roving_parties.extend(extra_parties.into_iter().take(take_n));
            } else {
                let keep_npcs = (npcs.len() * clamped_live as usize / 100).max(6);
                npcs.truncate(keep_npcs);
            }
        }
        let overworld_explored = grid.initial_explored(&sites);

        // Apply ancestral clan lineages & historical grudges onto living rosters without perturbing RNG.
        for (i, npc) in npcs.iter_mut().enumerate() {
            if let Some(anc) = history.figures.get(i) {
                let given = npc.name.split_whitespace().last().unwrap_or(&npc.name);
                npc.name = format!("{} {given}", anc.clan);
                npc.titles.push(format!("Descendant of {}", anc.name));
            }
        }
        for bf in &history.blood_feuds {
            if let Some(f) = factions.get_mut(&bf.faction_a) {
                let g = f.grudges.entry(bf.faction_b.clone()).or_insert(0);
                *g = (*g + (bf.intensity / 3).min(25)).min(85);
            }
            if let Some(f) = factions.get_mut(&bf.faction_b) {
                let g = f.grudges.entry(bf.faction_a.clone()).or_insert(0);
                *g = (*g + (bf.intensity / 3).min(25)).min(85);
            }
        }

        let mut chronicles = vec![ChronicleEntry {
            day: 1,
            category: "Era".to_string(),
            text: format!(
                "Year {} ({}) opens above {start_zone_name}. {} fallen sects & {} relic legends echo across the provinces.",
                history.current_year,
                history.active_era_name(),
                history.fallen_sects.len(),
                history.relics.len()
            ),
        }];
        for (yr, ev) in history.timeline.iter().rev().take(4).rev() {
            chronicles.push(ChronicleEntry {
                day: 1,
                category: format!("Yr {yr}"),
                text: ev.clone(),
            });
        }
        chronicles.extend(minor_chronicles);
        let legends: Vec<String> = history
            .fallen_sects
            .iter()
            .take(4)
            .map(|fs| format!("Yr {}: Ruins of {} fell to {}", fs.fall_year, fs.sect_name, fs.destroyer_faction))
            .collect();

        let faction_ids: Vec<String> = factions.keys().cloned().collect();
        let faction_quirks = crate::proc_systems::seed_faction_quirks(seed, &faction_ids);
        let mut realm_profiles = BTreeMap::new();
        for s in &sites {
            if matches!(s.kind, SiteKind::SecretRealm | SiteKind::Wilds) {
                realm_profiles.insert(s.id, crate::proc_systems::SecretRealmProfile::generate(seed, s.id));
            }
        }

        Self {
            rng: rng.state(),
            current_site: 0,
            overland_active: false,
            overworld_pos: None,
            active_district: None,
            district_snapshots: Vec::new(),
            wilderness_snapshots: Vec::new(),
            wilderness_dirty: false,
            last_simulated_day: 0,
            next_npc_id,
            day_age_accum: 0,
            sites,
            factions,
            npcs,
            chronicles,
            legends,
            pending_heavenfall_site: None,
            grid,
            in_overworld_map: false,
            sword_flight: false,
            flight_step_parity: 0,
            overworld_explored,
            overworld_party: Vec::new(),
            roving_parties,
            active_skirmish: None,
            deeded_cells: BTreeSet::new(),
            dongfu_parcels: Vec::new(),
            dongfu_vein_tiers: Vec::new(),
            dongfu_resonance_element: None,
            dongfu_resonance_tier: 0,
            dongfu_vein_last_harvest_day: Vec::new(),
            ancestral_dongfu_notes: Vec::new(),
            next_basement_id: 1,
            basements: BTreeMap::new(),
            basement_return: None,
            auction_hall_return: None,
            palace_return: None,
            active_duel: None,
            active_tournament: None,
            pending_sore_loser_ambush: None,
            has_impostor_decoy: false,
            rumors: Vec::new(),
            deeds_recorded: Vec::new(),
            history,
            minor_roads_stitched: true,
            ambush_cooldown_steps: 0,
            faction_quirks,
            realm_profiles,
            last_teahouse_day: 0,
            pending_sect_siege: None,
        }
    }

    pub fn push_chronicle(&mut self, day: u32, category: impl Into<String>, text: impl Into<String>) {
        self.chronicles.push(ChronicleEntry { day, category: category.into(), text: text.into() });
        if self.chronicles.len() > 250 {
            let overflow = self.chronicles.len() - 250;
            self.chronicles.drain(0..overflow);
        }
    }

    pub fn push_legend(&mut self, text: impl Into<String>) {
        self.legends.push(text.into());
        if self.legends.len() > 120 {
            let overflow = self.legends.len() - 120;
            self.legends.drain(0..overflow);
        }
    }

    pub fn push_rumor(&mut self, entry: crate::duels::RumorEntry) {
        self.rumors.push(entry);
        if self.rumors.len() > 24 {
            let overflow = self.rumors.len() - 24;
            self.rumors.drain(0..overflow);
        }
    }

    pub fn player_overworld_pos(&self) -> (i32, i32) {
        self.overworld_pos
            .or(self.active_district)
            .unwrap_or_else(|| self.sites.get(self.current_site as usize).map_or((0, 0), |s| (s.x, s.y)))
    }

    pub fn site_at(&self, x: i32, y: i32) -> Option<&OverworldSite> {
        self.sites.iter().find(|s| s.occupies(x, y))
    }

    /// Immediate adjacent overworld cell `(cx + dx, cy + dy)` for seamless district-to-district
    /// and overland edge walking.
    pub fn step_adjacent_cell(&self, dx: i32, dy: i32) -> (i32, i32) {
        let (cx, cy) = self.player_overworld_pos();
        (cx + dx, cy + dy)
    }

    /// Save snapshot for either the main site anchor or an active secondary district cell.
    pub fn save_site_cell_snapshot(&mut self, site_id: u16, snap: SiteSnapshot) {
        let district = self.active_district.take();
        if let Some(site) = self.sites.get_mut(site_id as usize) {
            if let Some((dx, dy)) = district
                && (dx != site.x || dy != site.y)
            {
                if let Some(cell) = self.district_snapshots.iter_mut().find(|c| c.x == dx && c.y == dy) {
                    cell.snapshot = snap;
                } else {
                    self.district_snapshots.push(WildernessCellSnapshot { x: dx, y: dy, snapshot: snap });
                    self.district_snapshots.sort_by_key(|c| (c.x, c.y));
                }
            } else {
                site.snapshot = Some(snap);
            }
        }
    }

    /// Take saved snapshot for a site's anchor `(site.x, site.y)` or secondary district cell `(tx, ty)`.
    pub fn take_site_cell_snapshot(&mut self, site_id: u16, tx: i32, ty: i32) -> Option<SiteSnapshot> {
        let is_anchor = self.sites.get(site_id as usize).is_some_and(|s| s.x == tx && s.y == ty);
        if is_anchor {
            self.sites.get_mut(site_id as usize).and_then(|s| s.snapshot.take())
        } else {
            self.district_snapshots
                .iter()
                .position(|c| c.x == tx && c.y == ty)
                .map(|idx| self.district_snapshots.remove(idx).snapshot)
        }
    }

    /// Compute the destination overworld cell when stepping `(dx, dy)` out of the current site,
    /// advancing past any extra multi-tile footprint cells belonging to the site being exited.
    pub fn step_past_current_site(&self, dx: i32, dy: i32) -> (i32, i32) {
        let (cx, cy) = self.player_overworld_pos();
        let (mut nx, mut ny) = (cx + dx, cy + dy);
        let (ow_w, ow_h) = self.ow_dims();
        if self.overworld_pos.is_none()
            && (dx != 0 || dy != 0)
            && let Some(cur) = self.sites.get(self.current_site as usize)
        {
            while cur.occupies(nx, ny)
                && (0..ow_w).contains(&(nx + dx))
                && (0..ow_h).contains(&(ny + dy))
            {
                nx += dx;
                ny += dy;
            }
        }
        (nx, ny)
    }

    pub fn ow_dims(&self) -> (i32, i32) {
        if self.grid.is_empty() {
            (OVERWORLD_W, OVERWORLD_H)
        } else {
            (self.grid.width(), self.grid.height())
        }
    }

    pub fn mark_wilderness_dirty(&mut self) {
        if self.overworld_pos.is_some() && !self.in_overworld_map {
            self.wilderness_dirty = true;
        }
    }

    /// Sparse persistence: untouched wilderness tiles add 0 KB save overhead.
    pub fn upsert_wilderness_snapshot(&mut self, x: i32, y: i32, snapshot: SiteSnapshot) {
        const MAX_WILDERNESS_SNAPSHOTS: usize = 16;
        if let Some(cell) = self.wilderness_snapshots.iter_mut().find(|c| c.x == x && c.y == y) {
            cell.snapshot = snapshot;
        } else if self.wilderness_dirty {
            if self.wilderness_snapshots.len() >= MAX_WILDERNESS_SNAPSHOTS
                && let Some((far_idx, _)) = self
                    .wilderness_snapshots
                    .iter()
                    .enumerate()
                    .max_by_key(|(_, c)| (c.x - x).abs() + (c.y - y).abs())
            {
                self.wilderness_snapshots.remove(far_idx);
            }
            self.wilderness_snapshots.push(WildernessCellSnapshot { x, y, snapshot });
            self.wilderness_snapshots.sort_by_key(|c| (c.x, c.y));
        }
    }

    pub fn take_wilderness_snapshot(&mut self, x: i32, y: i32) -> Option<SiteSnapshot> {
        self.wilderness_snapshots
            .iter()
            .position(|c| c.x == x && c.y == y)
            .map(|idx| self.wilderness_snapshots.remove(idx).snapshot)
    }

    pub fn wilderness_name(cur_world: &str, x: i32, y: i32) -> String {
        if cur_world != "mortal_jianghu" {
            return format!("Astral Cloud-Drift [{x},{y}]");
        }
        const NAMES: [&str; 6] = [
            "Emerald River Wilds",
            "Misty Bamboo Road",
            "Cloud-Ridge Pass",
            "Weeping Willow Flats",
            "Stone-Lantern Trail",
            "Old Post Road",
        ];
        let idx = (x * 7 + y * 13).rem_euclid(NAMES.len() as i32) as usize;
        format!("{} [{x},{y}]", NAMES[idx])
    }

    pub fn overland_destination_label(&self, cur_world: &str, x: i32, y: i32) -> Option<String> {
        let (ow_w, ow_h) = self.ow_dims();
        if !(0..ow_w).contains(&x) || !(0..ow_h).contains(&y) {
            return None;
        }
        Some(match self.site_at(x, y) {
            Some(s) if s.discovered => {
                if (x != s.x || y != s.y)
                    && let Some((_, dlabel)) = s.district_info(x, y, cur_world != "mortal_jianghu")
                    && !dlabel.is_empty()
                {
                    format!("{} - {}", s.name, dlabel)
                } else {
                    format!("{} ({})", s.name, s.kind.label())
                }
            }
            _ => {
                if !self.grid.is_empty() {
                    let prov = self.grid.province_at(x, y);
                    format!("{} · {} [{x},{y}]", prov.name(), self.grid.get(x, y).label())
                } else {
                    Self::wilderness_name(cur_world, x, y)
                }
            }
        })
    }

    /// ASCII regional map (`@` marks player's current cell).
    pub fn overworld_ascii_map(&self) -> Vec<String> {
        let (ow_w, ow_h) = self.ow_dims();
        let mut grid: Vec<Vec<char>> = if !self.grid.is_empty() {
            (0..ow_h)
                .map(|y| (0..ow_w).map(|x| self.grid.get(x, y).code()).collect())
                .collect()
        } else {
            vec![vec!['.'; ow_w as usize]; ow_h as usize]
        };
        for s in &self.sites {
            if s.discovered && (0..ow_w).contains(&s.x) && (0..ow_h).contains(&s.y) {
                grid[s.y as usize][s.x as usize] = s.kind.symbol();
            }
        }
        let (px, py) = self.player_overworld_pos();
        if (0..ow_w).contains(&px) && (0..ow_h).contains(&py) {
            grid[py as usize][px as usize] = '@';
        }
        grid.into_iter().map(|row| row.into_iter().collect()).collect()
    }

    /// `(2*half_w+1) x (2*half_h+1)` ASCII viewport centered on the player for UI panels.
    pub fn overworld_viewport_ascii(&self, half_w: i32, half_h: i32) -> Vec<String> {
        let (ow_w, ow_h) = self.ow_dims();
        let (px, py) = self.player_overworld_pos();
        let mut out = Vec::new();
        for dy in -half_h..=half_h {
            let y = py + dy;
            let mut row = String::new();
            for dx in -half_w..=half_w {
                let x = px + dx;
                let ch = if x == px && y == py {
                    '@'
                } else if !(0..ow_w).contains(&x) || !(0..ow_h).contains(&y) {
                    ' '
                } else if let Some(s) = self.site_at(x, y).filter(|s| s.discovered) {
                    s.kind.symbol()
                } else if self.roving_parties.iter().any(|p| p.x == x && p.y == y) {
                    'C'
                } else if !self.grid.is_empty() {
                    self.grid.get(x, y).code()
                } else {
                    '.'
                };
                row.push(ch);
            }
            out.push(row);
        }
        out
    }
}

/// Hooked in `tick_schedule`: steps `WorldState` whenever `GameTime` crosses into a new day.
pub fn tick_world_sim(world: &mut World) {
    let cur_day = (world.resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;
    let last_day = world.resource::<WorldState>().last_simulated_day;
    if cur_day > last_day {
        step_background_days(world, cur_day - last_day);
    }
}

/// Attempt a dynamic background war capture respecting Mountain-Gate Array HQ shields.
/// Frontier towns/villages flip at `+12` power lead; minor-faction HQs need `+24`; Great Power
/// and `ProtectedAnchor` custom-sect HQs need `+55`; `"player_sect"` HQ never falls off-screen.
pub fn try_war_capture_site(
    ws: &mut WorldState,
    att: &str,
    def: &str,
    pa_att: i32,
    pa_def: i32,
    day_num: u32,
) -> Option<String> {
    if pa_att < pa_def + 12 || !crate::regional_factions::is_political_faction(att) {
        return None;
    }
    let att_coords: Vec<(i32, i32)> = ws
        .sites
        .iter()
        .filter(|s| s.faction == att)
        .map(|s| (s.x, s.y))
        .collect();
    if att_coords.is_empty() {
        return None;
    }
    let primary_hq_id = ws
        .sites
        .iter()
        .filter(|s| s.faction == def && matches!(s.kind, SiteKind::ImperialCapital | SiteKind::Sect))
        .max_by_key(|s| (s.kind == SiteKind::ImperialCapital, s.prosperity, std::cmp::Reverse(s.id)))
        .map(|s| s.id);
    let is_protected_custom = ws
        .history
        .custom_sects
        .iter()
        .any(|cs| {
            cs.faction_id == def
                && cs.spec.fate_policy == crate::world_history::CustomSectFatePolicy::ProtectedAnchor
        });

    let mut cands: Vec<(bool, i32, usize)> = Vec::new();
    for (idx, s) in ws.sites.iter().enumerate() {
        if s.faction != def {
            continue;
        }
        let nearest = att_coords
            .iter()
            .map(|&(ax, ay)| (ax - s.x).abs().max((ay - s.y).abs()))
            .min()
            .unwrap_or(999);
        if nearest > 42 {
            continue;
        }
        let is_primary_hq = primary_hq_id == Some(s.id)
            || matches!(s.kind, SiteKind::ImperialCapital)
            || s.procedural_tag.as_deref() == Some("regional_minor_hq")
            || s.procedural_tag.as_deref() == Some("player_sect_hq");
        cands.push((is_primary_hq, nearest, idx));
    }
    // Always target outlying frontier towns/villages before assaulting a faction's main HQ.
    cands.sort_by_key(|&(is_hq, dist, idx)| (is_hq, dist, idx));
    let (is_primary_hq, _, target_idx) = *cands.first()?;

    let att_name = ws.factions.get(att).map_or(att, |f| f.name.as_str()).to_string();
    let def_name = ws.factions.get(def).map_or(def, |f| f.name.as_str()).to_string();

    if is_primary_hq {
        if def == "player_sect" {
            let sname = ws.sites[target_idx].name.clone();
            ws.pending_sect_siege = Some((att_name.clone(), day_num));
            ws.push_chronicle(
                day_num,
                "Gate Threat",
                format!("{att_name} banners mass before {sname}'s Mountain-Gate Arrays!"),
            );
            return Some(format!("Warning: {att_name} probes {sname}'s Mountain-Gate Arrays!"));
        }
        let req_lead = if crate::regional_factions::is_regional_minor_faction(def) && !is_protected_custom {
            24
        } else {
            55
        };
        if pa_att < pa_def + req_lead {
            return None;
        }
    }

    let sname = ws.sites[target_idx].name.clone();
    ws.sites[target_idx].faction = att.to_string();
    ws.sites[target_idx].prosperity = (ws.sites[target_idx].prosperity - 10).max(18);
    ws.sites[target_idx].active_event = Some(format!("Captured by {att_name}"));
    if let Some(fa) = ws.factions.get_mut(att) {
        fa.power += 4;
    }
    if let Some(fd) = ws.factions.get_mut(def) {
        fd.power = (fd.power - 6).max(5);
    }
    ws.push_chronicle(
        day_num,
        "Territory Capture",
        format!("{att_name} seized {sname} from {def_name}!"),
    );
    let remaining = ws.sites.iter().filter(|s| s.faction == def).count();
    if remaining == 0 {
        let old_wars: Vec<String> = ws
            .factions
            .get(def)
            .map(|f| f.wars.iter().cloned().collect())
            .unwrap_or_default();
        if let Some(fd) = ws.factions.get_mut(def) {
            fd.wars.clear();
        }
        for ow in old_wars {
            if let Some(fo) = ws.factions.get_mut(&ow) {
                fo.wars.remove(def);
            }
        }
        ws.push_chronicle(
            day_num,
            "Fallen Banner",
            format!("{def_name}'s last stronghold fell to {att_name}!"),
        );
    }
    let size = match ws.grid.width() {
        ..=100 => crate::worldgen::ContinentSize::Compact,
        101..=250 => crate::worldgen::ContinentSize::Continental,
        251..=350 => crate::worldgen::ContinentSize::Grand,
        _ => crate::worldgen::ContinentSize::Mythic,
    };
    let fac_snap = ws.factions.clone();
    let mut sites_tmp = std::mem::take(&mut ws.sites);
    crate::worldgen::refresh_site_footprints(&mut ws.grid, &mut sites_tmp, Some(&fac_snap), size, None);
    ws.sites = sites_tmp;
    Some(format!("War bulletin: {att_name} captured {sname} from {def_name}!"))
}

fn try_peaceful_outpost_expansion(ws: &mut WorldState, rng: &mut SimRng, day_num: u32) {
    let (w, h) = ws.ow_dims();
    if w < 20 || h < 14 {
        return;
    }
    let max_sites = match w {
        ..=100 => 32usize,
        101..=250 => 62,
        251..=350 => 84,
        _ => 112,
    };
    if ws.sites.len() >= max_sites {
        return;
    }
    let cands: Vec<String> = ws
        .factions
        .values()
        .filter(|f| {
            crate::regional_factions::is_political_faction(&f.id)
                && f.id != "player_sect"
                && f.power >= 68
                && f.wealth >= 85
                && f.goal != FactionGoal::SecludedDao
                && ws.sites.iter().filter(|s| s.faction == f.id).count() < 6
        })
        .map(|f| f.id.clone())
        .collect();
    if cands.is_empty() {
        return;
    }
    let fid = cands[rng.below(cands.len() as u32) as usize].clone();
    let parents: Vec<(i32, i32)> = ws
        .sites
        .iter()
        .filter(|s| s.faction == fid)
        .map(|s| (s.x, s.y))
        .collect();
    if parents.is_empty() {
        return;
    }
    let (px, py) = parents[rng.below(parents.len() as u32) as usize];
    for _ in 0..20 {
        let dx = rng.range_inclusive(-13, 13);
        let dy = rng.range_inclusive(-13, 13);
        if dx.abs().max(dy.abs()) < 6 {
            continue;
        }
        let (nx, ny) = (px + dx, py + dy);
        if nx <= 3 || ny <= 3 || nx >= w - 4 || ny >= h - 4 {
            continue;
        }
        if !matches!(
            ws.grid.get(nx, ny),
            crate::worldgen::OverworldTerrain::Plains
                | crate::worldgen::OverworldTerrain::SpiritValley
                | crate::worldgen::OverworldTerrain::BambooForest
                | crate::worldgen::OverworldTerrain::Hills
        ) {
            continue;
        }
        if ws.sites.iter().any(|s| (s.x - nx).abs().max((s.y - ny).abs()) < 6) {
            continue;
        }
        let fname = ws.factions.get(&fid).map_or(fid.clone(), |f| f.name.clone());
        let short = fname.split_whitespace().next().unwrap_or("Frontier");
        let count = ws.sites.iter().filter(|s| s.faction == fid).count() + 1;
        let out_name = format!("{short} Outpost #{count}");
        let sid = ws.sites.len() as u16;
        ws.sites.push(OverworldSite {
            id: sid,
            name: out_name.clone(),
            kind: SiteKind::Village,
            faction: fid.clone(),
            biome_id: "river_village".to_string(),
            realm_biome: None,
            x: nx,
            y: ny,
            danger: 2,
            prosperity: 46,
            cleared: false,
            active_event: Some("Frontier Outpost".to_string()),
            snapshot: None,
            discovered: true,
            procedural_tag: Some("faction_frontier_outpost".to_string()),
            gate_rung_cleared: 0,
            footprint: Vec::new(),
        });
        let mut sc = crate::worldgen::RoadPathScratch::new(w, h);
        crate::worldgen::carve_overworld_road(&mut ws.grid, (px, py), (nx, ny), &mut sc);
        if let Some(f) = ws.factions.get_mut(&fid) {
            f.wealth = (f.wealth - 45).max(10);
        }
        ws.push_chronicle(
            day_num,
            "Expansion",
            format!("{fname} founded frontier outpost {out_name}!"),
        );
        break;
    }
}

/// Record conquering the current site's guardian in Jianghu chronicles & legends.
pub fn record_realm_conquest(world: &mut World, guardian_name: &str) {
    let day = (world.resource::<GameTime>().ticks / TICKS_PER_DAY + 1) as u32;
    let hero = world
        .iter_entities()
        .find(|e| e.contains::<DirectPlayerControl>())
        .and_then(|e| e.get::<DisplayName>().map(|n| n.0.clone()))
        .unwrap_or_else(|| "A nameless wanderer".to_string());
    let site_name = {
        let mut ws = world.resource_mut::<WorldState>();
        let cur = ws.current_site;
        let site_name = ws.sites.get(cur as usize).map_or_else(|| "a secret realm".to_string(), |s| s.name.clone());
        if let Some(site) = ws.sites.get_mut(cur as usize) {
            site.cleared = true;
        }
        let msg = format!("{hero} slew {guardian_name} and conquered {site_name}!");
        ws.push_legend(format!("Day {day}: {msg}"));
        ws.push_chronicle(day, "Conquest", msg);
        site_name
    };
    crate::duels::record_deed(world, &format!("slew {guardian_name} at {site_name}"));
}

/// Simulate `days` of off-screen Jianghu life: NPC cultivation/aging/marriages/children/feuds,
/// trade caravans, faction wars, tournaments, beast tides, secret realms, and heavenfall.
pub fn step_background_days(world: &mut World, days: u32) {
    if days == 0 {
        return;
    }
    let (mortal_realms, name_pool) = {
        let reg = world.resource::<ContentRegistry>();
        let mortal_realms: Vec<(String, u32)> = reg
            .realm_ladder()
            .into_iter()
            .filter(|r| r.tier == Tier::Mortal)
            .map(|r| (r.name.clone(), r.lifespan))
            .collect();
        let name_pool = reg.name_pools.get("jianghu_person").cloned();
        (mortal_realms, name_pool)
    };
    let cur_tick = world.resource::<GameTime>().ticks;

    let mut announcements: Vec<String> = Vec::new();
    {
        let mut ws = world.resource_mut::<WorldState>();
        let mut rng = SimRng::from_state(ws.rng);
        // Simulate in bounded chunks so long seclusion stays fast while aging accurately.
        let chunks = days.min(60);
        let chunk_days = (days / chunks).max(1);
        let mut rem_days = days;

        while rem_days > 0 {
            let d = rem_days.min(chunk_days);
            rem_days -= d;
            ws.last_simulated_day += d;
            let day_num = ws.last_simulated_day + 1;
            ws.day_age_accum += d;
            let aged_years = ws.day_age_accum / 30;
            ws.day_age_accum %= 30;

            // 1. Living NPCs cultivate, age, marry, reproduce, feud, or die.
            let mut newborns: Vec<BackgroundNpc> = Vec::new();
            let npc_snapshot: Vec<(u64, String, u16, usize, bool, Option<u64>)> = ws
                .npcs
                .iter()
                .map(|n| (n.id, n.faction.clone(), n.site_id, n.realm_idx, n.alive, n.spouse))
                .collect();

            for i in 0..ws.npcs.len() {
                if !ws.npcs[i].alive {
                    continue;
                }
                if aged_years > 0 {
                    ws.npcs[i].age = ws.npcs[i].age.saturating_add(aged_years);
                }
                if ws.npcs[i].age >= ws.npcs[i].lifespan {
                    ws.npcs[i].alive = false;
                    let name = ws.npcs[i].name.clone();
                    let age = ws.npcs[i].age;
                    let fac = ws.npcs[i].faction.clone();
                    ws.push_chronicle(day_num, "Passing", format!("{name} of {fac} passed away peacefully at age {age}."));
                    continue;
                }

                // Cultivation breakthrough chance (higher if years passed or daily roll hits).
                if rng.chance(if aged_years > 0 { 22 } else { 4 })
                    && ws.npcs[i].realm_idx + 1 < mortal_realms.len().min(6)
                {
                    ws.npcs[i].realm_idx += 1;
                    let (rname, new_life) = &mortal_realms[ws.npcs[i].realm_idx];
                    ws.npcs[i].lifespan = *new_life;
                    let nname = ws.npcs[i].name.clone();
                    if ws.npcs[i].realm_idx >= 3 {
                        ws.push_chronicle(day_num, "Breakthrough", format!("{nname} reached {rname}!"));
                    }
                }

                // Marriage among unmarried adults in friendly/same factions.
                if ws.npcs[i].spouse.is_none()
                    && ws.npcs[i].age >= 20
                    && rng.chance(if aged_years > 0 { 16 } else { 2 })
                {
                    let my_id = ws.npcs[i].id;
                    let my_fac = ws.npcs[i].faction.clone();
                    if let Some(&(partner_id, ..)) = npc_snapshot.iter().find(|&&(oid, ref ofac, _, _, alive, sp)| {
                        oid != my_id && alive && sp.is_none() && (ofac == &my_fac || my_fac == "jianghu")
                    }) && let Some(p_idx) = ws.npcs.iter().position(|n| n.id == partner_id && n.spouse.is_none())
                    {
                        ws.npcs[i].spouse = Some(partner_id);
                        ws.npcs[p_idx].spouse = Some(my_id);
                        let n1 = ws.npcs[i].name.clone();
                        let n2 = ws.npcs[p_idx].name.clone();
                        ws.push_chronicle(day_num, "Marriage", format!("{n1} and {n2} pledged dao companionship."));
                    }
                }

                // Births for married cultivators below cap.
                if ws.npcs[i].spouse.is_some()
                    && ws.npcs[i].children.len() < 2
                    && ws.npcs.len() + newborns.len() < 40
                    && rng.chance(if aged_years > 0 { 20 } else { 2 })
                {
                    let cid = ws.next_npc_id;
                    ws.next_npc_id += 1;
                    let cname = name_pool
                        .as_ref()
                        .map_or_else(|| format!("Disciple #{cid}"), |p| names::generate(p, &mut rng));
                    let parent_name = ws.npcs[i].name.clone();
                    let fac = ws.npcs[i].faction.clone();
                    let site = ws.npcs[i].site_id;
                    ws.npcs[i].children.push(cid);
                    newborns.push(BackgroundNpc {
                        id: cid,
                        name: cname.clone(),
                        faction: fac,
                        site_id: site,
                        realm_idx: 0,
                        age: 1,
                        lifespan: mortal_realms.first().map_or(75, |r| r.1),
                        spouse: None,
                        children: Vec::new(),
                        rival: None,
                        alive: true,
                        titles: Vec::new(),
                    });
                    ws.push_chronicle(day_num, "Birth", format!("{parent_name} welcomed a child, {cname}."));
                }
            }
            ws.npcs.extend(newborns);

            // Jianghu feuds & blood duels among living rivals.
            if rng.chance(if aged_years > 0 { 30 } else { 5 }) {
                let living: Vec<usize> = ws.npcs.iter().enumerate().filter(|(_, n)| n.alive).map(|(idx, _)| idx).collect();
                if living.len() >= 2 {
                    let a_idx = living[rng.range_inclusive(0, (living.len() - 1) as i32) as usize];
                    let a_fac = ws.npcs[a_idx].faction.clone();
                    if let Some(&b_idx) = living.iter().find(|&&idx| ws.npcs[idx].faction != a_fac) {
                        let a_id = ws.npcs[a_idx].id;
                        let b_id = ws.npcs[b_idx].id;
                        let b_fac = ws.npcs[b_idx].faction.clone();
                        ws.npcs[a_idx].rival = Some(b_id);
                        ws.npcs[b_idx].rival = Some(a_id);
                        if let Some(f) = ws.factions.get_mut(&a_fac) {
                            *f.grudges.entry(b_fac.clone()).or_insert(0) += 8;
                        }
                        if rng.chance(35) {
                            let (win_i, lose_i) = if (ws.npcs[a_idx].realm_idx, ws.npcs[a_idx].age) >= (ws.npcs[b_idx].realm_idx, ws.npcs[b_idx].age) {
                                (a_idx, b_idx)
                            } else {
                                (b_idx, a_idx)
                            };
                            ws.npcs[lose_i].alive = false;
                            let wname = ws.npcs[win_i].name.clone();
                            let lname = ws.npcs[lose_i].name.clone();
                            ws.push_chronicle(day_num, "Feud", format!("{wname} slew rival {lname} in a Jianghu blood duel!"));
                        }
                    }
                }
            }

            // 2. Trade caravans & faction rivalry / wars.
            let faction_ids: Vec<String> = ws.factions.keys().cloned().collect();
            for fid in &faction_ids {
                let goal = ws.factions[fid].goal;
                match goal {
                    FactionGoal::WealthAndTrade => {
                        if let Some(f) = ws.factions.get_mut(fid) {
                            f.wealth += 2 * d as i32;
                        }
                    }
                    FactionGoal::Plunder => {
                        if let Some(target) = faction_ids
                            .iter()
                            .find(|o| *o != fid && ws.factions.get(*o).is_some_and(|f| f.goal == FactionGoal::WealthAndTrade))
                            .cloned()
                            && rng.chance(20)
                        {
                            let w = ws.factions.get(&target).map_or(0, |f| f.wealth.min(5));
                            if let Some(tf) = ws.factions.get_mut(&target) {
                                tf.wealth -= w;
                                *tf.grudges.entry(fid.clone()).or_insert(0) += 6;
                            }
                            if let Some(ff) = ws.factions.get_mut(fid) {
                                ff.wealth += w;
                            }
                        }
                    }
                    _ => {
                        let gain = rng.range_inclusive(0, 1) * d as i32;
                        if let Some(f) = ws.factions.get_mut(fid) {
                            f.power += gain;
                        }
                    }
                }
            }

            // Escalate grudges into wars or resolve ongoing wars.
            for i in 0..faction_ids.len() {
                for j in (i + 1)..faction_ids.len() {
                    let a = &faction_ids[i];
                    let b = &faction_ids[j];
                    let grudge = ws.factions[a].grudges.get(b).copied().unwrap_or(0)
                        + ws.factions[b].grudges.get(a).copied().unwrap_or(0);
                    let at_war = ws.factions[a].wars.contains(b);
                    if !at_war && grudge >= 90 && rng.chance(15) {
                        if let Some(fa) = ws.factions.get_mut(a) {
                            fa.wars.insert(b.clone());
                        }
                        if let Some(fb) = ws.factions.get_mut(b) {
                            fb.wars.insert(a.clone());
                        }
                        let na = ws.factions[a].name.clone();
                        let nb = ws.factions[b].name.clone();
                        let text = format!("War erupts between {na} and {nb}!");
                        ws.push_chronicle(day_num, "War", text.clone());
                        announcements.push(format!("Rumor from the Jianghu: {text}"));
                    } else if at_war {
                        let pa = ws.factions[a].power;
                        let pb = ws.factions[b].power;
                        if rng.chance(50) {
                            if let Some(fb) = ws.factions.get_mut(b) {
                                fb.power = (pb - 3).max(5);
                            }
                        } else if let Some(fa) = ws.factions.get_mut(a) {
                            fa.power = (pa - 3).max(5);
                        }
                        // Dynamic frontier town capture & Mountain-Gate Array HQ resistance.
                        let (att, def, pa_att, pa_def) = {
                            let na_p = ws.factions[a].power;
                            let nb_p = ws.factions[b].power;
                            if na_p >= nb_p {
                                (a.as_str(), b.as_str(), na_p, nb_p)
                            } else {
                                (b.as_str(), a.as_str(), nb_p, na_p)
                            }
                        };
                        if pa_att >= pa_def + 12
                            && rng.chance(if aged_years > 0 { 42 } else { 14 })
                            && let Some(note) = try_war_capture_site(&mut ws, att, def, pa_att, pa_def, day_num)
                        {
                            announcements.push(note);
                        }
                        if rng.chance(12) {
                            if let Some(fa) = ws.factions.get_mut(a) {
                                fa.wars.remove(b);
                            }
                            if let Some(fb) = ws.factions.get_mut(b) {
                                fb.wars.remove(a);
                            }
                            let na = ws.factions[a].name.clone();
                            let nb = ws.factions[b].name.clone();
                            ws.push_chronicle(day_num, "Truce", format!("{na} and {nb} exhaust their banners and sign a truce."));
                        }
                    }
                }
            }

            // Peaceful frontier outpost expansion for prosperous factions.
            if rng.chance(if aged_years > 0 { 28 } else { 5 }) {
                try_peaceful_outpost_expansion(&mut ws, &mut rng, day_num);
            }

            // 3. World Events: Secret Realm Opening, Sword Tournament, Beast Tide, Heavenfall.
            let event_roll = rng.range_inclusive(1, 100);
            if event_roll <= 12 {
                // Sword Tournament at Azure Cloud Sect (or living elite).
                let best = ws
                    .npcs
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| n.alive)
                    .max_by_key(|(_, n)| (n.realm_idx, n.age))
                    .map(|(idx, _)| idx);
                if let Some(idx) = best {
                    let champ = ws.npcs[idx].name.clone();
                    let title = format!("Blade Laureate (Day {day_num})");
                    if !ws.npcs[idx].titles.contains(&title) {
                        ws.npcs[idx].titles.push(title);
                    }
                    let msg = format!("{champ} claimed first seat at the Azure Cloud Sword Assembly!");
                    ws.push_legend(msg.clone());
                    ws.push_chronicle(day_num, "Tournament", msg.clone());
                    announcements.push(format!("Jianghu tidings: {msg}"));
                }
            } else if event_roll <= 22 && !ws.sites.is_empty() {
                // Secret Realm surges with qi.
                let realm_sites: Vec<usize> = ws
                    .sites
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| matches!(s.kind, SiteKind::SecretRealm | SiteKind::Wilds))
                    .map(|(i, _)| i)
                    .collect();
                if !realm_sites.is_empty() {
                    let pick = rng.range_inclusive(0, (realm_sites.len() - 1) as i32) as usize;
                    let idx = realm_sites[pick];
                    let sname = ws.sites[idx].name.clone();
                    ws.sites[idx].active_event = Some("Spirit Tide Opening".to_string());
                    let msg = format!("Primordial qi erupts above {sname}; treasure seekers gather!");
                    ws.push_chronicle(day_num, "Secret Realm", msg.clone());
                    announcements.push(format!("Jianghu tidings: {msg}"));
                }
            } else if event_roll <= 32 && !ws.sites.is_empty() {
                // Beast Tide!
                let settled: Vec<usize> = ws
                    .sites
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| matches!(s.kind, SiteKind::Village | SiteKind::MarketTown | SiteKind::ImperialCapital | SiteKind::Sect))
                    .map(|(i, _)| i)
                    .collect();
                if !settled.is_empty() {
                    let pick = rng.range_inclusive(0, (settled.len() - 1) as i32) as usize;
                    let idx = settled[pick];
                    let sname = ws.sites[idx].name.clone();
                    ws.sites[idx].prosperity = (ws.sites[idx].prosperity - 6).max(10);
                    ws.sites[idx].active_event = Some("Beast Tide".to_string());
                    let msg = format!("A Beast Tide battered the outer wards of {sname}.");
                    ws.push_chronicle(day_num, "Beast Tide", msg.clone());
                    announcements.push(format!("Warning along the roads: {msg}"));
                }
            } else if event_roll <= 38 && ws.sites.len() > 1 {
                // Heavenfall: a star-iron shard falls from the Nine Heavens!
                let idx = rng.range_inclusive(0, (ws.sites.len() - 1) as i32) as usize;
                let sid = ws.sites[idx].id;
                let sname = ws.sites[idx].name.clone();
                ws.pending_heavenfall_site = Some(sid);
                ws.sites[idx].active_event = Some("Heavenfall Crater".to_string());
                let msg = format!("A blazing fragment from the heavens crashed near {sname}!");
                ws.push_legend(msg.clone());
                ws.push_chronicle(day_num, "Heavenfall", msg.clone());
                announcements.push(format!("A streak of cold starlight cleaves the sky toward {sname}!"));
            }
        }
        ws.rng = rng.state();
    }

    // Cap noisy spam in real-time log while keeping recent rumors visible.
    let cur_day = world.resource::<WorldState>().last_simulated_day;
    let player_karma_info: Option<(String, i32)> = {
        let mut q = world.query_filtered::<(Option<&DisplayName>, Option<&Cultivation>), With<DirectPlayerControl>>();
        q.iter(world).next().and_then(|(dn, c)| Some((dn?.0.clone(), c?.karma)))
    };
    if let Some((pname, karma)) = player_karma_info {
        crate::duels::escalate_rumors(&mut world.resource_mut::<WorldState>(), &pname, days);
        if karma <= -35 && (cur_day + 1).is_multiple_of(15) {
            crate::social::add_reputation(world, "azure_cloud_sect", -4);
            let msg = format!("Righteous sects posted a Scarlet-Jade Bounty on {pname} for demonic karma!");
            world.resource_mut::<WorldState>().push_chronicle(cur_day + 1, "Bounty", msg.clone());
            announcements.push(msg);
        }
    }
    if let Some(note) = announcements.into_iter().last() {
        push_log(world, note);
    } else {
        let _ = cur_tick;
    }
    crate::nemesis::step_days(world, days);
    crate::commerce::restock_settlement_merchants(world);
    let day_end = cur_day + 1;
    let step_span = days.clamp(1, 60);
    let day_start = day_end.saturating_sub(step_span);
    for offset in 1..=step_span {
        let d = day_start + offset;
        crate::mortal_empire::tick_dynasty_day(world, d);
        crate::tianji_scrolls::on_day_tick(world, d);
        crate::faction_wars::step_territory_day(world, d);
        crate::martial_medicine::step_medicine_day(world, d);
        crate::gu_worms::step_gu_day(world, d);
        crate::ecology_phenomena::step_ecology_day(world, d);
        crate::diyu_celestial::step_celestial_diyu_day(world, d);
        crate::world_depth::tick_world_depth_day(world, d);
        crate::proc_systems::tick_rumor_chains_and_crisis(world, d);
        crate::festivals::tick_festivals_day(world, d);
    }
    crate::jianghu_code::tick_blood_feuds(world, days);
}

impl Simulation {
    pub fn world_state(&self) -> &WorldState {
        self.world().resource::<WorldState>()
    }

    pub fn overworld_ascii_map(&self) -> Vec<String> {
        self.world().resource::<WorldState>().overworld_ascii_map()
    }

    /// Travel across the Jianghu overworld to `site_id`, preserving companions, inventory, and
    /// frozen site state while advancing off-screen world days.
    pub fn travel_to_site(&mut self, site_id: u16) -> Result<String, String> {
        self.travel_to_site_with(site_id, true, true)
    }

    /// [`Simulation::travel_to_site`] with optional hostile check and replay recording (captors
    /// hauling a defeated player away skip both).
    pub(crate) fn travel_to_site_with(&mut self, site_id: u16, check_hostiles: bool, record: bool) -> Result<String, String> {
        if check_hostiles
            && let Some(hostile) = self.player().and_then(|p| crate::cultivation::hostile_in_view(self.world_mut(), p))
        {
            return Err(format!("Cannot travel the Jianghu with {hostile} nearby!"));
        }
        let (cur_id, dist_days, _target_exists, site_name, biome_id, realm_biome, kind) = {
            let ws = self.world().resource::<WorldState>();
            let cur_id = ws.current_site;
            if !ws.in_overworld_map && ws.overworld_pos.is_none() && cur_id == site_id {
                return Err("You are already here.".to_string());
            }
            let Some(dst) = ws.sites.get(site_id as usize) else {
                return Err("Unknown Jianghu destination.".to_string());
            };
            let is_mijing = dst.procedural_tag.as_deref() == Some("mijing_palace");
            let (cx, cy) = ws.player_overworld_pos();
            let dist = ((cx - dst.x).abs().max((cy - dst.y).abs()) / 3).max(1) as u32;
            (cur_id, dist, is_mijing, dst.name.clone(), dst.biome_id.clone(), dst.realm_biome.clone(), dst.kind)
        };
        if _target_exists
            && let Some(p) = self.player()
        {
            let age = self.world().get::<Persona>(p).map_or(20, |pe| pe.age);
            let is_imm = self
                .world()
                .get::<Cultivation>(p)
                .and_then(|c| self.content().realms.get(&c.realm))
                .is_some_and(|r| r.tier == crate::content::Tier::Immortal);
            if age > 120 || is_imm {
                return Err(format!("The Mijing barrier rejects elders over 120 yrs or Immortals (age {age})."));
            }
        }

        // 1. Freeze current site or leave Overworld map cleanly.
        if self.in_auction_hall() {
            let _ = self.exit_auction_hall_inner(false);
        }
        if self.in_jade_palace() {
            let _ = self.exit_jade_palace_inner(false);
        }
        if self.in_wulin_peak() {
            let _ = self.exit_wulin_assembly(false);
        }
        let was_in_overworld = self.in_overworld_map();
        if was_in_overworld {
            crate::overworld_map::despawn_roving_markers(self.world_mut());
        } else {
            crate::nemesis::withdraw_all(self.world_mut());
        }
        let world = self.world_mut();
        let player = world
            .query_filtered::<(Entity, &StableId), With<DirectPlayerControl>>()
            .iter(world)
            .min_by_key(|(_, id)| **id)
            .map(|(e, _)| e)
            .ok_or("No traveller under your control.")?;
        let leader_id = world.get::<StableId>(player).map(|id| id.0);
        let companions: Vec<Entity> = world
            .query_filtered::<(Entity, &Companion), Without<Dead>>()
            .iter(world)
            .filter(|(_, c)| Some(c.leader) == leader_id)
            .map(|(e, _)| e)
            .collect();

        let restored = if was_in_overworld {
            let old_map = world.resource::<TileMap>().clone();
            let rows = tileset_rows(&world.resource::<PlayerVision>().explored, &old_map);
            let mut ws = world.resource_mut::<WorldState>();
            ws.overworld_explored = rows;
            ws.in_overworld_map = false;
            ws.active_skirmish = None;
            ws.current_site = site_id;
            ws.overland_active = true;
            ws.overworld_pos = None;
            ws.active_district = None;
            ws.sites[site_id as usize].discovered = true;
            ws.sites[site_id as usize].snapshot.take()
        } else {
            let mut travellers = BTreeSet::from([player]);
            for member in std::iter::once(player).chain(companions.iter().copied()) {
                travellers.insert(member);
                if let Some(inv) = world.get::<Inventory>(member) {
                    travellers.extend(inv.items.iter().copied());
                }
                if let Some(body) = world.get::<Body>(member) {
                    travellers.extend(body.equipped());
                }
            }
            let mut staying: Vec<(u64, Entity)> = world
                .query::<(Entity, &StableId)>()
                .iter(world)
                .filter(|(e, _)| !travellers.contains(e))
                .map(|(e, id)| (id.0, e))
                .collect();
            staying.sort();
            let active_entities: Vec<EntitySave> = staying.iter().map(|(id, e)| save_entity(world, *id, *e)).collect();
            for (_, e) in &staying {
                world.despawn(*e);
            }
            let old_map = world.resource::<TileMap>().clone();
            let active_explored = tileset_rows(&world.resource::<PlayerVision>().explored, &old_map);
            let active_surfaces = std::mem::take(&mut *world.resource_mut::<SurfaceMap>());
            let old_dungeon = world.resource::<Dungeon>().clone();
            let snap = SiteSnapshot {
                biome: world.resource::<ActiveBiome>().0.clone(),
                zone_name: world.resource::<ZoneName>().0.clone(),
                dungeon: old_dungeon,
                active_map: old_map.to_ascii(),
                active_explored,
                active_entities,
                active_surfaces,
            };
            let mut ws = world.resource_mut::<WorldState>();
            if ws.active_skirmish.take().is_none() {
                if let Some((wx, wy)) = ws.overworld_pos.take() {
                    ws.upsert_wilderness_snapshot(wx, wy, snap);
                } else {
                    ws.save_site_cell_snapshot(cur_id, snap);
                }
            } else {
                ws.overworld_pos = None;
                ws.active_district = None;
            }
            ws.current_site = site_id;
            ws.overland_active = true;
            ws.active_district = None;
            ws.sites[site_id as usize].discovered = true;
            ws.sites[site_id as usize].snapshot.take()
        };

        // 2. Advance travel days in world time & background simulation.
        self.world_mut().resource_mut::<GameTime>().ticks += dist_days as u64 * TICKS_PER_DAY;
        step_background_days(self.world_mut(), dist_days);

        // 3. Restore destination site snapshot or generate a deterministic fresh site.
        let (map, explored, preferred_entry) = match restored {
            Some(snap) => {
                let rows: Vec<&str> = snap.active_map.iter().map(String::as_str).collect();
                let map = TileMap::from_ascii(&rows);
                let explored = rows_to_tileset(&snap.active_explored, &map);
                let w = self.world_mut();
                w.insert_resource(ActiveBiome(snap.biome));
                w.insert_resource(ZoneName(snap.zone_name));
                w.insert_resource(snap.dungeon);
                w.insert_resource(map.clone());
                w.insert_resource(snap.active_surfaces);
                crate::poi_directory::reset_floor_directory(w);
                spawn_entities(w, &snap.active_entities);
                let center = GridPos::new(map.width() / 2, map.height() / 2);
                (map, explored, Some(center))
            }
            None => {
                let reg = self.content().clone();
                let biome = reg
                    .biomes
                    .get(&biome_id)
                    .cloned()
                    .ok_or_else(|| format!("Unknown biome `{biome_id}`"))?;
                let mut biomes = vec![biome_id.clone(); if realm_biome.is_some() { 1 } else { biome.floors.max(1) as usize }];
                let mut zone_names = vec![site_name.clone(); biomes.len()];
                if let Some(rb_id) = &realm_biome
                    && let Some(rb) = reg.biomes.get(rb_id)
                {
                    let n = rb.floors.max(1) as usize;
                    biomes.extend(std::iter::repeat_n(rb_id.clone(), n));
                    zone_names.extend(std::iter::repeat_n(rb.name.clone(), n));
                }
                let total = biomes.len().min(u8::MAX as usize) as u8;
                let site_offset = (site_id as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                let site_seed = self.seed() ^ site_offset;
                let prov = self.world_state().sites.get(site_id as usize).map(|s| self.world_state().grid.province_at(s.x, s.y)).unwrap_or(crate::worldgen::ClimateProvince::CentralJadePlains);
                let site_span = self.world_state().sites.get(site_id as usize).map_or(2, |s| s.tile_span().max(1));
                let mut layout = crate::furniture::floor_layout_for_site(&biome, site_seed, 0, total, prov, site_span);
                if biome.map.style == crate::content::MapStyle::RoomsAndCorridors {
                    crate::mapgen::carve_surface_edge_trails(&mut layout.map);
                }
                {
                    let w = self.world_mut();
                    w.insert_resource(ActiveBiome(biome_id.clone()));
                    w.insert_resource(ZoneName(site_name.clone()));
                    w.insert_resource(Dungeon {
                        floor: 0,
                        total,
                        cleared: false,
                        stored: Vec::new(),
                        biomes,
                        zone_names,
                        seed_offset: site_offset,
                        cleared_at_tick: None,
                        last_surface_tick: None,
                        refresh_cycle: 0,
                        realm_profile: None,
                    });
                    w.insert_resource(layout.map.clone());
                    crate::poi_directory::reset_floor_directory(w);
                }
                self.populate_floor(&biome, &layout, 0, total).map_err(|e| format!("{e}"))?;
                crate::overworld_map::seed_procedural_site_bonuses(self, site_id as usize);
                let explored = TileSet::for_map(&layout.map);
                let entry = layout.rooms.first().map(|r| r.center());
                (layout.map, explored, entry)
            }
        };

        let mut all_companions = companions;
        // Restore Overworld-parked companions when arriving from the 80x50 map.
        all_companions.extend(crate::overworld_map::restore_parked_companions(
            self,
            player,
            preferred_entry.unwrap_or_else(|| GridPos::new(1, 1)),
        ));
        let companions = all_companions;

        // 4. Land player & companions cleanly near entrance / town plaza / stairs up, plus Heavenfall shards.
        let gate_override = (self.world().resource::<ActiveBiome>().0 == "jade_imperial_capital"
            && !self.mortal_empire().city_gate_cleared
            && !self.mortal_empire().is_court_protected())
        .then(|| GridPos::new(map.width() / 2, map.height() - 3));
        let entrance = gate_override
            .or_else(|| map.find(Tile::StairsUp))
            .or(preferred_entry)
            .or_else(|| map.iter().find(|(_, t)| t.is_walkable()).map(|(p, _)| p))
            .unwrap_or_default();
        let mut unplaced: Vec<Entity> = std::iter::once(player).chain(companions.iter().copied()).collect();
        let landing = self.nearest_free_cell_except(entrance, &unplaced).unwrap_or(entrance);
        unplaced.retain(|e| *e != player);
        if let Ok(mut e) = self.world_mut().get_entity_mut(player) {
            e.insert((landing, AutoTravel(None), Intent(None)));
            e.remove::<Meditating>();
            e.remove::<crate::explore::AutoExplore>();
        }
        for member in companions {
            let spot = self.nearest_free_cell_except(landing, &unplaced).unwrap_or(landing);
            unplaced.retain(|e| *e != member);
            if let Ok(mut e) = self.world_mut().get_entity_mut(member) {
                e.insert((spot, AutoTravel(None), Intent(None)));
            }
        }
        {
            let mut vision = self.world_mut().resource_mut::<PlayerVision>();
            vision.explored = explored;
            vision.visible = TileSet::for_map(&map);
        }

        // Check for waiting Heavenfall meteor treasures!
        let heavenfall_here = {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            if ws.pending_heavenfall_site == Some(site_id) {
                ws.pending_heavenfall_site = None;
                ws.sites[site_id as usize].active_event = None;
                true
            } else {
                false
            }
        };
        if heavenfall_here {
            let _ = self.spawn_item("spirit_iron_ore", landing);
            let _ = self.spawn_item("earth_fire_essence", landing);
            let _ = self.spawn_item("mid_spirit_stone", landing);
            push_log(
                self.world_mut(),
                "A smoking star-iron crater lies nearby, fallen heavenly ore glitters in the ash!",
            );
        }

        self.garrison_site_nemeses();
        crate::main_saga::on_enter_site(self, site_id);
        crate::commerce::restock_settlement_merchants(self.world_mut());
        crate::ecology_phenomena::maybe_spawn_tide_herald_on_arrival(self.world_mut(), site_id);
        crate::festivals::sync_ghost_market_stall(self.world_mut());
        if !matches!(kind, SiteKind::MarketTown | SiteKind::ImperialCapital) {
            self.maybe_trigger_auction_robbery();
        }
        self.refresh_vision();
        if record {
            self.push_replay(crate::save::ReplayCommand::TravelSite(site_id));
        }
        let msg = format!(
            "After {dist_days} day(s) on the road, you arrive at {site_name} ({}).",
            kind.label()
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// If `pos` lies on an outer border tile of a surface overland map (`floor == 0`),
    /// returns `(dx, dy, direction_word, destination_label)`.
    pub fn border_overland_exit(&self, pos: GridPos) -> Option<(i32, i32, &'static str, String)> {
        if self.current_floor() != 0 {
            return None;
        }
        let ws = self.world_state();
        if !ws.overland_active || ws.in_overworld_map || ws.sites.is_empty() {
            return None;
        }
        let map = self.tile_map();
        if !map.in_bounds(pos) {
            return None;
        }
        let (w, h) = (map.width(), map.height());
        let dx = if pos.x == 0 {
            -1
        } else if pos.x == w - 1 {
            1
        } else {
            0
        };
        let dy = if pos.y == 0 {
            -1
        } else if pos.y == h - 1 {
            1
        } else {
            0
        };
        if dx == 0 && dy == 0 {
            return None;
        }
        let (nx, ny) = ws.step_adjacent_cell(dx, dy);
        let cur_world = &self.immortal_state().current_world;
        let dest = ws.overland_destination_label(cur_world, nx, ny)?;
        let dir_word = match (dx, dy) {
            (0, -1) => "north",
            (0, 1) => "south",
            (1, 0) => "east",
            (-1, 0) => "west",
            (1, -1) => "northeast",
            (-1, -1) => "northwest",
            (1, 1) => "southeast",
            _ => "southwest",
        };
        Some((dx, dy, dir_word, dest))
    }

    /// Walk tile-by-tile off the current surface map edge onto an adjacent overworld tile.
    pub fn walk_overland(&mut self, dx: i32, dy: i32) -> Result<String, String> {
        let departure = self.player_pos();
        self.step_overland(dx, dy, departure, true)
    }

    pub(crate) fn step_overland(
        &mut self,
        dx: i32,
        dy: i32,
        departure: Option<GridPos>,
        record_replay: bool,
    ) -> Result<String, String> {
        if dx.abs() > 1 || dy.abs() > 1 || (dx == 0 && dy == 0) {
            return Err("Invalid overland direction.".to_string());
        }
        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) before hiking across borders.".to_string());
        }
        if self.current_floor() != 0 {
            return Err("Climb back to the surface before walking across overland borders.".to_string());
        }
        if let Some(hostile) = self.player().and_then(|p| crate::cultivation::hostile_in_view(self.world_mut(), p)) {
            return Err(format!("Cannot leave the area while {hostile} is in sight!"));
        }
        let (cx, cy, cur_site, cur_world, ow_w, ow_h, stepped_xy) = {
            let ws = self.world().resource::<WorldState>();
            if !ws.overland_active || ws.sites.is_empty() {
                return Err("No overland regions exist here.".to_string());
            }
            let (cx, cy) = ws.player_overworld_pos();
            let (ow_w, ow_h) = ws.ow_dims();
            let stepped = ws.step_adjacent_cell(dx, dy);
            (cx, cy, ws.current_site, self.immortal_state().current_world.clone(), ow_w, ow_h, stepped)
        };
        let _ = (cx, cy);
        let (nx, ny) = stepped_xy;
        if !(0..ow_w).contains(&nx) || !(0..ow_h).contains(&ny) {
            return Err("Impassable border peaks and sea-mists bar the way further.".to_string());
        }
        let has_skiff = self.player_has_skiff();
        let flight = self.sword_flight_active();
        if !self.world_state().grid.is_empty()
            && self.world_state().site_at(nx, ny).is_none()
            && !self.world_state().grid.get(nx, ny).walkable_with(flight, has_skiff)
        {
            return Err(format!(
                "You cannot cross {} without Sword-Flight or a Spirit-Skiff.",
                self.world_state().grid.get(nx, ny).label()
            ));
        }
        let dir_word = match (dx, dy) {
            (0, -1) => "north",
            (0, 1) => "south",
            (1, 0) => "east",
            (-1, 0) => "west",
            (1, -1) => "northeast",
            (-1, -1) => "northwest",
            (1, 1) => "southeast",
            _ => "southwest",
        };
        let dest_label = self
            .world()
            .resource::<WorldState>()
            .overland_destination_label(&cur_world, nx, ny)
            .ok_or("Impassable border.")?;

        // 1. Capture departure ratio along border & freeze current surface zone or wilderness chunk.
        let (frac_x, frac_y) = {
            let old_map = self.tile_map();
            let (ow, oh) = (old_map.width().max(2) as f32, old_map.height().max(2) as f32);
            let p = departure.unwrap_or(GridPos::new(old_map.width() / 2, old_map.height() / 2));
            (p.x as f32 / (ow - 1.0), p.y as f32 / (oh - 1.0))
        };

        crate::nemesis::withdraw_all(self.world_mut());
        let world = self.world_mut();
        let player = world
            .query_filtered::<(Entity, &StableId), With<DirectPlayerControl>>()
            .iter(world)
            .min_by_key(|(_, id)| **id)
            .map(|(e, _)| e)
            .ok_or("No traveller under your control.")?;
        let leader_id = world.get::<StableId>(player).map(|id| id.0);
        let companions: Vec<Entity> = world
            .query_filtered::<(Entity, &Companion), Without<Dead>>()
            .iter(world)
            .filter(|(_, c)| Some(c.leader) == leader_id)
            .map(|(e, _)| e)
            .collect();

        let mut travellers = BTreeSet::from([player]);
        for member in std::iter::once(player).chain(companions.iter().copied()) {
            travellers.insert(member);
            if let Some(inv) = world.get::<Inventory>(member) {
                travellers.extend(inv.items.iter().copied());
            }
            if let Some(body) = world.get::<Body>(member) {
                travellers.extend(body.equipped());
            }
        }
        let travellers_vec: Vec<Entity> = travellers.iter().copied().collect();
        let mut staying: Vec<(u64, Entity)> = world
            .query::<(Entity, &StableId)>()
            .iter(world)
            .filter(|(e, _)| !travellers.contains(e))
            .map(|(e, id)| (id.0, e))
            .collect();
        staying.sort();
        let active_entities: Vec<EntitySave> = staying.iter().map(|(id, e)| save_entity(world, *id, *e)).collect();
        for (_, e) in &staying {
            world.despawn(*e);
        }
        let old_map = world.resource::<TileMap>().clone();
        let active_explored = tileset_rows(&world.resource::<PlayerVision>().explored, &old_map);
        let active_surfaces = std::mem::take(&mut *world.resource_mut::<SurfaceMap>());
        let old_dungeon = world.resource::<Dungeon>().clone();
        let snap = SiteSnapshot {
            biome: world.resource::<ActiveBiome>().0.clone(),
            zone_name: world.resource::<ZoneName>().0.clone(),
            dungeon: old_dungeon,
            active_map: old_map.to_ascii(),
            active_explored,
            active_entities,
            active_surfaces,
        };

        enum OverlandTarget {
            Site {
                site_id: u16,
                site_name: String,
                biome_id: String,
                realm_biome: Option<String>,
                restored: Option<SiteSnapshot>,
                district: Option<(i32, i32, &'static str, &'static str)>,
                same_site: bool,
            },
            Wilderness { x: i32, y: i32, restored: Option<SiteSnapshot> },
        }

        let is_immortal_world = cur_world != "mortal_jianghu";
        let cap_gate_bypassed = {
            let me = world.resource::<crate::mortal_empire::MortalEmpireState>();
            me.city_gate_cleared || me.is_court_protected()
        };
        let target = {
            let mut ws = world.resource_mut::<WorldState>();
            ws.overland_active = true;
            if let Some((wx, wy)) = ws.overworld_pos.take() {
                ws.upsert_wilderness_snapshot(wx, wy, snap);
            } else {
                ws.save_site_cell_snapshot(cur_site, snap);
            }
            if let Some(idx) = ws.sites.iter().position(|s| s.occupies(nx, ny)) {
                let sid = ws.sites[idx].id;
                let sname = ws.sites[idx].name.clone();
                let biome_id = ws.sites[idx].biome_id.clone();
                let realm_biome = ws.sites[idx].realm_biome.clone();
                let (ax, ay) = (ws.sites[idx].x, ws.sites[idx].y);
                let is_cap_gate_uncleared = ws.sites[idx].kind == SiteKind::ImperialCapital
                    && ws.sites[idx].tile_span() >= 4
                    && !cap_gate_bypassed
                    && nx == ax
                    && (ny == ay + 1 || ny == ay - 1);
                let (target_tx, target_ty, district) = if (nx == ax && ny == ay) || is_cap_gate_uncleared {
                    (ax, ay, None)
                } else {
                    let info = ws.sites[idx]
                        .district_info(nx, ny, is_immortal_world)
                        .unwrap_or(("ow_sect_quarters", "Outer Ward"));
                    (nx, ny, Some((nx, ny, info.0, info.1)))
                };
                ws.current_site = sid;
                ws.overworld_pos = None;
                ws.active_district = district.map(|(dx, dy, _, _)| (dx, dy));
                let restored = ws.take_site_cell_snapshot(sid, target_tx, target_ty);
                OverlandTarget::Site {
                    site_id: sid,
                    site_name: sname,
                    biome_id,
                    realm_biome,
                    restored,
                    district,
                    same_site: sid == cur_site,
                }
            } else {
                ws.overworld_pos = Some((nx, ny));
                ws.active_district = None;
                let restored = ws.take_wilderness_snapshot(nx, ny);
                OverlandTarget::Wilderness { x: nx, y: ny, restored }
            }
        };

        let same_site_stroll = matches!(target, OverlandTarget::Site { same_site: true, .. });
        // 2. Advance travel ticks in world time (short stroll within same site, else overland hike).
        let has_mount = self.player_has_mount();
        let mount_mult = if has_mount { 55 } else { 100 };
        let ticks_delta = if same_site_stroll {
            5
        } else {
            ((TICKS_PER_DAY / 2) * mount_mult / 100).max(40)
        };
        self.world_mut().resource_mut::<GameTime>().ticks += ticks_delta;
        if !same_site_stroll {
            tick_world_sim(self.world_mut());
        }

        // 3. Restore or generate destination tile/site.
        let mut arrived_site_id: Option<u16> = None;
        let (map, explored) = match target {
            OverlandTarget::Site { site_id, site_name, biome_id, realm_biome, restored, district, .. } => {
                arrived_site_id = Some(site_id);
                match restored {
                    Some(snap) => {
                        let need_floor_zero = snap.dungeon.floor != 0;
                        let rows: Vec<&str> = snap.active_map.iter().map(String::as_str).collect();
                        let map = TileMap::from_ascii(&rows);
                        let explored = rows_to_tileset(&snap.active_explored, &map);
                        let w = self.world_mut();
                        w.insert_resource(ActiveBiome(snap.biome));
                        w.insert_resource(ZoneName(snap.zone_name));
                        w.insert_resource(snap.dungeon);
                        w.insert_resource(map.clone());
                        w.insert_resource(snap.active_surfaces);
                        spawn_entities(w, &snap.active_entities);
                        if need_floor_zero {
                            self.switch_floor_preserving(0, &travellers_vec);
                            (self.tile_map().clone(), self.player_vision().explored.clone())
                        } else {
                            (map, explored)
                        }
                    }
                    None => {
                        let reg = self.content().clone();
                        let biome = reg
                            .biomes
                            .get(&biome_id)
                            .cloned()
                            .ok_or_else(|| format!("Unknown biome `{biome_id}`"))?;
                        let site_offset = (site_id as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                        let site_seed = self.seed() ^ site_offset;
                        let prov = self.world_state().sites.get(site_id as usize).map(|s| self.world_state().grid.province_at(s.x, s.y)).unwrap_or(crate::worldgen::ClimateProvince::CentralJadePlains);
                        let (zone_title, total, biomes, zone_names, layout) = if let Some((ddx, ddy, dsprite, dlabel)) = district {
                            let dseed = site_seed ^ ((ddx as u64).wrapping_mul(0x517c_c1b7) ^ (ddy as u64).wrapping_mul(0x9e37_79b9));
                            let zname = if dlabel.is_empty() { site_name.clone() } else { format!("{site_name} - {dlabel}") };
                            let lay = crate::mapgen::district_layout_for_cell(dsprite, prov, dlabel, dseed);
                            (zname.clone(), 1u8, vec![biome_id.clone()], vec![zname], lay)
                        } else {
                            let mut biomes = vec![biome_id.clone(); if realm_biome.is_some() { 1 } else { biome.floors.max(1) as usize }];
                            let mut zone_names = vec![site_name.clone(); biomes.len()];
                            if let Some(rb_id) = &realm_biome
                                && let Some(rb) = reg.biomes.get(rb_id)
                            {
                                let n = rb.floors.max(1) as usize;
                                biomes.extend(std::iter::repeat_n(rb_id.clone(), n));
                                zone_names.extend(std::iter::repeat_n(rb.name.clone(), n));
                            }
                            let total = biomes.len().min(u8::MAX as usize) as u8;
                            let site_span = self.world_state().sites.get(site_id as usize).map_or(2, |s| s.tile_span().max(1));
                            let mut lay = crate::furniture::floor_layout_for_site(&biome, site_seed, 0, total, prov, site_span);
                            if biome.map.style == crate::content::MapStyle::RoomsAndCorridors {
                                crate::mapgen::carve_surface_edge_trails(&mut lay.map);
                            }
                            (site_name.clone(), total, biomes, zone_names, lay)
                        };
                        {
                            let w = self.world_mut();
                            w.insert_resource(ActiveBiome(biome_id));
                            w.insert_resource(ZoneName(zone_title));
                            w.insert_resource(Dungeon {
                                floor: 0,
                                total,
                                cleared: false,
                                stored: Vec::new(),
                                biomes,
                                zone_names,
                                seed_offset: site_offset,
                                cleared_at_tick: None,
                                last_surface_tick: None,
                                refresh_cycle: 0,
                                realm_profile: None,
                            });
                            w.insert_resource(layout.map.clone());
                        }
                        self.populate_floor(&biome, &layout, 0, total).map_err(|e| format!("{e}"))?;
                        let explored = TileSet::for_map(&layout.map);
                        (layout.map, explored)
                    }
                }
            }
            OverlandTarget::Wilderness { x, y, restored } => match restored {
                Some(snap) => {
                    let rows: Vec<&str> = snap.active_map.iter().map(String::as_str).collect();
                    let map = TileMap::from_ascii(&rows);
                    let explored = rows_to_tileset(&snap.active_explored, &map);
                    let w = self.world_mut();
                    w.resource_mut::<WorldState>().wilderness_dirty = true;
                    w.insert_resource(ActiveBiome(snap.biome));
                    w.insert_resource(ZoneName(snap.zone_name));
                    w.insert_resource(snap.dungeon);
                    w.insert_resource(map.clone());
                    w.insert_resource(snap.active_surfaces);
                    spawn_entities(w, &snap.active_entities);
                    (map, explored)
                }
                None => {
                    self.world_mut().resource_mut::<WorldState>().wilderness_dirty = false;
                    crate::overworld_map::spawn_wilderness_chunk(self, &cur_world, x, y)?
                }
            },
        };

        // 4. Land player & companions on the arrival edge opposite the direction walked.
        let (new_w, new_h) = (map.width(), map.height());
        let target_edge = if arrived_site_id.is_some()
            && self.world_state().active_district.is_none()
            && self.world().resource::<ActiveBiome>().0 == "jade_imperial_capital"
            && !self.mortal_empire().city_gate_cleared
            && !self.mortal_empire().is_court_protected()
        {
            GridPos::new(new_w / 2, new_h - 3)
        } else {
            let sx = ((frac_x * (new_w - 1) as f32).round() as i32).clamp(1, (new_w - 2).max(1));
            let sy = ((frac_y * (new_h - 1) as f32).round() as i32).clamp(1, (new_h - 2).max(1));
            let ex = if dx > 0 { 1 } else if dx < 0 { (new_w - 2).max(1) } else { sx };
            let ey = if dy > 0 { 1 } else if dy < 0 { (new_h - 2).max(1) } else { sy };
            GridPos::new(ex, ey)
        };
        let mut unplaced: Vec<Entity> = std::iter::once(player).chain(companions.iter().copied()).collect();
        let landing = self.nearest_free_cell_except(target_edge, &unplaced).unwrap_or(target_edge);
        unplaced.retain(|e| *e != player);
        if let Ok(mut e) = self.world_mut().get_entity_mut(player) {
            e.insert((landing, AutoTravel(None), Intent(None)));
            e.remove::<Meditating>();
            e.remove::<crate::explore::AutoExplore>();
        }
        for member in companions {
            let spot = self.nearest_free_cell_except(landing, &unplaced).unwrap_or(landing);
            unplaced.retain(|e| *e != member);
            if let Ok(mut e) = self.world_mut().get_entity_mut(member) {
                e.insert((spot, AutoTravel(None), Intent(None)));
            }
        }
        {
            let mut vision = self.world_mut().resource_mut::<PlayerVision>();
            vision.explored = explored;
            vision.visible = TileSet::for_map(&map);
        }

        if let Some(site_id) = arrived_site_id {
            let heavenfall_here = {
                let mut ws = self.world_mut().resource_mut::<WorldState>();
                if ws.pending_heavenfall_site == Some(site_id) {
                    ws.pending_heavenfall_site = None;
                    ws.sites[site_id as usize].active_event = None;
                    true
                } else {
                    false
                }
            };
            if heavenfall_here {
                let _ = self.spawn_item("spirit_iron_ore", landing);
                let _ = self.spawn_item("earth_fire_essence", landing);
                let _ = self.spawn_item("mid_spirit_stone", landing);
                push_log(
                    self.world_mut(),
                    "A smoking star-iron crater lies nearby, fallen heavenly ore glitters in the ash!",
                );
            }
        }

        self.garrison_site_nemeses();
        if let Some(site_id) = arrived_site_id {
            crate::main_saga::on_enter_site(self, site_id);
        }
        crate::commerce::restock_settlement_merchants(self.world_mut());
        if self.world_state().overworld_pos.is_some() || self.biome().id != "market_town" {
            self.maybe_trigger_auction_robbery();
        }
        self.refresh_vision();
        if record_replay {
            self.push_replay(crate::save::ReplayCommand::StepOverland { dx, dy });
        }
        let msg = if same_site_stroll {
            format!("You stroll {dir_word} into {dest_label}.")
        } else {
            format!("You hike {dir_word} across the border into {dest_label}.")
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}

#[cfg(test)]
mod opt_bounds_tests {
    use super::*;
    use crate::grid::{GridPos, Tile, TileMap};

    #[test]
    fn world_state_legends_rumors_and_contains_tile_are_bounded() {
        let mut ws = WorldState::default();
        for i in 0..160 {
            ws.push_legend(format!("Legend #{i}"));
        }
        assert_eq!(ws.legends.len(), 120);
        assert_eq!(ws.legends.first().map(String::as_str), Some("Legend #40"));
        assert_eq!(ws.legends.last().map(String::as_str), Some("Legend #159"));

        for i in 0..40 {
            ws.push_rumor(crate::duels::RumorEntry {
                day: i,
                distortion: 0,
                base_deed: format!("d{i}"),
                rendered: format!("r{i}"),
            });
        }
        assert_eq!(ws.rumors.len(), 24);
        assert_eq!(ws.rumors.first().map(|r| r.day), Some(16));
        assert_eq!(ws.rumors.last().map(|r| r.day), Some(39));

        let mut map = TileMap::new(6, 6, Tile::Floor);
        assert!(!map.contains_tile(Tile::SwiftRiver));
        map.set(GridPos::new(2, 3), Tile::SwiftRiver);
        assert!(map.contains_tile(Tile::SwiftRiver));
    }
}
