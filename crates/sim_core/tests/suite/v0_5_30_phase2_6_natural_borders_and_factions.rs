use sim_core::atlas_intel::is_faction_site_known_on_atlas;
use sim_core::components::{Cultivation, Wallet};
use sim_core::poi_directory::read_directory_signpost_effect;
use sim_core::regional_factions::{
    TerritorySource, compute_natural_territory_grid, is_regional_minor_faction,
    site_influence_budget,
};
use sim_core::world_sim::{OverworldSite, SiteKind, try_war_capture_site};
use sim_core::worldgen::{ClimateProvince, ContinentSize, OverworldGrid, OverworldTerrain};
use sim_core::{ContentRegistry, Simulation, WorldConfig};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn regional_minor_factions_spawn_across_provinces_and_respect_turn1_fog() {
    let mut sim = Simulation::new(
        content(),
        WorldConfig {
            seed: 2601,
            continent_size: ContinentSize::Continental,
            ..Default::default()
        },
    )
    .unwrap();
    sim.advance_until_input();

    let ws = sim.world_state();
    let minor_provs: BTreeSet<ClimateProvince> = ws
        .sites
        .iter()
        .filter(|s| is_regional_minor_faction(&s.faction))
        .map(|s| ws.grid.province_at(s.x, s.y))
        .collect();
    assert!(
        minor_provs.len() >= 5,
        "Continental world should spread regional minor factions across provinces: {minor_provs:?}"
    );
    let minor_fac_count = ws
        .factions
        .keys()
        .filter(|fid| is_regional_minor_faction(fid))
        .count();
    assert!(minor_fac_count >= 10, "expected >=10 registered minor factions, got {minor_fac_count}");

    // Turn 1: Great Powers AND public lawful minor HQs show borders so the world feels alive;
    // distant unvisited minor satellite Villages and outlaw BanditFortress dens stay fogged.
    let intel = sim.atlas_intel();
    let empty_q = BTreeSet::new();
    let great_known = ws
        .sites
        .iter()
        .filter(|s| s.faction == "azure_cloud_sect" || s.faction == "mortal_imperial_court")
        .any(|s| is_faction_site_known_on_atlas(s, ws, intel, &empty_q, ""));
    assert!(great_known, "Great Powers must show Turn-1 rough borders");

    let lawful_minor_hq_known = ws
        .sites
        .iter()
        .any(|s| is_regional_minor_faction(&s.faction) && matches!(s.kind, SiteKind::Sect | SiteKind::MarketTown) && is_faction_site_known_on_atlas(s, ws, intel, &empty_q, ""));
    assert!(lawful_minor_hq_known, "public lawful minor faction HQs must be visible on Turn-1 Factions Atlas");

    let (px, py) = ws.player_overworld_pos();
    let cur_prov = ws.grid.province_at(px, py);
    if let Some(distant_sat) = ws.sites.iter().find(|s| {
        is_regional_minor_faction(&s.faction)
            && ws.grid.province_at(s.x, s.y) != cur_prov
            && s.kind == SiteKind::Village
            && !s.discovered
    }) {
        assert!(
            !is_faction_site_known_on_atlas(distant_sat, ws, intel, &empty_q, ""),
            "distant unvisited minor satellite village should stay fogged at Turn 1"
        );
    }
    if let Some(bandit_den) = ws.sites.iter().find(|s| is_regional_minor_faction(&s.faction) && s.kind == SiteKind::BanditFortress) {
        assert!(
            !is_faction_site_known_on_atlas(bandit_den, ws, intel, &empty_q, ""),
            "outlaw bandit stronghold should stay fogged at Turn 1"
        );
    }

    // Reading the local Town Gate Directory Signpost charts the current province's lawful minor
    // satellite Villages while keeping hidden BanditFortress dens fogged.
    let _ = read_directory_signpost_effect(sim.world_mut());
    let ws2 = sim.world_state();
    let intel2 = sim.atlas_intel();
    assert!(intel2.charted_provinces.contains(cur_prov.id()));
    for s in ws2.sites.iter().filter(|s| {
        is_regional_minor_faction(&s.faction) && ws2.grid.province_at(s.x, s.y) == cur_prov
    }) {
        if s.kind == SiteKind::BanditFortress {
            assert!(
                !intel2.known_factions.contains(&s.faction)
                    && !is_faction_site_known_on_atlas(s, ws2, intel2, &empty_q, ""),
                "bandit stronghold must remain hidden after reading town signpost: {}",
                s.name
            );
        } else {
            assert!(
                is_faction_site_known_on_atlas(s, ws2, intel2, &empty_q, ""),
                "lawful regional minor site in charted province should reveal: {}",
                s.name
            );
        }
    }
}

