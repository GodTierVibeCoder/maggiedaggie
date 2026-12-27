//! M8 Ascension & the Immortal Realm:
//! - Mortal culmination -> Nine-Heavens Ascension Tribulation -> Immortal ladder (True Immortal -> Immortal Monarch)
//! - Multiple Immortal Worlds (`[[world]]`) with higher qi density & differential time ratios vs the Mortal Realm left behind
//! - Heavenly Court ministries & offices (`[[office]]`), celestial exams, merit, patronage, factions, edicts, purges, and wars
//! - Ascended mortal descendants / ancestors tracked across worlds

use crate::components::*;
use crate::content::{BiomeKind, ContentRegistry, Tier};
use crate::dungeon::{Dungeon, RealmGuardian, rows_to_tileset, tileset_rows};
use crate::family::{AncestorEntry, ClanState};
use crate::fov::TileSet;
use crate::grid::{GridPos, Tile, TileMap};
use crate::rng::{SimRng, streams};
use crate::save::{EntitySave, ReplayCommand, save_entity, spawn_entities};
use crate::sim::{ActiveBiome, Simulation, ZoneName};
use crate::surfaces::SurfaceMap;
use crate::systems::{GameTime, PlayerVision, TICKS_PER_DAY, push_log};
use crate::world_sim::{BackgroundNpc, ChronicleEntry, FactionState, OverworldSite, SiteKind, SiteSnapshot, WorldState};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AscendedKin {
    pub name: String,
    pub relation: String,
    pub origin_faction: String,
    pub world_id: String,
    pub realm: String,
    pub ascended_mortal_day: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaneSnapshot {
    pub world_state: WorldState,
    pub active_site: SiteSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CourtCorruptionAction {
    BlessKinTribulation,
    OrbitalSmiteNemesis(u64),
    WhitewashOwnKarma,
    PlantFabricatedBounty(u8),
    SmuggleAltarJade,
    SmuggleAltarScripture,
    BribeCensorAuditor,
    BurnJadeLedgers,
    FrameRivalOfficial,
    DefyAuditSquad,
    ExtortCorruptLords,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AscensionSteleRecord {
    pub site_name: String,
    pub site_idx: usize,
    pub pos: GridPos,
    pub owner_name: String,
    pub path_label: String,
    pub day: u32,
}

#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImmortalState {
    pub current_world: String,
    pub ascended: bool,
    pub last_plane_day: u32,
    pub mortal_days_accum: u32,
    pub mortal_years_elapsed: u32,
    pub merit: i32,
    pub office: Option<String>,
    pub court_faction: Option<String>,
    pub patron_name: Option<String>,
    pub active_edict: Option<String>,
    pub purge_heat: i32,
    pub celestial_war_active: bool,
    pub last_exam_order: Option<u32>,
    pub ascended_kin: Vec<AscendedKin>,
    pub stored_planes: BTreeMap<String, PlaneSnapshot>,
    pub corruption_evidence: i32,
    pub pending_audit: bool,
    pub smuggled_altar_blessings: u32,
    pub tribulation_blessings: u32,
    pub forged_bounty_factions: Vec<String>,
    // Phase 8: Ascension Gate, Earth-Bound Sovereign & Permanent Dao Steles
    #[serde(default)]
    pub celestial_gate_open: bool,
    #[serde(default)]
    pub earth_bound_sovereign: bool,
    #[serde(default)]
    pub earth_bound_envoy_day: u32,
    #[serde(default)]
    pub ascension_steles: Vec<AscensionSteleRecord>,
}

impl Default for ImmortalState {
    fn default() -> Self {
        Self {
            current_world: "mortal_jianghu".to_string(),
            ascended: false,
            last_plane_day: 0,
            mortal_days_accum: 0,
            mortal_years_elapsed: 0,
            merit: 0,
            office: None,
            court_faction: None,
            patron_name: None,
            active_edict: None,
            purge_heat: 0,
            celestial_war_active: false,
            last_exam_order: None,
            ascended_kin: Vec::new(),
            stored_planes: BTreeMap::new(),
            corruption_evidence: 0,
            pending_audit: false,
            smuggled_altar_blessings: 0,
            tribulation_blessings: 0,
            forged_bounty_factions: Vec::new(),
            celestial_gate_open: false,
            earth_bound_sovereign: false,
            earth_bound_envoy_day: 0,
            ascension_steles: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ImmortalOverviewView {
    pub current_world_name: String,
    pub time_ratio: u32,
    pub qi_density_percent: u32,
    pub ascended: bool,
    pub mortal_years_elapsed: u32,
    pub merit: i32,
    pub office_label: String,
    pub faction_label: String,
    pub patron: Option<String>,
    pub active_edict: Option<String>,
    pub purge_heat: i32,
    pub celestial_war_active: bool,
    pub corruption_evidence: i32,
    pub pending_audit: bool,
    pub smuggled_altar_blessings: u32,
    pub tribulation_blessings: u32,
    pub mortal_nemeses: Vec<(u64, String, u8)>,
    pub mortal_factions: Vec<(String, String, i32)>,
    pub available_worlds: Vec<(String, String, u32, u32)>,
    pub offices: Vec<(String, String, String, u8, i32, bool)>,
    pub ascended_kin: Vec<AscendedKin>,
}

/// Qi density multiplier (`100` in Mortal Jianghu, `250..500` in Immortal Worlds).
pub fn world_qi_density_percent(world: &World) -> u32 {
    let cur = &world.resource::<ImmortalState>().current_world;
    world
        .resource::<ContentRegistry>()
        .worlds
        .get(cur)
        .map_or(100, |w| w.qi_density_percent)
}

/// Merit awards when slaying Immortal Rebel foes or guarding the Court.
pub fn on_immortal_enemy_slain(world: &mut World, victim: Entity, killer: Option<Entity>) {
    crate::heaven_court_depth::on_celestial_boss_or_raid_slain(world, victim, killer);
    let from_player_side = killer.is_some_and(|k| {
        world.get::<DirectPlayerControl>(k).is_some()
            || world.get::<Companion>(k).is_some()
            || world.get::<crate::sect::ColonistAi>(k).is_some()
    });
    if from_player_side
        && world
            .get::<CreatureKind>(victim)
            .is_some_and(|k| k.0 == "karma_chain_enforcer")
        && world.resource::<ImmortalState>().earth_bound_sovereign
    {
        let recruit_now = {
            let mut hd = world.resource_mut::<crate::heaven_court_depth::HeavenCourtDepthState>();
            hd.earth_bound_envoys_defeated = hd.earth_bound_envoys_defeated.saturating_add(1);
            if hd.earth_bound_envoys_defeated >= 3 && !hd.celestial_hr_recruiter_sent {
                hd.celestial_hr_recruiter_sent = true;
                true
            } else {
                false
            }
        };
        if recruit_now {
            world.resource_mut::<ImmortalState>().merit += 100;
            if let Some(p) = world
                .query_filtered::<Entity, With<DirectPlayerControl>>()
                .iter(world)
                .next()
                && let Some(mut w) = world.get_mut::<Wallet>(p)
            {
                w.add(CurrencyKind::ImmortalSpiritJade, 2);
            }
            push_log(
                world,
                "Heaven's Celestial HR Recruiter arrives sheepishly with a Rank-4 signing bonus (+100 Merit, +2 Immortal Jade) begging you to ascend!",
            );
        }
    }
    let vfac = world.get::<Faction>(victim).map(|f| f.0.clone());
    if vfac.as_deref() != Some("void_rebel_host") {
        return;
    }
    if !from_player_side {
        return;
    }
    let guardian = world.get::<RealmGuardian>(victim).is_some();
    let gain = if guardian { 80 } else { 18 };
    world.resource_mut::<ImmortalState>().merit += gain;
    push_log(world, format!("Your sword cleanses a Void Rebel, +{gain} Heavenly Court Merit."));

    let remaining = world
        .iter_entities()
        .any(|e| e.id() != victim && !e.contains::<Dead>() && e.get::<Faction>().is_some_and(|f| f.0 == "void_rebel_host"));
    if !remaining && world.resource::<ImmortalState>().celestial_war_active {
        let mut imm = world.resource_mut::<ImmortalState>();
        imm.celestial_war_active = false;
        imm.merit += 60;
        imm.purge_heat = imm.purge_heat.saturating_sub(25);
        push_log(world, "The Astral Rebel vanguard shatters! The Heavenly Court records your war merit (+60).");
    }
}

/// Hooked in `tick_schedule`: handles differential time flow on the stored Mortal Realm,
/// off-screen mortal kinship ascensions, Court office stipends, and political purges.
pub fn tick_immortal(world: &mut World) {
    let cur_day = (world.resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;
    let last_day = world.resource::<ImmortalState>().last_plane_day;
    if cur_day <= last_day {
        return;
    }
    let delta_days = cur_day - last_day;
    world.resource_mut::<ImmortalState>().last_plane_day = cur_day;

    let (ascended, earth_bound, cur_world, office_id, faction_id) = {
        let imm = world.resource::<ImmortalState>();
        (
            imm.ascended,
            imm.earth_bound_sovereign,
            imm.current_world.clone(),
            imm.office.clone(),
            imm.court_faction.clone(),
        )
    };
    if !ascended && !earth_bound {
        return;
    }
    if earth_bound && cur_world == "mortal_jianghu" {
        let spawn_envoy = {
            let mut imm = world.resource_mut::<ImmortalState>();
            imm.purge_heat = (imm.purge_heat + (10 * delta_days as i32)).clamp(0, 100);
            if imm.purge_heat >= 80 && cur_day >= imm.earth_bound_envoy_day.saturating_add(3) {
                imm.purge_heat = 25;
                imm.earth_bound_envoy_day = cur_day;
                true
            } else {
                false
            }
        };
        if spawn_envoy {
            let ppos = world
                .query_filtered::<&GridPos, With<DirectPlayerControl>>()
                .iter(world)
                .next()
                .copied();
            if let Some(pos) = ppos {
                let spot = crate::grid::Direction::ALL
                    .iter()
                    .map(|d| pos.step(*d))
                    .find(|p| world.resource::<TileMap>().is_walkable(*p))
                    .unwrap_or(pos);
                world.resource_mut::<crate::cultivation::PendingTribulationSpawn>().0 =
                    Some((spot, "karma_chain_enforcer".to_string()));
                push_log(world, "The Heavenly Court sends a Suppression Envoy after the Earth-Bound Sovereign!");
            }
        }
        return;
    }

    // 1. Differential time flow for the Mortal Realm left behind (`1:12..=1:60` configurable).
    let base_ratio = world
        .resource::<ContentRegistry>()
        .worlds
        .get(&cur_world)
        .map_or(1, |w| w.time_ratio);
    let time_ratio = world
        .get_resource::<crate::diyu_celestial::CelestialDiyuState>()
        .filter(|cd| cd.time_dilation_override_active)
        .map_or(base_ratio, |cd| cd.configured_time_dilation.clamp(12, 60) as u32);
    if cur_world != "mortal_jianghu" && time_ratio > 1 {
        let mortal_days = delta_days.saturating_mul(time_ratio);
        step_stored_mortal_plane(world, mortal_days);
    }

    // 2. Office stipend & Court politics heat.
    let stipend = office_id
        .as_ref()
        .and_then(|id| world.resource::<ContentRegistry>().offices.get(id).map(|o| o.stipend_stones))
        .unwrap_or(0);
    if stipend > 0 {
        let mut imm = world.resource_mut::<ImmortalState>();
        imm.merit += ((stipend / 10).max(1)) * delta_days as i32;
        if let Some(mortal) = imm.stored_planes.get_mut("mortal_jianghu") {
            for s in &mut mortal.world_state.sites {
                s.prosperity += 1;
            }
        }
    }

    let office_rank = office_id
        .as_ref()
        .and_then(|id| world.resource::<ContentRegistry>().offices.get(id).map(|o| o.rank))
        .unwrap_or(0);

    let player_karma = world
        .query_filtered::<&Cultivation, With<DirectPlayerControl>>()
        .iter(world)
        .next()
        .map_or(0, |c| c.karma);

    if cur_world != "mortal_jianghu" {
        let karma_heat = if player_karma <= -30 { 8 * delta_days as i32 } else { 0 };
        let heat_delta = if faction_id.as_deref() == Some("void_rebel_host") {
            6 * delta_days as i32
        } else if office_rank >= 6 {
            -(2 * delta_days as i32)
        } else {
            2 * delta_days as i32
        } + karma_heat;
        let triggered_purge = {
            let mut imm = world.resource_mut::<ImmortalState>();
            imm.purge_heat = (imm.purge_heat + heat_delta).clamp(0, 100);
            if office_rank < 6 && (imm.corruption_evidence >= 50 || imm.purge_heat >= 75) && !imm.pending_audit {
                imm.pending_audit = true;
                imm.active_edict = Some("Imperial Censorate Audit Summons".to_string());
            }
            if imm.purge_heat >= 85 && office_rank < 6 {
                imm.purge_heat = 25;
                imm.active_edict = Some("Censorate Investigation".to_string());
                true
            } else {
                false
            }
        };
        if triggered_purge {
            push_log(world, "An Imperial Censorate decree denounces your house, Court purge agents stir!");
        }
    }
}

fn step_stored_mortal_plane(world: &mut World, mortal_days: u32) {
    let mortal_realms: Vec<(String, u32)> = {
        let reg = world.resource::<ContentRegistry>();
        reg.realm_ladder()
            .into_iter()
            .filter(|r| r.tier == Tier::Mortal)
            .map(|r| (r.name.clone(), r.lifespan))
            .collect()
    };
    let name_pool = world.resource::<ContentRegistry>().name_pools.get("jianghu_person").cloned();
    let clan_name = world.resource::<ClanState>().name.clone();
    let cur_world = world.resource::<ImmortalState>().current_world.clone();

    let mut newly_ascended: Vec<AscendedKin> = Vec::new();
    if let Some(mut hs) = world.get_resource_mut::<crate::furniture::HomesteadState>() {
        for jar in &mut hs.buried_wines {
            jar.dilation_bonus_days = jar.dilation_bonus_days.saturating_add(mortal_days);
        }
    }
    {
        let mut imm = world.resource_mut::<ImmortalState>();
        let bless_bonus = ((imm.tribulation_blessings + imm.smuggled_altar_blessings) * 8).min(35);
        let forged_bounties = imm.forged_bounty_factions.clone();
        imm.mortal_days_accum += mortal_days;
        let years_gained = imm.mortal_days_accum / 30;
        imm.mortal_days_accum %= 30;
        imm.mortal_years_elapsed += years_gained;

        let Some(mortal) = imm.stored_planes.get_mut("mortal_jianghu") else { return };
        let ws = &mut mortal.world_state;
        for fid in &forged_bounties {
            if let Some(fac) = ws.factions.get_mut(fid) {
                fac.power = (fac.power - 2).max(5);
            }
        }
        let mut rng = SimRng::from_state(ws.rng);
        ws.last_simulated_day += mortal_days;
        let mday = ws.last_simulated_day + 1;
        let clan_label = if clan_name.is_empty() { "Mortal Lineage" } else { clan_name.as_str() };

        let steps = years_gained.clamp(1, 60);
        let extra_age = years_gained.saturating_sub(steps);
        for s_idx in 0..steps {
            let step_age = if years_gained == 0 {
                0
            } else if s_idx + 1 == steps {
                1 + extra_age
            } else {
                1
            };
            for npc in &mut ws.npcs {
                if !npc.alive {
                    continue;
                }
                npc.age += step_age;
                if npc.age >= npc.lifespan {
                    npc.alive = false;
                    ws.chronicles.push(ChronicleEntry {
                        day: mday,
                        category: "Passing".to_string(),
                        text: format!("In the Lower World, {} reached the end of lifespan.", npc.name),
                    });
                    continue;
                }
                if rng.chance(15 + bless_bonus) && npc.realm_idx + 1 < mortal_realms.len() {
                    npc.realm_idx += 1;
                    npc.lifespan = mortal_realms[npc.realm_idx].1;
                }
                // High-realm mortal elites/kin ascend to the Immortal Realm across passing eras!
                if npc.realm_idx >= mortal_realms.len().saturating_sub(2) && rng.chance(18 + bless_bonus) {
                    npc.alive = false;
                    newly_ascended.push(AscendedKin {
                        name: npc.name.clone(),
                        relation: "Mortal Lineage Cultivator".to_string(),
                        origin_faction: npc.faction.clone(),
                        world_id: cur_world.clone(),
                        realm: "true_immortal".to_string(),
                        ascended_mortal_day: mday,
                    });
                }
            }

            // Descendants from the player's own mortal clan/sect may shatter the gate!
            if years_gained >= 1 && rng.chance(35 + bless_bonus / 2) {
                let desc_name = name_pool
                    .as_ref()
                    .map_or_else(|| format!("Descendant #{}", ws.last_simulated_day), |p| crate::names::generate(p, &mut rng));
                ws.push_legend(format!(
                    "Mortal Year {}: {desc_name} of {clan_label} shattered the Tribulation Gate and ascended!",
                    mday / 30 + 1
                ));
                newly_ascended.push(AscendedKin {
                    name: desc_name,
                    relation: format!("Descendant of {clan_label}"),
                    origin_faction: "jianghu".to_string(),
                    world_id: cur_world.clone(),
                    realm: "true_immortal".to_string(),
                    ascended_mortal_day: mday,
                });
            }
        }
        ws.rng = rng.state();
    }

    if !newly_ascended.is_empty() {
        let first_name = newly_ascended[0].name.clone();
        world.resource_mut::<ImmortalState>().ascended_kin.extend(newly_ascended);
        push_log(
            world,
            format!("Golden lotus light descends from the Star Gate, {first_name} from the Mortal Realm has ascended!"),
        );
    }
}

#[allow(dead_code)]
fn build_world_state_for_plane(seed: u64, world_id: &str, reg: &ContentRegistry) -> WorldState {
    let wdef = &reg.worlds[world_id];
    let mut rng = SimRng::derive(seed ^ 0x517C_C1B7_2722_0A95, streams::WORLD_SIM);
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
    let mut sites = Vec::new();
    for (idx, bid) in wdef.biomes.iter().enumerate() {
        if let Some(b) = reg.biomes.get(bid) {
            let kind = match b.kind {
                BiomeKind::Settlement => SiteKind::Sect,
                BiomeKind::Realm => SiteKind::SecretRealm,
            };
            let faction = wdef.factions.first().cloned().unwrap_or_else(|| "orthodox_court".to_string());
            let realm_b = b.leads_to.first().cloned();
            sites.push(OverworldSite {
                id: idx as u16,
                name: b.name.clone(),
                kind,
                faction,
                biome_id: b.id.clone(),
                realm_biome: realm_b,
                x: 20 + ((idx * 12) % 40) as i32,
                y: 15 + ((idx * 8) % 20) as i32,
                danger: if kind == SiteKind::SecretRealm { 8 } else { 4 },
                prosperity: 100,
                cleared: false,
                active_event: None,
                snapshot: None,
                discovered: true,
                procedural_tag: None,
                gate_rung_cleared: 0,
                footprint: Vec::new(),
            });
        }
    }
    let mut npcs = Vec::new();
    if let Some(pool) = reg.name_pools.get("jianghu_person") {
        for i in 0..8 {
            let nid = 2_000_000u64 + i as u64;
            let fac = wdef.factions.get(i % wdef.factions.len().max(1)).cloned().unwrap_or_else(|| "orthodox_court".to_string());
            let name = crate::names::generate(pool, &mut rng);
            npcs.push(BackgroundNpc {
                id: nid,
                name,
                faction: fac,
                site_id: 0,
                realm_idx: 11,
                age: 500 + (i as u32) * 140,
                lifespan: 50000,
                spouse: None,
                children: Vec::new(),
                rival: None,
                alive: true,
                titles: vec!["Immortal Scholar".to_string()],
            });
        }
    }
    let (plane_grid, plane_explored, start_pos) = build_immortal_overworld_grid(world_id, &sites);
    WorldState {
        rng: rng.state(),
        current_site: 0,
        overland_active: true,
        overworld_pos: start_pos,
        wilderness_snapshots: Vec::new(),
        last_simulated_day: 0,
        next_npc_id: 2_000_100,
        day_age_accum: 0,
        sites,
        factions,
        npcs,
        chronicles: vec![ChronicleEntry {
            day: 1,
            category: "Heaven".to_string(),
            text: format!("Arrived in {}, where qi flows {}x denser than the Mortal Jianghu.", wdef.name, wdef.qi_density_percent / 100),
        }],
        legends: Vec::new(),
        pending_heavenfall_site: None,
        grid: plane_grid,
        overworld_explored: plane_explored,
        ..WorldState::default()
    }
}

#[allow(dead_code)]
fn build_immortal_overworld_grid(
    world_id: &str,
    sites: &[OverworldSite],
) -> (crate::worldgen::OverworldGrid, Vec<String>, Option<(i32, i32)>) {
    use crate::worldgen::{OverworldGrid, OverworldTerrain as T};
    let (w, h) = (80i32, 50i32);
    let mut rows = Vec::with_capacity(h as usize);
    for y in 0..h {
        let mut row = String::with_capacity(w as usize);
        for x in 0..w {
            let v = ((x * 37 + y * 53 + x * y * 13) & 31) as u32;
            let terrain = if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                T::HighPeaks
            } else {
                match world_id {
                    "jade_cloud_heaven" => match v {
                        0..=6 => T::SpiritValley,
                        7..=9 => T::HighPeaks,
                        10..=11 => T::River,
                        _ => T::Plains,
                    },
                    "star_iron_battlefield" => match v {
                        0..=8 => T::Hills,
                        9..=12 => T::HighPeaks,
                        _ => T::Plains,
                    },
                    "eternal_night_nether_heaven" => match v {
                        0..=6 => T::SpiritMarsh,
                        7..=9 => T::River,
                        10..=14 => T::BambooForest,
                        _ => T::Plains,
                    },
                    _ => match v {
                        0..=7 => T::SpiritValley,
                        8..=10 => T::SnowPeaks,
                        11..=14 => T::Road,
                        _ => T::Plains,
                    },
                }
            };
            row.push(terrain.code());
        }
        rows.push(row);
    }
    let mut grid = OverworldGrid { rows };
    for s in sites {
        grid.set(s.x, s.y, T::Road);
    }
    for pair in sites.windows(2) {
        let (x0, y0) = (pair[0].x, pair[0].y);
        let (x1, y1) = (pair[1].x, pair[1].y);
        for x in x0.min(x1)..=x0.max(x1) {
            grid.set(x, y0, T::Road);
        }
        for y in y0.min(y1)..=y0.max(y1) {
            grid.set(x1, y, T::Road);
        }
    }
    let explored = grid.initial_explored(sites);
    let start_pos = sites.first().map(|s| (s.x, s.y)).or(Some((w / 2, h / 2)));
    (grid, explored, start_pos)
}

impl Simulation {
    pub fn immortal_state(&self) -> &ImmortalState {
        self.world().resource::<ImmortalState>()
    }

    pub fn immortal_overview(&self) -> ImmortalOverviewView {
        let imm = self.world().resource::<ImmortalState>();
        let reg = self.content();
        let wdef = reg.worlds.get(&imm.current_world);
        let office_label = imm
            .office
            .as_ref()
            .and_then(|o| reg.offices.get(o))
            .map_or_else(|| "Unranked Immortal Guest".to_string(), |o| format!("{} ({}, Rank {})", o.name, o.ministry, o.rank));
        let faction_label = imm
            .court_faction
            .as_ref()
            .and_then(|f| reg.factions.get(f))
            .map_or_else(|| "Independent Immortal".to_string(), |f| f.name.clone());
        let mut available_worlds: Vec<_> = reg
            .worlds
            .values()
            .map(|w| (w.id.clone(), w.name.clone(), w.time_ratio, w.qi_density_percent))
            .collect();
        available_worlds.sort_by_key(|w| w.2);
        let mut offices: Vec<_> = reg
            .offices
            .values()
            .map(|o| {
                let held = imm.office.as_deref() == Some(o.id.as_str());
                (o.id.clone(), o.name.clone(), o.ministry.clone(), o.rank, o.merit_required, held)
            })
            .collect();
        offices.sort_by_key(|o| o.3);
        let mortal_nemeses: Vec<(u64, String, u8)> = self
            .world()
            .resource::<crate::nemesis::NemesisBoard>()
            .records
            .iter()
            .filter(|r| r.status == crate::nemesis::NemesisStatus::Active)
            .map(|r| (r.id, r.name.clone(), r.rank))
            .collect();
        let mortal_ws = imm
            .stored_planes
            .get("mortal_jianghu")
            .map(|p| &p.world_state)
            .unwrap_or_else(|| self.world().resource::<WorldState>());
        let mortal_factions: Vec<(String, String, i32)> = mortal_ws
            .factions
            .values()
            .map(|f| (f.id.clone(), f.name.clone(), f.power))
            .collect();
        ImmortalOverviewView {
            current_world_name: wdef.map_or_else(|| imm.current_world.clone(), |w| w.name.clone()),
            time_ratio: wdef.map_or(1, |w| w.time_ratio),
            qi_density_percent: wdef.map_or(100, |w| w.qi_density_percent),
            ascended: imm.ascended,
            mortal_years_elapsed: imm.mortal_years_elapsed,
            merit: imm.merit,
            office_label,
            faction_label,
            patron: imm.patron_name.clone(),
            active_edict: imm.active_edict.clone(),
            purge_heat: imm.purge_heat,
            celestial_war_active: imm.celestial_war_active,
            corruption_evidence: imm.corruption_evidence,
            pending_audit: imm.pending_audit,
            smuggled_altar_blessings: imm.smuggled_altar_blessings,
            tribulation_blessings: imm.tribulation_blessings,
            mortal_nemeses,
            mortal_factions,
            available_worlds,
            offices,
            ascended_kin: imm.ascended_kin.clone(),
        }
    }

    /// Attempt the Nine-Heavens Ascension Tribulation at Peak `Tribulation Transcendence`
    /// to shed mortal fetters and ascend to `Jade Cloud Lower Heaven` as a True Immortal.
    pub fn ascend_to_immortal_realm(&mut self) -> Result<String, String> {
        self.ascend_to_immortal_realm_inner(false, true)
    }

    pub(crate) fn ascend_to_immortal_realm_inner(
        &mut self,
        via_gate: bool,
        record_replay: bool,
    ) -> Result<String, String> {
        if self.is_sect_mode() {
            return Err("Return to embodied Patriarch control (F6) before facing the Ascension Gate.".to_string());
        }
        let player = self.controlled_creature().ok_or("No living cultivator in control.")?;
        if self.world().resource::<ImmortalState>().ascended {
            return Err("You have already ascended beyond the Mortal Gate.".to_string());
        }
        if !via_gate {
            if let Some(enemy) = crate::cultivation::hostile_in_view(self.world_mut(), player) {
                return Err(format!("Clear nearby foes ({enemy}) before summoning the Ascension Tribulation."));
            }
            {
                let cult = self.world().get::<Cultivation>(player).ok_or("No cultivation root.")?;
                let reg = self.content();
                let realm = reg.realms.get(&cult.realm).ok_or("Unknown realm.")?;
                if cult.realm != "tribulation_transcendence"
                    || cult.stage < realm.last_stage()
                    || cult.progress < realm.progress_per_stage
                {
                    return Err("Reach Peak Tribulation Transcendence to open the Immortal Ascension Gate.".to_string());
                }
                if self.world().get::<Qi>(player).is_some_and(|q| q.current < q.max) {
                    return Err("Fill your dantian to capacity before calling down Ascension Thunder.".to_string());
                }
            }
        }

        // Nine-Heavens Ascension Tribulation damage test scaled to % of max HP, mitigated by wards & ThreePaths!
        let max_hp = self.world().get::<Health>(player).map_or(100, |h| h.max.max(20));
        let ward_pct = crate::gear::equipped_gear_summary(self.world(), player).tribulation_ward_pct.clamp(0, 55);
        let paths = self.world().get::<ThreePaths>(player).copied().unwrap_or_default();
        let path_mit = ((paths.body_stage as i32 + paths.soul_stage as i32) * 3).min(25);
        let eff_pct = (42 - ward_pct / 2 - path_mit).clamp(15, 45);
        let trib_dmg = (max_hp as i64 * eff_pct as i64 / 100).max(10) as i32;
        {
            let mut hp = self.world_mut().get_mut::<Health>(player).ok_or("No mortal body.")?;
            hp.current = (hp.current - trib_dmg).max(1);
        }

        // Transform into True Immortal and unlock lower-heaven starter canon if capped below.
        let upgrade_method = {
            let reg = self.content();
            self.world().get::<Cultivation>(player).is_some_and(|cult| {
                let cap_low = cult
                    .method
                    .as_ref()
                    .and_then(|m| reg.methods.get(m))
                    .and_then(|m| reg.realms.get(&m.max_realm))
                    .is_none_or(|r| r.tier == Tier::Mortal);
                cap_low && reg.methods.contains_key("jade_cloud_entry_verse")
            })
        };
        if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
            cult.realm = "true_immortal".to_string();
            cult.stage = 0;
            cult.progress = 0;
            cult.breakthrough_aid = 0;
            if upgrade_method {
                cult.method = Some("jade_cloud_entry_verse".to_string());
            }
        }
        crate::cultivation::recompute_stats(self.world_mut(), player);
        if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
            hp.current = hp.max;
        }
        if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
            qi.current = qi.max;
        }

        let p_name = self
            .world()
            .get::<DisplayName>(player)
            .map_or_else(|| "Ascended Sovereign".to_string(), |n| n.0.clone());
        let p_id = self.world().get::<StableId>(player).map_or(0, |s| s.0);
        let p_age = self.world().get::<Persona>(player).map_or(100, |p| p.age);
        {
            let mut clan = self.world_mut().resource_mut::<ClanState>();
            clan.reputation += 100;
            clan.ancestors.push(AncestorEntry {
                id: p_id,
                name: p_name.clone(),
                realm: "True Immortal".to_string(),
                age: p_age,
                cause: "Ascended through Nine-Heavens Tribulation".to_string(),
                epithet: if via_gate { "Living Patriarch".to_string() } else { String::new() },
            });
        }
        {
            let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY + 1) as u32;
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            ws.push_legend(format!("Day {day}: {p_name} shattered the sky and ascended into the Immortal Realm!"));
        }
        let player_karma = self.world().get::<Cultivation>(player).map_or(0, |c| c.karma);
        let karma_merit = (player_karma.max(0) / 2).min(50);
        self.world_mut().resource_mut::<ImmortalState>().ascended = true;
        self.world_mut().resource_mut::<ImmortalState>().merit += 25 + karma_merit;

        self.switch_plane("jade_cloud_heaven")?;
        if record_replay {
            self.push_replay(ReplayCommand::AscendImmortal);
        }
        push_log(
            self.world_mut(),
            format!("Clouds part! {p_name} ascends into Jade Cloud Lower Heaven as a True Immortal (+25 Merit)!"),
        );
        Ok(format!("{p_name} ascended to True Immortal in Jade Cloud Lower Heaven!"))
    }

    /// Travel across worlds (`jade_cloud_heaven`, `star_iron_battlefield`, `empyrean_court_capital`,
    /// or return to `mortal_jianghu`), freezing the departed world cleanly.
    pub fn travel_world(&mut self, world_id: &str) -> Result<String, String> {
        if !self.immortal_state().ascended {
            return Err("Only an ascended Immortal can cross the Void Sea between worlds.".to_string());
        }
        if self.immortal_state().current_world == world_id {
            return Err("You already stand in that world.".to_string());
        }
        if !self.content().worlds.contains_key(world_id) {
            return Err(format!("Unknown world `{world_id}`."));
        }
        if let Some(player) = self.controlled_creature()
            && let Some(enemy) = crate::cultivation::hostile_in_view(self.world_mut(), player)
        {
            return Err(format!("Cannot step through the Astral Gate with {enemy} nearby!"));
        }
        self.switch_plane(world_id)?;
        self.push_replay(ReplayCommand::TravelWorld(world_id.to_string()));
        let wname = self.content().worlds[world_id].name.clone();
        push_log(self.world_mut(), format!("Immortal qi folds space, you step into {wname}."));
        Ok(format!("Arrived in {wname}."))
    }

    pub(crate) fn switch_plane(&mut self, target_world: &str) -> Result<(), String> {
        let player = self.controlled_creature().ok_or("No embodied controller.")?;
        crate::nemesis::withdraw_all(self.world_mut());
        let leader_id = self.world().get::<StableId>(player).map(|s| s.0);
        let companions: Vec<Entity> = self
            .world()
            .iter_entities()
            .filter(|e| !e.contains::<Dead>() && e.get::<Companion>().is_some_and(|c| Some(c.leader) == leader_id))
            .map(|e| e.id())
            .collect();
        let mut travellers = BTreeSet::from([player]);
        for m in std::iter::once(player).chain(companions.iter().copied()) {
            travellers.insert(m);
            if let Some(inv) = self.world().get::<Inventory>(m) {
                travellers.extend(inv.items.iter().copied());
            }
            if let Some(body) = self.world().get::<Body>(m) {
                travellers.extend(body.equipped());
            }
        }
        let world = self.world_mut();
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
        let snap = PlaneSnapshot {
            world_state: world.resource::<WorldState>().clone(),
            active_site: SiteSnapshot {
                biome: world.resource::<ActiveBiome>().0.clone(),
                zone_name: world.resource::<ZoneName>().0.clone(),
                dungeon: world.resource::<Dungeon>().clone(),
                active_map: old_map.to_ascii(),
                active_explored,
                active_entities,
                active_surfaces,
            },
        };

        let cur_world = world.resource::<ImmortalState>().current_world.clone();
        if cur_world == "mortal_jianghu" {
            let inferred = crate::heaven_court_depth::infer_continent_size(&world.resource::<WorldState>().grid);
            world.resource_mut::<crate::heaven_court_depth::HeavenCourtDepthState>().mortal_continent_size = inferred;
        }
        let restored = {
            let mut imm = world.resource_mut::<ImmortalState>();
            imm.stored_planes.insert(cur_world, snap);
            imm.current_world = target_world.to_string();
            imm.stored_planes.remove(target_world)
        };
        if target_world != "mortal_jianghu" {
            crate::heaven_court_depth::restore_avatar_if_ascending(world);
        }

        let (map, explored, preferred_entry) = match restored {
            Some(plane) => {
                let s = plane.active_site;
                let rows: Vec<&str> = s.active_map.iter().map(String::as_str).collect();
                let map = TileMap::from_ascii(&rows);
                let explored = rows_to_tileset(&s.active_explored, &map);
                let w = self.world_mut();
                w.insert_resource(plane.world_state);
                w.insert_resource(ActiveBiome(s.biome));
                w.insert_resource(ZoneName(s.zone_name));
                w.insert_resource(s.dungeon);
                w.insert_resource(map.clone());
                w.insert_resource(s.active_surfaces);
                crate::poi_directory::reset_floor_directory(w);
                spawn_entities(w, &s.active_entities);
                let center = GridPos::new(map.width() / 2, map.height() / 2);
                (map, explored, Some(center))
            }
            None => {
                let reg = self.content().clone();
                let plane_size = self
                    .world()
                    .resource::<crate::heaven_court_depth::HeavenCourtDepthState>()
                    .mortal_continent_size;
                let ws = crate::heaven_court_depth::build_full_immortal_continent(
                    self.seed(),
                    target_world,
                    &reg,
                    plane_size,
                );
                let site = ws.sites.first().cloned().ok_or("World has no biomes.")?;
                let biome = reg.biomes[&site.biome_id].clone();
                let mut biomes = vec![biome.id.clone(); if site.realm_biome.is_some() { 1 } else { biome.floors.max(1) as usize }];
                let mut zone_names = vec![biome.name.clone(); biomes.len()];
                if let Some(rb_id) = &site.realm_biome
                    && let Some(rb) = reg.biomes.get(rb_id)
                {
                    let n = rb.floors.max(1) as usize;
                    biomes.extend(std::iter::repeat_n(rb_id.clone(), n));
                    zone_names.extend(std::iter::repeat_n(rb.name.clone(), n));
                }
                let total = biomes.len().min(u8::MAX as usize) as u8;
                let base_seed = self.seed();
                let world_seed = base_seed ^ ((reg.worlds[target_world].time_ratio as u64 + 7).wrapping_mul(0xD6E8_FEB8_6659_FD93));
                let site_prov = ws.grid.province_at(site.x, site.y);
                let site_span = site.tile_span().max(1);
                let layout = crate::furniture::floor_layout_for_site(&biome, world_seed, 0, total, site_prov, site_span);
                {
                    let w = self.world_mut();
                    w.insert_resource(ws);
                    w.insert_resource(ActiveBiome(biome.id.clone()));
                    w.insert_resource(ZoneName(biome.name.clone()));
                    w.insert_resource(Dungeon {
                        floor: 0,
                        total,
                        cleared: false,
                        stored: Vec::new(),
                        biomes,
                        zone_names,
                        seed_offset: world_seed ^ base_seed,
                        cleared_at_tick: None,
                        last_surface_tick: None,
                        refresh_cycle: 0,
                        realm_profile: None,
                    });
                    w.insert_resource(layout.map.clone());
                    crate::poi_directory::reset_floor_directory(w);
                }
                self.populate_floor(&biome, &layout, 0, total).map_err(|e| format!("{e}"))?;
                let explored = TileSet::for_map(&layout.map);
                let entry = layout.rooms.first().map(|r| r.center());
                (layout.map, explored, entry)
            }
        };

        let entrance = map
            .find(Tile::StairsUp)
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
        crate::heaven_court_depth::spawn_heaven_floor_landmarks(self, target_world);
        self.refresh_vision();
        Ok(())
    }

    pub fn take_celestial_exam(&mut self) -> Result<String, String> {
        if !self.immortal_state().ascended {
            return Err("Only ascended immortals sit the Heavenly Court Examinations.".to_string());
        }
        let player = self.controlled_creature().ok_or("No embodied immortal in control.")?;
        let order = self
            .world()
            .get::<Cultivation>(player)
            .and_then(|c| self.content().realms.get(&c.realm).map(|r| r.order))
            .unwrap_or(11);
        if self.immortal_state().last_exam_order == Some(order) {
            return Err("You have already passed the Court examination for this realm tier.".to_string());
        }
        let soul = self.world().get::<ThreePaths>(player).map_or(0, |p| p.soul_stage as i32);
        let daos = self.world().get::<DaoMastery>(player).map_or(0, |d| d.daos.len() as i32);
        let gain = 30 + (order as i32 - 11).max(0) * 15 + soul * 5 + daos * 5;
        {
            let mut imm = self.world_mut().resource_mut::<ImmortalState>();
            imm.merit += gain;
            imm.last_exam_order = Some(order);
        }
        self.push_replay(ReplayCommand::TakeCelestialExam);
        push_log(
            self.world_mut(),
            format!("You top the Golden Dao Thesis at the Celestial Examination (+{gain} Court Merit)!"),
        );
        Ok(format!("Passed Celestial Examination (+{gain} merit)."))
    }

    pub fn claim_court_office(&mut self, office_id: &str) -> Result<String, String> {
        if !self.immortal_state().ascended {
            return Err("Ascend to the Immortal Realm first.".to_string());
        }
        let player = self.controlled_creature().ok_or("No embodied immortal.")?;
        let odef = self
            .content()
            .offices
            .get(office_id)
            .cloned()
            .ok_or_else(|| format!("Unknown office `{office_id}`."))?;
        let my_order = self
            .world()
            .get::<Cultivation>(player)
            .and_then(|c| self.content().realms.get(&c.realm).map(|r| r.order))
            .unwrap_or(0);
        let req_order = self.content().realms[&odef.min_realm].order;
        if my_order < req_order {
            return Err(format!("Requires {} realm for {}.", self.content().realms[&odef.min_realm].name, odef.name));
        }
        let karma = self.world().get::<Cultivation>(player).map_or(0, |c| c.karma);
        let discount = (karma.max(0) / 4).min(25);
        let req_merit = (odef.merit_required - discount).max(0);
        let merit = self.immortal_state().merit;
        if merit < req_merit {
            return Err(format!("Requires {req_merit} merit (have {merit})."));
        }
        self.world_mut().resource_mut::<ImmortalState>().office = Some(office_id.to_string());
        self.push_replay(ReplayCommand::ClaimOffice(office_id.to_string()));
        push_log(self.world_mut(), format!("Imperial seal bestowed: you are appointed {} ({})!", odef.name, odef.ministry));
        Ok(format!("Appointed {}.", odef.name))
    }

    pub fn pledge_court_faction(&mut self, faction_id: &str) -> Result<String, String> {
        if !self.immortal_state().ascended {
            return Err("Ascend to the Immortal Realm first.".to_string());
        }
        let fdef = self
            .content()
            .factions
            .get(faction_id)
            .cloned()
            .ok_or_else(|| format!("Unknown faction `{faction_id}`."))?;
        let patron = match faction_id {
            "orthodox_court" => "Grand Marshal Xuanming",
            "censorate_clique" => "Censor-in-Chief Bai",
            _ => "Star-Splitter Wuyin",
        };
        {
            let mut imm = self.world_mut().resource_mut::<ImmortalState>();
            imm.court_faction = Some(faction_id.to_string());
            imm.patron_name = Some(patron.to_string());
            imm.merit += 20;
            if faction_id == "void_rebel_host" {
                imm.purge_heat = (imm.purge_heat + 25).min(100);
            }
        }
        self.push_replay(ReplayCommand::PledgeCourtFaction(faction_id.to_string()));
        push_log(
            self.world_mut(),
            format!("You align with {} under the patronage of {patron} (+20 Merit).", fdef.name),
        );
        Ok(format!("Aligned with {} (Patron: {patron}).", fdef.name))
    }

    pub fn issue_heavenly_edict(&mut self, edict_kind: u8) -> Result<String, String> {
        let imm = self.immortal_state().clone();
        if !imm.ascended {
            return Err("Only an immortal official may sign Heavenly Edicts.".to_string());
        }
        let rank = imm
            .office
            .as_ref()
            .and_then(|id| self.content().offices.get(id).map(|o| o.rank))
            .unwrap_or(0);
        if rank < 4 && !matches!(edict_kind, 2) {
            return Err("Requires Rank 4 (Astral Banner General) or higher to sign Court Edicts.".to_string());
        }
        let player = self.controlled_creature().ok_or("No embodied immortal.")?;
        let pos = self.world().get::<GridPos>(player).copied().unwrap_or(GridPos::new(3, 3));
        let msg = match edict_kind {
            0 => {
                self.world_mut().resource_mut::<ImmortalState>().active_edict = Some("Immortal Rain Blessing".to_string());
                let _ = self.spawn_item("immortal_spirit_jade", pos);
                "You sign the Decree of Immortal Rain: mortal descendants prosper and celestial jade condenses!".to_string()
            }
            1 => {
                let mut spots: Vec<GridPos> = self
                    .tile_map()
                    .iter()
                    .filter(|(p, t)| t.is_walkable() && p.chebyshev(pos) >= 5)
                    .map(|(p, _)| p)
                    .collect();
                if spots.is_empty() {
                    spots = self.tile_map().iter().filter(|(p, t)| t.is_walkable() && *p != pos).map(|(p, _)| p).collect();
                }
                for s in spots.into_iter().take(2) {
                    let _ = self.spawn_creature("astral_fiend", s, false);
                }
                let mut st = self.world_mut().resource_mut::<ImmortalState>();
                st.active_edict = Some("Astral Crusade Decree".to_string());
                st.celestial_war_active = true;
                "Astral Crusade declared, Shattered-Star Fiends materialize on the outer ramparts!".to_string()
            }
            _ => {
                let mut st = self.world_mut().resource_mut::<ImmortalState>();
                st.purge_heat = 0;
                st.active_edict = Some("Imperial Amnesty Seal".to_string());
                "Your Imperial Amnesty Seal clears all Censorate suspicion (Purge Heat 0).".to_string()
            }
        };
        self.push_replay(ReplayCommand::IssueEdict(edict_kind));
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn court_corruption_action(&mut self, act: CourtCorruptionAction) -> Result<String, String> {
        self.court_corruption_inner(act, true)
    }

    pub(crate) fn court_corruption_inner(&mut self, act: CourtCorruptionAction, record: bool) -> Result<String, String> {
        if !self.immortal_state().ascended {
            return Err("Only an ascended Immortal in the Heavenly Court may alter decrees or ledgers.".to_string());
        }
        let player = self.controlled_creature().ok_or("No embodied immortal in control.")?;
        let office_id = self.immortal_state().office.clone();
        let office_rank = office_id
            .as_ref()
            .and_then(|id| self.content().offices.get(id).map(|o| o.rank))
            .unwrap_or(0);

        let mut msg = match act {
            CourtCorruptionAction::BlessKinTribulation => {
                if office_rank < 1 {
                    return Err("Hold at least a Rank-1 Court Office to cloak lower-realm tribulations.".to_string());
                }
                {
                    let mut clan = self.world_mut().resource_mut::<ClanState>();
                    clan.reputation += 25;
                }
                let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY + 1) as u32;
                let promoted = {
                    let max_mortal_idx = self
                        .content()
                        .realm_ladder()
                        .into_iter()
                        .filter(|r| r.tier == Tier::Mortal)
                        .count()
                        .saturating_sub(1);
                    let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                    imm.tribulation_blessings += 1;
                    imm.corruption_evidence = (imm.corruption_evidence + 14).min(100);
                    imm.purge_heat = (imm.purge_heat + 10).min(100);
                    if let Some(mortal) = imm.stored_planes.get_mut("mortal_jianghu") {
                        let ws = &mut mortal.world_state;
                        if let Some(npc) = ws.npcs.iter_mut().find(|n| n.alive && n.realm_idx < max_mortal_idx) {
                            npc.realm_idx += 1;
                            let name = npc.name.clone();
                            ws.chronicles.push(ChronicleEntry {
                                day,
                                category: "Blessing".to_string(),
                                text: format!("A golden thunder-shield parted {name}'s sky bottleneck cleanly!"),
                            });
                            Some(name)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };
                if let Some(n) = promoted {
                    format!("Rigged lower-realm tribulation thunder for {n} (+25 Clan Rep, +Tribulation Ward).")
                } else {
                    "Sealed a golden lightning talisman across your mortal bloodline's tribulation clouds (+25 Clan Rep).".to_string()
                }
            }
            CourtCorruptionAction::OrbitalSmiteNemesis(target_id) => {
                if office_rank < 1 {
                    return Err("Hold at least a Rank-1 Court Office to direct Ministry of Thunder strikes.".to_string());
                }
                let smitten = {
                    let mut board = self.world_mut().resource_mut::<crate::nemesis::NemesisBoard>();
                    let idx = if target_id == 0 {
                        board
                            .records
                            .iter()
                            .enumerate()
                            .filter(|(_, r)| r.status == crate::nemesis::NemesisStatus::Active)
                            .max_by_key(|(_, r)| (r.rank, r.grudge))
                            .map(|(i, _)| i)
                    } else {
                        board
                            .records
                            .iter()
                            .position(|r| r.id == target_id && r.status == crate::nemesis::NemesisStatus::Active)
                    };
                    if let Some(i) = idx {
                        let rec = &mut board.records[i];
                        rec.status = crate::nemesis::NemesisStatus::Slain;
                        Some((rec.id, rec.name.clone(), rec.faction.clone()))
                    } else {
                        None
                    }
                };
                let Some((nid, nname, nfac)) = smitten else {
                    return Err("No active Mortal Nemesis remains on your Hierarchy Board to strike down.".to_string());
                };
                // Also strike live entity if currently loaded on floor.
                let live: Vec<Entity> = self
                    .world()
                    .iter_entities()
                    .filter(|e| e.get::<crate::nemesis::NemesisMark>().is_some_and(|m| m.0 == nid) && !e.contains::<Dead>())
                    .map(|e| e.id())
                    .collect();
                for e in live {
                    if let Ok(mut em) = self.world_mut().get_entity_mut(e) {
                        em.insert(Dead);
                    }
                }
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.heart_demon = cult.heart_demon.saturating_sub(10);
                    cult.karma -= 8;
                }
                let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY + 1) as u32;
                {
                    let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                    imm.corruption_evidence = (imm.corruption_evidence + 22).min(100);
                    imm.purge_heat = (imm.purge_heat + 18).min(100);
                    if let Some(mortal) = imm.stored_planes.get_mut("mortal_jianghu") {
                        mortal.world_state.chronicles.push(ChronicleEntry {
                            day,
                            category: "Smite".to_string(),
                            text: format!("{nname} ({nfac}) was obliterated by unscheduled Ministry of Thunder bolts!"),
                        });
                    }
                }
                format!("Falsified a Heaven-Defying charge and orbital-smote mortal rival {nname} (-10 Heart Demon)!")
            }
            CourtCorruptionAction::WhitewashOwnKarma => {
                if office_rank < 2 {
                    return Err("Requires Rank 2 (Jade Ledger Attendant) or higher to alter Karmic Registers.".to_string());
                }
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.karma = cult.karma.max(0) + 15;
                }
                {
                    let mut rep = self.world_mut().resource_mut::<crate::social::Reputation>();
                    for score in rep.0.values_mut() {
                        if *score < 0 {
                            *score = 0;
                        }
                    }
                }
                {
                    let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                    imm.corruption_evidence = (imm.corruption_evidence + 18).min(100);
                    imm.purge_heat = (imm.purge_heat + 12).min(100);
                }
                "Scraped dark ink off your Jade Karmic Slip (+15 virtuous Karma & wiped negative mortal bounties)!".to_string()
            }
            CourtCorruptionAction::PlantFabricatedBounty(fac_idx) => {
                if office_rank < 2 {
                    return Err("Requires Rank 2 (Jade Ledger Attendant) or higher to issue fabricated bounties.".to_string());
                }
                let (fac_id, fac_name) = match fac_idx {
                    0 => ("black_wind_bandits", "Black Wind Stronghold"),
                    1 => ("azure_cloud_sect", "Azure Cloud Sect"),
                    _ => ("emerald_market", "Emerald Market Guild"),
                };
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.add(CurrencyKind::ImmortalSpiritJade, 1);
                }
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.karma -= 10;
                }
                {
                    let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                    imm.corruption_evidence = (imm.corruption_evidence + 20).min(100);
                    imm.purge_heat = (imm.purge_heat + 15).min(100);
                    if !imm.forged_bounty_factions.iter().any(|s| s == fac_id) {
                        imm.forged_bounty_factions.push(fac_id.to_string());
                    }
                    if let Some(mortal) = imm.stored_planes.get_mut("mortal_jianghu")
                        && let Some(f) = mortal.world_state.factions.get_mut(fac_id)
                    {
                        f.power = (f.power - 18).max(5);
                        f.wealth = (f.wealth - 20).max(5);
                    }
                }
                format!("Framed {fac_name} as demon-tainted in the Celestial Edict Ledger (+1 Immortal Spirit Jade kickback)!")
            }
            CourtCorruptionAction::SmuggleAltarJade => {
                let paid_wallet = self.world_mut().get_mut::<Wallet>(player).is_some_and(|mut w| {
                    w.spend(CurrencyKind::ImmortalSpiritJade, 1) || w.spend(CurrencyKind::SpiritStone, 3)
                });
                if !paid_wallet {
                    let merit = self.immortal_state().merit;
                    if merit < 15 {
                        return Err("Need 1 Immortal Jade, 3 Spirit Stones, or 15 Court Merit to smuggle down the altar.".to_string());
                    }
                    self.world_mut().resource_mut::<ImmortalState>().merit -= 15;
                }
                {
                    let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                    imm.smuggled_altar_blessings += 1;
                    imm.corruption_evidence = (imm.corruption_evidence + 12).min(100);
                    imm.purge_heat = (imm.purge_heat + 8).min(100);
                }
                self.world_mut().resource_mut::<ClanState>().reputation += 30;
                if self.immortal_state().current_world != "mortal_jianghu" {
                    step_stored_mortal_plane(self.world_mut(), 30);
                }
                "Smuggled celestial jade & qi down your clan's Ancestral Incense Altar (+1 Altar Drop, +30 Clan Rep)!".to_string()
            }
            CourtCorruptionAction::SmuggleAltarScripture => {
                if self.immortal_state().merit < 10 {
                    return Err("Need 10 Court Merit to transcribe & smuggle a secret canon down the altar.".to_string());
                }
                {
                    let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                    imm.merit -= 10;
                    imm.smuggled_altar_blessings += 2;
                    imm.corruption_evidence = (imm.corruption_evidence + 16).min(100);
                    imm.purge_heat = (imm.purge_heat + 12).min(100);
                }
                self.world_mut().resource_mut::<ClanState>().reputation += 40;
                if self.immortal_state().current_world != "mortal_jianghu" {
                    step_stored_mortal_plane(self.world_mut(), 30);
                }
                "Whispered forbidden Immortal scripture down the Ancestral Altar (+2 Altar Drops, +40 Clan Rep)!".to_string()
            }
            CourtCorruptionAction::BribeCensorAuditor => {
                let paid_wallet = self.world_mut().get_mut::<Wallet>(player).is_some_and(|mut w| {
                    w.spend(CurrencyKind::ImmortalSpiritJade, 1) || w.spend(CurrencyKind::SpiritStone, 4)
                });
                if !paid_wallet {
                    if self.immortal_state().merit < 30 {
                        return Err("Need 1 Immortal Jade, 4 Spirit Stones, or 30 Merit to grease the Censorate envoy's palm.".to_string());
                    }
                    self.world_mut().resource_mut::<ImmortalState>().merit -= 30;
                }
                {
                    let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                    imm.corruption_evidence = imm.corruption_evidence.saturating_sub(45);
                    imm.purge_heat = imm.purge_heat.saturating_sub(35);
                    imm.pending_audit = false;
                    imm.active_edict = Some("Censorate Inquiry Quashed".to_string());
                }
                "Pressed celestial jade under the Censorate Auditor's teacup, audit docket mysteriously vanished!".to_string()
            }
            CourtCorruptionAction::BurnJadeLedgers => {
                let has_qi = self.world().get::<Qi>(player).is_some_and(|q| q.current >= 6);
                if !has_qi {
                    return Err("Need 6 Qi to ignite soul-fire over the Ministry Jade Archive.".to_string());
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current -= 6;
                }
                let spawn_raid = {
                    let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                    imm.corruption_evidence = 5;
                    imm.pending_audit = false;
                    imm.purge_heat = (imm.purge_heat + 15).min(100);
                    imm.purge_heat >= 90
                };
                if spawn_raid {
                    let pos = self.world().get::<GridPos>(player).copied().unwrap_or_default();
                    let spot = self
                        .tile_map()
                        .iter()
                        .filter(|(p, t)| t.is_walkable() && p.chebyshev(pos) >= 3)
                        .map(|(p, _)| p)
                        .next()
                        .unwrap_or(pos);
                    let _ = self.spawn_creature("censorate_inquisitor", spot, false);
                }
                "Azure qi-flames reduced incriminating jade tallies to drifting ash (Evidence 5%, +15 Heat)!".to_string()
            }
            CourtCorruptionAction::FrameRivalOfficial => {
                let silver = crate::skills::skill_level(self.world(), player, crate::skills::SkillId::SilverTongue);
                let merit = self.immortal_state().merit;
                if silver < 2 && merit < 20 {
                    return Err("Need Silver-Tongued skill Lv2 or 20 Court Merit to frame a rival colleague cleanly.".to_string());
                }
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.karma -= 12;
                }
                {
                    let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                    if silver < 2 {
                        imm.merit -= 10;
                    }
                    imm.corruption_evidence = 0;
                    imm.purge_heat = imm.purge_heat.saturating_sub(40);
                    imm.pending_audit = false;
                    imm.merit += 15;
                    imm.active_edict = Some("Rival Ministry Official Impeached".to_string());
                }
                "Pinning forged tribute tallies on a rival bureau chief cleared your ledger completely (+15 Merit, Evidence 0%)!".to_string()
            }
            CourtCorruptionAction::DefyAuditSquad => {
                let pos = self.world().get::<GridPos>(player).copied().unwrap_or_default();
                let mut spots: Vec<GridPos> = self
                    .tile_map()
                    .iter()
                    .filter(|(p, t)| t.is_walkable() && p.chebyshev(pos) >= 3)
                    .map(|(p, _)| p)
                    .collect();
                if spots.is_empty() {
                    spots = self.tile_map().iter().filter(|(p, t)| t.is_walkable() && *p != pos).map(|(p, _)| p).collect();
                }
                let mut spawned = 0;
                for s in spots.into_iter().take(2) {
                    if self.spawn_creature("censorate_inquisitor", s, false).is_ok() {
                        spawned += 1;
                    }
                }
                {
                    let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                    imm.pending_audit = false;
                    imm.purge_heat = 20;
                    imm.corruption_evidence = 15;
                    imm.active_edict = Some("Defied Censorate Warrant".to_string());
                }
                format!("You shatter the Censorate warrant seal, {spawned} Imperial Censorate Inquisitor(s) teleport in to arrest you!")
            }
            CourtCorruptionAction::ExtortCorruptLords => {
                if office_rank < 6 {
                    return Err("Only an Imperial Censor (Rank 6+) or higher can audit & extort corrupt lords.".to_string());
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.add(CurrencyKind::ImmortalSpiritJade, 1);
                }
                {
                    let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                    imm.corruption_evidence = 0;
                    imm.purge_heat = 0;
                    imm.pending_audit = false;
                    imm.merit += 25;
                    imm.active_edict = Some("Censorate 'Inspection' Levy".to_string());
                }
                "Your Censorate inspection terrified lower-ministry lords into 'voluntary silence gifts' (+1 Immortal Jade, +25 Merit)!".to_string()
            }
        };

        // Check if audit summons now opens.
        let trigger_audit = {
            let mut imm = self.world_mut().resource_mut::<ImmortalState>();
            if office_rank < 6 && (imm.corruption_evidence >= 50 || imm.purge_heat >= 75) && !imm.pending_audit {
                imm.pending_audit = true;
                imm.active_edict = Some("Imperial Censorate Audit Summons".to_string());
                true
            } else {
                false
            }
        };
        if trigger_audit {
            msg.push_str(" [WARNING: Imperial Censorate Audit Docket opened!]");
        }
        if record {
            self.push_replay(ReplayCommand::CourtCorruption(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
