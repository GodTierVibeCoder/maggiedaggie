//! Full-scale Immortal continent generation and initial floor landmark placement.

use crate::components::*;
use crate::content::ContentRegistry;
use crate::diyu_celestial::ImmortalPlaneLaw;
use crate::grid::{Direction, GridPos};
use crate::overworld_map;
use crate::rng::{SimRng, streams};
use crate::sim::Simulation;
use crate::world_sim::{
    BackgroundNpc, ChronicleEntry, FactionState, OverworldSite, SiteKind, WorldState,
};
use crate::worldgen::{
    ContinentSize, OverworldGrid, OverworldTerrain, RoadPathScratch, carve_overworld_road,
    refresh_site_footprints,
};
use std::collections::{BTreeMap, BTreeSet};
use super::*;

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