#[test]
fn compact_low_density_minor_factions_custom_sect_4t_and_legacy_backfill() {
    use sim_core::SaveGame;
    use sim_core::content::Element;
    use sim_core::world_history::{CustomSectFatePolicy, CustomSectSpec, CustomSectTradition};
    use sim_core::worldgen::WorldGenDensity;

    // 1. Even Compact + 60% density MUST auto-generate >= 8 minor factions.
    let mut sim_cmp = Simulation::new(
        content(),
        WorldConfig {
            seed: 2681,
            continent_size: ContinentSize::Compact,
            density: WorldGenDensity { settlement_pct: 60, liveliness_pct: 60, realms_pct: 60 },
            ..Default::default()
        },
    )
    .unwrap();
    let cmp_minors = sim_cmp
        .world_state()
        .factions
        .keys()
        .filter(|fid| is_regional_minor_faction(fid))
        .count();
    assert!(cmp_minors >= 8, "Compact 60% density must still guarantee >= 8 minor factions, got {cmp_minors}");

    // 2. ProtectedAnchor Custom Sects founded at Yr 0, Yr 100, and Yr 250 ALL mature to 4 tiles on Continental.
    let mut sim_cs = Simulation::new(
        content(),
        WorldConfig {
            seed: 2682,
            continent_size: ContinentSize::Continental,
            history_years: 400,
            custom_sects: vec![
                CustomSectSpec {
                    name: "Jade Cloud Zero".to_string(),
                    tradition: CustomSectTradition::Orthodox,
                    element: Element::Metal,
                    emergence_year: 0,
                    fate_policy: CustomSectFatePolicy::ProtectedAnchor,
                },
                CustomSectSpec {
                    name: "Crimson Bell Hundred".to_string(),
                    tradition: CustomSectTradition::Demonic,
                    element: Element::Fire,
                    emergence_year: 100,
                    fate_policy: CustomSectFatePolicy::ProtectedAnchor,
                },
                CustomSectSpec {
                    name: "Golden Lotus TwoFifty".to_string(),
                    tradition: CustomSectTradition::Monastic,
                    element: Element::Earth,
                    emergence_year: 250,
                    fate_policy: CustomSectFatePolicy::ProtectedAnchor,
                },
            ],
            ..Default::default()
        },
    )
    .unwrap();
    sim_cs.advance_until_input();
    for cname in ["Jade Cloud Zero", "Crimson Bell Hundred", "Golden Lotus TwoFifty"] {
        let site = sim_cs
            .world_state()
            .sites
            .iter()
            .find(|s| s.name == cname)
            .unwrap_or_else(|| panic!("missing custom sect site {cname}"));
        assert_eq!(site.tile_span(), 4, "ProtectedAnchor custom sect {cname} must reach 4 tiles, got {}", site.tile_span());
    }

    // 3. Legacy save backfill injects minor factions if a loaded save had none.
    let mut save = SaveGame::from_json(&sim_cmp.save().to_json()).unwrap();
    save.world_state.sites.retain(|s| !is_regional_minor_faction(&s.faction));
    save.world_state.factions.retain(|k, _| !is_regional_minor_faction(k));
    assert_eq!(save.world_state.factions.keys().filter(|k| is_regional_minor_faction(k)).count(), 0);
    let restored = Simulation::load(content(), &save).unwrap();
    let backfilled = restored
        .world_state()
        .factions
        .keys()
        .filter(|k| is_regional_minor_faction(k))
        .count();
    assert!(backfilled >= 8, "legacy save load must backfill >= 8 minor factions, got {backfilled}");
}

#[test]
fn natural_geodesic_borders_hug_water_mountains_and_scale_with_power() {
    let mut grid = OverworldGrid { rows: vec![".".repeat(40); 24] };
    // Horizontal mountain ridge along y = 7 blocking northern sprawl.
    for x in 0..40 {
        grid.set(x, 7, OverworldTerrain::HighPeaks);
    }
    // Deep ocean east of x = 26.
    for y in 0..24 {
        for x in 26..40 {
            grid.set(x, y, OverworldTerrain::DeepWater);
        }
    }
    // Fast Post Road west from (18, 12).
    for x in 2..=18 {
        grid.set(x, 12, OverworldTerrain::Road);
    }

    let weak_site = OverworldSite {
        id: 1,
        name: "Test Sect".to_string(),
        kind: SiteKind::Sect,
        faction: "minor_test".to_string(),
        biome_id: "azure_cloud_sect".to_string(),
        realm_biome: None,
        x: 18,
        y: 12,
        danger: 2,
        prosperity: 60,
        cleared: false,
        active_event: None,
        snapshot: None,
        discovered: true,
        procedural_tag: None,
        gate_rung_cleared: 0,
        footprint: Vec::new(),
    };
    let weak_budget = site_influence_budget(&weak_site, 35, true);
    let strong_budget = site_influence_budget(&weak_site, 120, false);
    assert!(strong_budget > weak_budget, "stronger factions must project larger budgets");

    let g_weak = compute_natural_territory_grid(
        &grid,
        &[TerritorySource { x: 18, y: 12, footprint: Vec::new(), budget: weak_budget, fac_idx: 0 }],
        77,
    );
    let g_strong = compute_natural_territory_grid(
        &grid,
        &[TerritorySource { x: 18, y: 12, footprint: Vec::new(), budget: strong_budget, fac_idx: 0 }],
        77,
    );
    let weak_count = g_weak.iter().filter(|o| o.is_some()).count();
    let strong_count = g_strong.iter().filter(|o| o.is_some()).count();
    assert!(strong_count > weak_count, "higher faction power must expand claimed tiles");

    // Must never bleed circles far into deep ocean.
    assert!(
        g_strong[(12 * 40 + 32) as usize].is_none(),
        "borders must stop at coastline instead of drawing circles across deep ocean"
    );
    // Must reach farther along the western Post Road than northward past the HighPeaks ridge.
    let west_road_claimed = (2..18).filter(|&x| g_strong[(12 * 40 + x) as usize].is_some()).count();
    let north_past_ridge = (0..7).filter(|&y| g_strong[(y * 40 + 18) as usize].is_some()).count();
    assert!(
        west_road_claimed > north_past_ridge,
        "influence must follow roads ({west_road_claimed}) far faster than crossing mountain ridges ({north_past_ridge})"
    );
}

#[test]
fn midrun_player_founded_sect_and_outpost_appear_on_atlas_and_replay_cleanly() {
    let mut sim = Simulation::new(
        content(),
        WorldConfig { seed: 2609, continent_size: ContinentSize::Compact, ..Default::default() },
    )
    .unwrap();
    sim.advance_until_input();
    let player = sim.player().unwrap();
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "foundation_establishment".into();
    sim.world_mut().get_mut::<Wallet>(player).unwrap().receive_copper_value(300);
    let (ox, oy) = sim.world_state().player_overworld_pos();
    sim.world_mut().resource_mut::<sim_core::world_sim::WorldState>().deeded_cells.insert((ox, oy));

    let msg = sim.found_sect_midrun(Some("Jade Horizon Sect".to_string())).unwrap();
    assert!(msg.contains("Jade Horizon Sect"));
    assert!(sim.world_state().factions.contains_key("player_sect"));
    assert!(
        sim.world_state()
            .sites
            .iter()
            .any(|s| s.faction == "player_sect" && s.kind == SiteKind::Sect),
        "player-founded sect must stamp an Overworld Sect HQ on the Atlas"
    );
    let pwr_before = sim.effective_faction_power("player_sect");
    let ws = sim.world_state();
    let (w, h) = ws.ow_dims();
    let spot = (3..w - 3)
        .flat_map(|x| (3..h - 3).map(move |y| (x, y)))
        .find(|&(x, y)| {
            ws.grid.get(x, y).walkable_on_foot()
                && (x - ox).abs().max((y - oy).abs()) <= 18
                && ws.sites.iter().all(|s| (s.x - x).abs().max((s.y - y).abs()) >= 5)
        })
        .expect("should find valid branch outpost cell");

    let out_msg = sim.establish_sect_outpost(spot.0, spot.1).unwrap();
    assert!(out_msg.contains("Branch #1"), "{out_msg}");
    assert_eq!(sim.effective_faction_power("player_sect"), pwr_before + 8);
    assert_eq!(
        sim.world_state()
            .sites
            .iter()
            .filter(|s| s.faction == "player_sect")
            .count(),
        2
    );
}

#[test]
fn background_war_conquest_respects_mountain_gate_array_shield() {
    let mut sim = Simulation::new(
        content(),
        WorldConfig { seed: 2615, continent_size: ContinentSize::Compact, ..Default::default() },
    )
    .unwrap();
    sim.advance_until_input();
    let ws = sim.world_mut().resource_mut::<sim_core::world_sim::WorldState>();
    let mut ws_owned = ws.clone();
    // Ensure a crisp attacker + defender HQ + frontier village within 42 tiles.
    let ax = ws_owned.sites[0].x;
    let ay = ws_owned.sites[0].y;
    ws_owned.factions.insert(
        "test_att".to_string(),
        sim_core::world_sim::FactionState {
            id: "test_att".to_string(),
            name: "Iron Banner".to_string(),
            goal: sim_core::content::FactionGoal::Dominate,
            power: 90,
            wealth: 90,
            grudges: Default::default(),
            wars: Default::default(),
        },
    );
    ws_owned.factions.insert(
        "test_def".to_string(),
        sim_core::world_sim::FactionState {
            id: "test_def".to_string(),
            name: "Jade Peak".to_string(),
            goal: sim_core::content::FactionGoal::RighteousOrder,
            power: 70,
            wealth: 70,
            grudges: Default::default(),
            wars: Default::default(),
        },
    );
    let base_id = ws_owned.sites.len() as u16;
    ws_owned.sites.push(OverworldSite {
        id: base_id,
        name: "Iron Camp".to_string(),
        kind: SiteKind::Sect,
        faction: "test_att".to_string(),
        biome_id: "azure_cloud_sect".to_string(),
        realm_biome: None,
        x: ax,
        y: ay,
        danger: 2,
        prosperity: 60,
        cleared: false,
        active_event: None,
        snapshot: None,
        discovered: true,
        procedural_tag: None,
        gate_rung_cleared: 0,
        footprint: Vec::new(),
    });
    ws_owned.sites.push(OverworldSite {
        id: base_id + 1,
        name: "Jade Main Gate".to_string(),
        kind: SiteKind::Sect,
        faction: "test_def".to_string(),
        biome_id: "azure_cloud_sect".to_string(),
        realm_biome: None,
        x: (ax + 4).min(76),
        y: ay,
        danger: 2,
        prosperity: 75,
        cleared: false,
        active_event: None,
        snapshot: None,
        discovered: true,
        procedural_tag: None,
        gate_rung_cleared: 0,
        footprint: Vec::new(),
    });
    // Also give defender a Great Power HQ only (1 site -> primary HQ).
    // +20 lead must NOT breach a Great Power HQ (needs +55).
    assert!(try_war_capture_site(&mut ws_owned, "test_att", "test_def", 90, 70, 5).is_none());
    assert_eq!(ws_owned.sites[(base_id + 1) as usize].faction, "test_def");

    // Adding a frontier town allows capture at +20 lead BEFORE touching the HQ.
    ws_owned.sites.push(OverworldSite {
        id: base_id + 2,
        name: "Jade Frontier Hamlet".to_string(),
        kind: SiteKind::Village,
        faction: "test_def".to_string(),
        biome_id: "river_village".to_string(),
        realm_biome: None,
        x: (ax + 6).min(76),
        y: ay,
        danger: 1,
        prosperity: 40,
        cleared: false,
        active_event: None,
        snapshot: None,
        discovered: true,
        procedural_tag: None,
        gate_rung_cleared: 0,
        footprint: Vec::new(),
    });
    let cap_front = try_war_capture_site(&mut ws_owned, "test_att", "test_def", 90, 70, 6);
    assert!(cap_front.is_some());
    assert_eq!(ws_owned.sites[(base_id + 2) as usize].faction, "test_att");
    assert_eq!(ws_owned.sites[(base_id + 1) as usize].faction, "test_def");

    // Overwhelming +60 lead CAN breach the Great Power Mountain-Gate Arrays!
    let cap_hq = try_war_capture_site(&mut ws_owned, "test_att", "test_def", 130, 70, 7);
    assert!(cap_hq.is_some());
    assert_eq!(ws_owned.sites[(base_id + 1) as usize].faction, "test_att");
}

#[test]
fn minor_faction_roads_extend_across_borders_and_roads_boost_speed_and_pathing() {
    use sim_core::GridPos;
    use sim_core::grid::TileMap;
    use std::collections::VecDeque;

    // 1. Road ticks must be briskly faster than Plains (55 < 120).
    assert_eq!(OverworldTerrain::Road.move_ticks(), 55);
    assert!(OverworldTerrain::Road.move_ticks() < OverworldTerrain::Plains.move_ticks());

    // 2. Lawful regional minor HQs must be stitched into a continental road network extending past radius 12.
    let mut sim = Simulation::new(
        content(),
        WorldConfig {
            seed: 2690,
            continent_size: ContinentSize::Continental,
            ..Default::default()
        },
    )
    .unwrap();
    sim.advance_until_input();
    let ws = sim.world_state();
    let w = ws.grid.width();
    let h = ws.grid.height();
    let lawful_hqs: Vec<(i32, i32, String)> = ws
        .sites
        .iter()
        .filter(|s| {
            s.procedural_tag.as_deref() == Some("regional_minor_hq")
                && s.kind != SiteKind::BanditFortress
        })
        .map(|s| (s.x, s.y, s.name.clone()))
        .collect();
    assert!(!lawful_hqs.is_empty(), "expected lawful regional minor HQs");

    let mut connected_hq: Option<(i32, i32)> = None;
    let mut connected_past_12 = 0usize;
    let hq_max_dist = |grid: &OverworldGrid, hx: i32, hy: i32| -> i32 {
        let mut q = VecDeque::new();
        let mut seen = BTreeSet::new();
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (sx, sy) = (hx + dx, hy + dy);
                if sx >= 0
                    && sy >= 0
                    && sx < w
                    && sy < h
                    && grid.get(sx, sy) == OverworldTerrain::Road
                    && seen.insert((sx, sy))
                {
                    q.push_back((sx, sy));
                }
            }
        }
        let mut max_dist = 0i32;
        while let Some((cx, cy)) = q.pop_front() {
            let d = (cx - hx).abs().max((cy - hy).abs());
            if d > max_dist {
                max_dist = d;
                if max_dist > 12 {
                    break;
                }
            }
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (nx, ny) = (cx + dx, cy + dy);
                if nx >= 0
                    && ny >= 0
                    && nx < w
                    && ny < h
                    && grid.get(nx, ny) == OverworldTerrain::Road
                    && seen.insert((nx, ny))
                {
                    q.push_back((nx, ny));
                }
            }
        }
        max_dist
    };
    for (hx, hy, _name) in &lawful_hqs {
        if hq_max_dist(&ws.grid, *hx, *hy) > 12 {
            if connected_hq.is_none() {
                connected_hq = Some((*hx, *hy));
            }
            connected_past_12 += 1;
        }
    }
    assert!(
        connected_past_12 >= lawful_hqs.len() / 2,
        "expected most lawful minor HQs connected past radius 12 via roads, got {connected_past_12}/{}",
        lawful_hqs.len()
    );

    // 2b. save -> load must be 100% grid- and state_hash-idempotent on a newly generated world.
    let mut saved = sim.save();
    let mut loaded = Simulation::load(content(), &saved).expect("load saved world");
    assert_eq!(
        sim.world_state().grid,
        loaded.world_state().grid,
        "save -> load must leave already-stitched overworld roads unchanged"
    );
    assert_eq!(
        sim.state_hash(),
        loaded.state_hash(),
        "save -> load must preserve exact state_hash on newly generated worlds"
    );

    // 2c. Simulating a legacy pre-fix save (missing minor_roads_stitched and roads around a minor
    //     HQ cut off past radius 6) must automatically re-stitch across borders on Simulation::load.
    let (thx, thy) = connected_hq.expect("expected at least one connected minor HQ");
    saved.world_state.minor_roads_stitched = false;
    let grid_mut = &mut saved.world_state.grid;
    for y in (thy - 18).max(0)..=(thy + 18).min(h - 1) {
        for x in (thx - 18).max(0)..=(thx + 18).min(w - 1) {
            let d = (x - thx).abs().max((y - thy).abs());
            if d > 6 && grid_mut.get(x, y) == OverworldTerrain::Road {
                grid_mut.set(x, y, OverworldTerrain::Plains);
            }
        }
    }
    assert!(
        hq_max_dist(&saved.world_state.grid, thx, thy) <= 6,
        "test setup should have severed roads outside radius 6"
    );
    let upgraded = Simulation::load(content(), &saved).expect("load legacy-severed save");
    assert!(
        upgraded.world_state().minor_roads_stitched,
        "upgraded legacy save should mark minor_roads_stitched = true"
    );
    assert!(
        hq_max_dist(&upgraded.world_state().grid, thx, thy) > 12,
        "loading an existing save with severed minor-HQ roads must re-stitch them past radius 12"
    );

    // 3. find_road_preferred_path must detour onto Road instead of plowing straight through Hills.
    let rows = vec!["n".repeat(16); 7];
    let mut grid = OverworldGrid { rows };
    for x in 1..=14 {
        grid.set(x, 1, OverworldTerrain::Road);
    }
    grid.set(1, 2, OverworldTerrain::Road);
    grid.set(1, 3, OverworldTerrain::Road);
    grid.set(14, 2, OverworldTerrain::Road);
    grid.set(14, 3, OverworldTerrain::Road);
    let tile_map = TileMap::new(16, 7, sim_core::Tile::Floor);
    let path = grid
        .find_road_preferred_path(GridPos::new(1, 3), GridPos::new(14, 3), &tile_map, |_| false)
        .expect("road-preferred path should exist");
    assert!(
        path.iter().any(|p| p.y == 1 && grid.get(p.x, p.y) == OverworldTerrain::Road),
        "expected A* path to detour onto the y=1 Road rather than straight across Hills: {path:?}"
    );
}
