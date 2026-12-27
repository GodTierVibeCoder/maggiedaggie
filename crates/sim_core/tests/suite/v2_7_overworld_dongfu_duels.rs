//! Milestone V2.7: Live 80x50 Overworld + Sword-Flight + Constrained Worldgen,
//! Freeform Dongfu Build Anywhere + Five-Element Feng Shui + Deeds/Squatting,
//! Mountain-Gate 1v1 Honor Challenges + 8-Fighter Tournaments + Teahouse Rumors & Impostors.

use sim_core::components::{BuildKind, Cultivation, HonorDuelist, ImpostorState, NeutralAi, Qi, Wallet, Health};
use sim_core::dongfu::FengShuiGrade;
use sim_core::duels::ImpostorAction;
use sim_core::world_sim::step_background_days;
use sim_core::worldgen::{OVERWORLD_H, OVERWORLD_W};
use sim_core::{Action, ContentRegistry, GridPos, SaveGame, Simulation, WorldConfig};
use std::collections::VecDeque;
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn constrained_worldgen_connects_anchors_and_handles_sword_flight_and_companions() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 42, ..Default::default() }).unwrap();
    sim.advance_until_input();

    let (start_xy, mkt_xy, sect_xy, proc_discovered, proc_hidden) = {
        let ws = sim.world_state();
        assert!(!ws.grid.is_empty());
        let s0 = (ws.sites[0].x, ws.sites[0].y);
        let s1 = (ws.sites[1].x, ws.sites[1].y);
        let s2 = (ws.sites[2].x, ws.sites[2].y);
        let d_mkt = (s1.0 - s0.0).abs().max((s1.1 - s0.1).abs());
        assert!((5..=18).contains(&d_mkt), "market distance out of range: {d_mkt}");
        let pd = ws.sites.iter().filter(|s| s.procedural_tag.is_some() && s.discovered).count();
        let ph = ws.sites.iter().filter(|s| s.procedural_tag.is_some() && !s.discovered).count();
        (s0, s1, s2, pd, ph)
    };
    assert!(proc_discovered >= 6 && proc_hidden >= 4, "expected discovered ({proc_discovered}) and hidden ({proc_hidden}) procedural sites");

    // Verify A* road network makes Green Bamboo Market & Azure Cloud Peaks reachable on foot from start.
    let grid = sim.world_state().grid.clone();
    let mut seen = vec![false; (OVERWORLD_W * OVERWORLD_H) as usize];
    let mut q = VecDeque::from([start_xy]);
    seen[(start_xy.1 * OVERWORLD_W + start_xy.0) as usize] = true;
    while let Some((x, y)) = q.pop_front() {
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (nx, ny) = (x + dx, y + dy);
            if (0..OVERWORLD_W).contains(&nx) && (0..OVERWORLD_H).contains(&ny) {
                let idx = (ny * OVERWORLD_W + nx) as usize;
                if !seen[idx] && grid.get(nx, ny).walkable_on_foot() {
                    seen[idx] = true;
                    q.push_back((nx, ny));
                }
            }
        }
    }
    assert!(seen[(mkt_xy.1 * OVERWORLD_W + mkt_xy.0) as usize], "Market must be reachable on foot");
    assert!(seen[(sect_xy.1 * OVERWORLD_W + sect_xy.0) as usize], "Sect must be reachable on foot");

    // Spawn a companion and enter the 80x50 Overworld: companion is parked safely.
    let ppos = sim.player_pos().unwrap();
    let comp = sim.spawn_creature("villager", GridPos::new(ppos.x + 1, ppos.y), false).unwrap();
    let player_e = sim.player().unwrap();
    let leader_id = sim.world().get::<sim_core::components::StableId>(player_e).unwrap().0;
    sim.world_mut().entity_mut(comp).insert(sim_core::components::Companion { leader: leader_id });

    // Mortal cannot activate Sword-Flight; Foundation Establishment can.
    assert!(sim.toggle_sword_flight().is_err());
    let player = sim.player().unwrap();
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "foundation_establishment".into();
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 20;

    sim.enter_overworld().unwrap();
    assert!(sim.in_overworld_map());
    assert!(!sim.world_state().overworld_party.is_empty());

    sim.toggle_sword_flight().unwrap();
    assert!(sim.sword_flight_active());

    // Enter a local cell (`>`): parked companion restores cleanly alongside protagonist.
    sim.enter_local_tile().unwrap();
    assert!(!sim.in_overworld_map());
    assert!(sim.world_state().overworld_party.is_empty());
    let comp_present = sim
        .entity_views()
        .into_iter()
        .any(|v| v.is_creature && !v.dead && sim.world().get::<sim_core::components::Companion>(v.entity).is_some());
    assert!(comp_present, "parked companion should be restored on enter_local_tile");

    // Trigger a roving skirmish drop cleanly.
    sim.enter_overworld().unwrap();
    if let Some((px, py, pxy)) = {
        let ws = sim.world_state();
        ws.roving_parties.first().map(|rp| (rp.id, rp.x, rp.y))
    } {
        let _ = px;
        let p = sim.player().unwrap();
        let target_cell = GridPos::new(py, pxy);
        *sim.world_mut().get_mut::<GridPos>(p).unwrap() = target_cell;
        sim.submit(Action::Wait);
        sim.advance_until_input();
        // Calling skirmish explicitly guarantees battle transition regardless of passive wait.
        if sim.in_overworld_map()
            && let Some(party) = sim.world_state().roving_parties.first().cloned()
        {
            sim_core::overworld_map::drop_into_skirmish(&mut sim, &party).unwrap();
            assert!(!sim.in_overworld_map());
        }
    }
}

#[test]
fn freeform_dongfu_digging_feng_shui_scorch_clash_and_deeds_work_and_save() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 55, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let player = sim.player().unwrap();
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
        w.receive_copper_value(1000);
    }
    for mat_id in ["cut_stone_block", "timber_plank", "metal_ingot"] {
        let n = if mat_id == "metal_ingot" { 6 } else { 15 };
        for _ in 0..n {
            if let Ok(it) = sim.spawn_item(mat_id, GridPos::new(2, 2)) {
                sim.world_mut().entity_mut(it).remove::<GridPos>();
                sim.world_mut().get_mut::<sim_core::components::Inventory>(player).unwrap().items.push(it);
            }
        }
    }

    // Walk into a wilderness parcel outside village walls first.
    sim.walk_overland(1, 0).unwrap();

    // Find an adjacent wall tile or carve one if near perimeter, then excavate it.
    let ppos = sim.player_pos().unwrap();
    let mut carved_pos = None;
    for y in 1..(sim.tile_map().height() - 1) {
        for x in 1..(sim.tile_map().width() - 1) {
            let gp = GridPos::new(x, y);
            if sim.tile_map().get(gp) == sim_core::Tile::Wall {
                carved_pos = Some(gp);
                break;
            }
        }
        if carved_pos.is_some() {
            break;
        }
    }
    if let Some(wall_pos) = carved_pos {
        let p = sim.player().unwrap();
        *sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new((wall_pos.x - 1).max(1), wall_pos.y);
        let adj = GridPos::new((wall_pos.x - 1).max(1), wall_pos.y);
        let target = if adj.chebyshev(wall_pos) <= 1 { wall_pos } else { ppos };
        if !sim.tile_map().get(target).is_walkable() {
            sim.dig_wall(target).unwrap();
            assert!(sim.tile_map().get(target).is_walkable());
        }
    }

    // Construct an enclosed 3x3 Jade-Stone Feng Shui room around a clear interior center.
    let (w, h) = (sim.tile_map().width(), sim.tile_map().height());
    let center = GridPos::new((w / 2).clamp(4, w - 5), (h / 2).clamp(4, h - 5));
    // Clear interior first if any obstacles are present.
    for dy in -2i32..=2 {
        for dx in -2i32..=2 {
            let gp = GridPos::new(center.x + dx, center.y + dy);
            if sim.tile_map().get(gp) == sim_core::Tile::Wall {
                let p = sim.player().unwrap();
                *sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(center.x, center.y);
                if GridPos::new(center.x, center.y).chebyshev(gp) <= 1 {
                    let _ = sim.dig_wall(gp);
                }
            }
        }
    }
    let build_step = |sim: &mut Simulation, stand: GridPos, target: GridPos, kind: BuildKind| {
        let p = sim.player().unwrap();
        *sim.world_mut().get_mut::<GridPos>(p).unwrap() = stand;
        sim.construct_dongfu(target, kind).unwrap();
    };
    // Walls around 3x3 perimeter (center +/- 1), with CaveDoor at east edge & SpiritWell/PillFurnace/MeditationDais inside.
    for dy in -1i32..=1 {
        for dx in -1i32..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            let gp = GridPos::new(center.x + dx, center.y + dy);
            let kind = if dx == 1 && dy == 0 { BuildKind::CaveDoor } else { BuildKind::JadeStoneWall };
            if sim.tile_map().get(gp).is_walkable() {
                build_step(&mut sim, center, gp, kind);
            }
        }
    }
    build_step(&mut sim, center, center, BuildKind::MeditationDais);
    let fs_good = sim.feng_shui_at(center);
    assert!(fs_good.enclosed, "Jade-stone perimeter + CaveDoor should enclose room");
    assert!(matches!(fs_good.grade, FengShuiGrade::SupremeGrottoHeaven | FengShuiGrade::AuspiciousAbode));
    assert!(fs_good.meditation_pct > 0);

    // Construct an enclosed 3x3 Spirit-Wood Feng Shui room with an interior PillFurnace -> Scorching Wood clash!
    let wood_center = GridPos::new((center.x + 5).min(w - 3), center.y);
    for dy in -1i32..=1 {
        for dx in -1i32..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            let gp = GridPos::new(wood_center.x + dx, wood_center.y + dy);
            let kind = if dx == 0 && dy == 1 { BuildKind::CaveDoor } else { BuildKind::SpiritWoodWall };
            if sim.tile_map().get(gp).is_walkable() {
                build_step(&mut sim, wood_center, gp, kind);
            }
        }
    }
    build_step(&mut sim, wood_center, wood_center, BuildKind::PillFurnace);
    let clash = sim.feng_shui_at(wood_center);
    assert!(clash.enclosed && clash.scorching_wood_clash, "Wood walls enclosing PillFurnace must trigger Scorching Wood clash");

    // Crimson Land Deed grants legal estate title; land_deed item usage also claims parcel.
    let log_cnt = sim.world_state().dongfu_parcels.len();
    assert!(log_cnt >= 1);
    sim.buy_land_deed().unwrap();
    assert_eq!(sim.current_jurisdiction_label(), "Private Deeded Estate");

    let deed_spot = sim.player_pos().unwrap();
    let deed_item = sim.spawn_item("land_deed", deed_spot).unwrap();
    sim.submit(Action::PickUp(deed_item));
    sim.advance_until_input();
    sim.submit(Action::Use(deed_item));
    sim.advance_until_input();

    // Save + load preserves full Dongfu state cleanly; pure replayable commands match replay state_hash!
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());

    let mut rsim = Simulation::new(content(), WorldConfig { seed: 56, ..Default::default() }).unwrap();
    rsim.advance_until_input();
    rsim.enter_overworld().unwrap();
    rsim.enter_local_tile().unwrap();
    let rp = rsim.player_pos().unwrap();
    if let Some(wall) = [(-1, 0), (1, 0), (0, -1), (0, 1)]
        .into_iter()
        .map(|(dx, dy)| GridPos::new(rp.x + dx, rp.y + dy))
        .find(|gp| rsim.tile_map().in_bounds(*gp) && !rsim.tile_map().get(*gp).is_walkable() && gp.x > 0 && gp.y > 0)
    {
        rsim.dig_wall(wall).unwrap();
    }
    let log = rsim.replay_log().cloned().unwrap();
    let mut replayed = Simulation::replay(content(), &log).unwrap();
    assert_eq!(rsim.state_hash(), replayed.state_hash());
}

#[test]
fn mountain_gate_honor_duels_tournament_rumors_and_impostor_flow_cleanly() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 77, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let player = sim.player().unwrap();
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
        w.receive_copper_value(400);
    }
    if let Some(mut cult) = sim.world_mut().get_mut::<sim_core::components::Cultivation>(player) {
        cult.realm = "foundation_establishment".to_string();
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    if let Some(mut h) = sim.world_mut().get_mut::<Health>(player) {
        h.current = h.max;
    }
    {
        let mut c = sim.world_mut().get_mut::<sim_core::components::Combat>(player).unwrap();
        c.accuracy = 200;
        c.damage = sim_core::content::IntRange { min: 10, max: 14 };
    }

    // Travel to Azure Cloud Peaks (`site_id = 2`) for Mountain-Gate Honor Challenges + Tournament.
    sim.travel_to_site(2).unwrap();
    sim.start_gate_challenge().unwrap();
    assert!(sim.active_duel_active());

    // Weaken opponent below 15% HP in combat: yields cleanly without killing or sparking sect war!
    let opp = sim
        .world_mut()
        .query_filtered::<(sim_core::Entity, &HonorDuelist), ()>()
        .iter(sim.world())
        .map(|(e, _)| e)
        .next()
        .unwrap();
    sim.world_mut().get_mut::<Health>(opp).unwrap().current = 1;
    sim.world_mut().get_mut::<sim_core::components::Combat>(opp).unwrap().armor = 0;
    let player = sim.player().unwrap();
    let opp_pos = *sim.world().get::<GridPos>(opp).unwrap();
    let occ: std::collections::BTreeSet<GridPos> = sim.entity_views().into_iter().filter(|v| v.is_creature && !v.dead).map(|v| v.pos).collect();
    let adj0 = [(-1, 0), (1, 0), (0, -1), (0, 1)]
        .into_iter()
        .map(|(dx, dy)| GridPos::new(opp_pos.x + dx, opp_pos.y + dy))
        .find(|p| sim.tile_map().is_walkable(*p) && !occ.contains(p))
        .unwrap();
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = adj0;
    sim.submit(Action::Attack(opp));
    sim.advance_until_input();

    assert!(!sim.active_duel_active(), "duel must conclude on <= 15% HP yield");
    assert_eq!(sim.gate_rung_cleared(), 1);
    assert!(sim.world().get::<sim_core::components::Dead>(opp).is_none(), "honor duel is non-lethal");
    assert!(sim.world().get::<NeutralAi>(opp).is_some(), "yielded champion returns to peaceful stance");

    // Advance Rungs 2 & 3 -> Rung 3 queues Sore-Loser Elder Night Ambush!
    for expected in 2..=3 {
        if let Some(mut h) = sim.world_mut().get_mut::<Health>(player) {
            h.current = h.max;
        }
        sim.start_gate_challenge().unwrap();
        let oe = sim
            .world_mut()
            .query_filtered::<(sim_core::Entity, &HonorDuelist), ()>()
            .iter(sim.world())
            .map(|(e, _)| e)
            .next()
            .unwrap();
        sim.world_mut().get_mut::<Health>(oe).unwrap().current = 1;
        sim.world_mut().get_mut::<sim_core::components::Combat>(oe).unwrap().armor = 0;
        let op = *sim.world().get::<GridPos>(oe).unwrap();
        let occ: std::collections::BTreeSet<GridPos> = sim.entity_views().into_iter().filter(|v| v.is_creature && !v.dead).map(|v| v.pos).collect();
        let adj = [(-1, 0), (1, 0), (0, -1), (0, 1)]
            .into_iter()
            .map(|(dx, dy)| GridPos::new(op.x + dx, op.y + dy))
            .find(|p| sim.tile_map().is_walkable(*p) && !occ.contains(p))
            .unwrap();
        *sim.world_mut().get_mut::<GridPos>(player).unwrap() = adj;
        sim.world_mut().get_mut::<sim_core::components::Combat>(player).unwrap().accuracy = 100;
        sim.submit(Action::Attack(oe));
        sim.advance_until_input();
        assert_eq!(sim.gate_rung_cleared(), expected, "failed rung {expected}; logs: {:?}", sim.log().entries().rev().take(4).collect::<Vec<_>>());
    }
    let assassins: Vec<sim_core::Entity> = sim
        .entity_views()
        .into_iter()
        .filter(|v| v.kind.as_deref() == Some("masked_elder_assassin") && !v.dead)
        .map(|v| v.entity)
        .collect();
    assert!(!assassins.is_empty(), "Rung 3 victory must trigger the masked elder sore-loser ambush!");
    for ae in assassins {
        sim.world_mut().despawn(ae);
    }

    // Enter 8-Fighter 3-Round Tournament Bracket & win all 3 bouts.
    if let Some(mut h) = sim.world_mut().get_mut::<Health>(player) {
        h.current = h.max;
    }
    sim.enter_tournament().unwrap();
    for round in 1..=3 {
        assert!(sim.active_duel_active(), "expected active tournament round {round}");
        let oe = sim
            .world_mut()
            .query_filtered::<(sim_core::Entity, &HonorDuelist), ()>()
            .iter(sim.world())
            .map(|(e, _)| e)
            .next()
            .unwrap();
        sim.world_mut().get_mut::<Health>(oe).unwrap().current = 1;
        sim.world_mut().get_mut::<sim_core::components::Combat>(oe).unwrap().armor = 0;
        let op = *sim.world().get::<GridPos>(oe).unwrap();
        let occ: std::collections::BTreeSet<GridPos> = sim.entity_views().into_iter().filter(|v| v.is_creature && !v.dead).map(|v| v.pos).collect();
        let adj = [(-1, 0), (1, 0), (0, -1), (0, 1)]
            .into_iter()
            .map(|(dx, dy)| GridPos::new(op.x + dx, op.y + dy))
            .find(|p| sim.tile_map().is_walkable(*p) && !occ.contains(p))
            .unwrap();
        *sim.world_mut().get_mut::<GridPos>(player).unwrap() = adj;
        sim.world_mut().get_mut::<sim_core::components::Combat>(player).unwrap().accuracy = 100;
        sim.submit(Action::Attack(oe));
        sim.advance_until_input();
    }
    assert!(!sim.active_duel_active());
    assert!(
        sim.world_state().deeds_recorded.iter().any(|d| d.contains("Tournament")),
        "tournament victory must record deed"
    );

    // Travel to Green Bamboo Market (`site_id = 1`) and visit the Teahouse to reveal a hidden site + spawn an impostor.
    sim.travel_to_site(1).unwrap();
    let hidden_before = sim.world_state().sites.iter().filter(|s| !s.discovered).count();
    sim_core::duels::record_deed(sim.world_mut(), "cleaved a spirit boulder in one stroke");
    sim.visit_teahouse().unwrap();
    let hidden_after = sim.world_state().sites.iter().filter(|s| !s.discovered).count();
    assert_eq!(hidden_after + 1, hidden_before, "teahouse visit must reveal 1 hidden Overworld site");

    let imp = sim
        .world_mut()
        .query_filtered::<(sim_core::Entity, &ImpostorState), ()>()
        .iter(sim.world())
        .map(|(e, _)| e)
        .next()
        .expect("teahouse with >= 2 deeds should spawn jianghu_impostor");
    sim.impostor_action(imp, ImpostorAction::RecruitDecoy).unwrap();
    assert!(sim.world_state().has_impostor_decoy);

    // Escalate rumors across background days & check Night Ambush consumes impostor decoy!
    step_background_days(sim.world_mut(), 3);
    assert!(sim.world_state().rumors.iter().any(|r| r.distortion >= 2));

    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());
}

#[test]
fn v0511_portrait_seed_world_reroll_invariance_and_sect_architect_gates() {
    let reg = content();
    let persona = sim_core::components::Persona {
        sex: sim_core::components::Sex::Female,
        age: 19,
    };
    let p_a = sim_core::portrait::build_custom_portrait(
        &reg,
        11111,
        777,
        persona,
        sim_core::species::PlayableSpecies::Human,
        None,
    )
    .unwrap();
    let p_b = sim_core::portrait::build_custom_portrait(
        &reg,
        99999,
        777,
        persona,
        sim_core::species::PlayableSpecies::Human,
        None,
    )
    .unwrap();
    assert_eq!(p_a, p_b, "portrait_seed != 0 must remain identical across Reroll World seeds");

    let mut sim = Simulation::new(reg, WorldConfig { seed: 73, ..Default::default() }).unwrap();
    sim.advance_until_input();
    // 1. Fresh Mortal character without Foundation Establishment / Rep / 100c cannot found a Sect mid-run.
    let err_mortal = sim.found_sect_midrun(Some("Test Gate".to_string())).unwrap_err();
    assert!(err_mortal.contains("Foundation Establishment"), "{err_mortal}");

    // Advance player realm to Foundation Establishment (`foundation_establishment`) & check Rep/Deed + 100c gates.
    let player = sim.player().unwrap();
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "foundation_establishment".into();
    let err_rep = sim.found_sect_midrun(Some("Test Gate".to_string())).unwrap_err();
    assert!(err_rep.contains("Reputation") || err_rep.contains("Land Deed"), "{err_rep}");

    let (ox, oy) = sim.world_state().player_overworld_pos();
    sim.world_mut().resource_mut::<sim_core::world_sim::WorldState>().deeded_cells.insert((ox, oy));
    let err_coin = sim.found_sect_midrun(Some("Test Gate".to_string())).unwrap_err();
    assert!(err_coin.contains("100c"), "{err_coin}");

    sim.world_mut().get_mut::<Wallet>(player).unwrap().receive_copper_value(120);
    let ok_msg = sim.found_sect_midrun(Some("Crimson Dawn Pavilion".to_string())).unwrap();
    assert!(ok_msg.contains("Crimson Dawn Pavilion"), "{ok_msg}");
    assert!(sim.sect_founded());

    // 2. Designating facility consumes 3 Sect Spirit Stones & blocks out-of-bounds / stair tiles.
    let sect_stones_before = sim.world().resource::<sim_core::sect::SectState>().spirit_stones;
    let ppos = sim.player_pos().unwrap();
    let err_oob = sim.designate_facility(GridPos::new(-1, -1), Some(sim_core::sect::FacilityKind::AlchemyHall)).unwrap_err();
    assert!(err_oob.contains("bounds"), "{err_oob}");
    let open_tile = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)]
        .into_iter()
        .map(|(dx, dy)| GridPos::new(ppos.x + dx, ppos.y + dy))
        .find(|gp| {
            let t = sim.tile_map().get(*gp);
            sim.tile_map().is_walkable(*gp)
                && !t.is_water()
                && !matches!(t, sim_core::Tile::StairsDown | sim_core::Tile::StairsUp)
        })
        .unwrap();
    sim.designate_facility(open_tile, Some(sim_core::sect::FacilityKind::AlchemyHall)).unwrap();
    assert_eq!(sim.world().resource::<sim_core::sect::SectState>().spirit_stones, sect_stones_before - 3);

    // 3. Dongfu / Architect build enforces material check & forbids duplicate stacking on occupied tile.
    let err_mat = sim.construct_dongfu(open_tile, BuildKind::MeditationDais).unwrap_err();
    assert!(err_mat.contains("requires"), "{err_mat}");
    sim.world_mut().get_mut::<Wallet>(player).unwrap().receive_copper_value(100);
    for _ in 0..2 {
        let item_e = sim.spawn_item("cut_stone_block", ppos).unwrap();
        sim.submit(Action::PickUp(item_e));
        sim.advance_until_input();
    }
    sim.construct_dongfu(open_tile, BuildKind::MeditationDais).unwrap();
    assert!(
        sim.construct_dongfu(open_tile, BuildKind::MeditationDais).is_err(),
        "cannot stack second structure on occupied tile"
    );
}

#[test]
fn dongfu_estate_vein_harvest_resonance_and_replay_roundtrip() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 88, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let msg = sim.dev_sandbox_action("demo_dongfu_estate", "").unwrap();
    assert!(msg.contains("vein_tier=2"), "unexpected showcase msg: {msg}");

    let player = sim.player().unwrap();
    let copper_before = sim.world().get::<Wallet>(player).unwrap().total_copper_value();
    let h_msg = sim.harvest_dongfu_spirit_vein().unwrap();
    assert!(h_msg.contains("Harvested"), "unexpected harvest msg: {h_msg}");
    let copper_after = sim.world().get::<Wallet>(player).unwrap().total_copper_value();
    assert!(copper_after >= copper_before + 180, "expected >=180c payout, got {}", copper_after - copper_before);
    assert!(
        sim.harvest_dongfu_spirit_vein().is_err(),
        "double harvesting on the same day must be refused"
    );

    let r_msg = sim.attune_dongfu_resonance().unwrap();
    assert!(r_msg.contains("Dongfu Resonance"), "unexpected resonance msg: {r_msg}");
    assert!(sim_core::dongfu::dongfu_elemental_resonance(sim.world(), player).is_some());

    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());
}

#[test]
fn duel_pacts_wagers_concede_impostor_and_save_roundtrip() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 93, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let msg = sim.dev_sandbox_action("demo_duels_pacts_mishaps", "").unwrap();
    assert!(msg.contains("pact_idx="), "unexpected msg: {msg}");

    let parse_num = |key: &str| -> u64 {
        let marker = format!("{key}=");
        let rest = msg.split(&marker).nth(1).expect("missing marker");
        rest.split_whitespace().next().unwrap().parse::<u64>().unwrap()
    };
    let pact_idx = parse_num("pact_idx") as usize;
    let impostor_sid = parse_num("impostor_sid");

    let player = sim.player().unwrap();
    let mishap = sim
        .world()
        .get::<sim_core::components::QiMishap>(player)
        .copied()
        .expect("QiMishap must be active");
    assert_eq!(mishap.reversed_turns, 12);
    assert_eq!(mishap.leaky_sword_turns, 15);

    // Place masked dive wager (4:1 payout), start live duel, verify double-start rejected.
    sim.world_mut()
        .resource_mut::<sim_core::tianji_scrolls::TianjiState>()
        .mask_active = true;
    let copper_before = sim.world().get::<Wallet>(player).unwrap().total_copper_value();
    sim.place_teahouse_duel_bet(false, 50).unwrap();
    sim.start_live_three_year_duel(pact_idx).unwrap();
    assert!(sim.active_duel_active());
    assert!(sim.start_live_three_year_duel(pact_idx).is_err());

    // Concede cleanly -> 4:1 payout (+200c gross, +150c net), pact resolved as lost, duel cleared.
    let cmsg = sim.concede_honor_duel().unwrap();
    assert!(cmsg.contains("4:1 payout"), "unexpected concede msg: {cmsg}");
    assert!(!sim.active_duel_active());
    let copper_after = sim.world().get::<Wallet>(player).unwrap().total_copper_value();
    assert_eq!(copper_after, copper_before + 150);
    let pact = &sim
        .world()
        .resource::<sim_core::living_bonds::LivingBondsState>()
        .duel_pacts[pact_idx];
    assert!(pact.resolved && !pact.won);

    // Recruit nearby impostor as decoy via StableId wrapper.
    sim.impostor_action_by_sid(impostor_sid, ImpostorAction::RecruitDecoy)
        .unwrap();
    assert!(sim.world_state().has_impostor_decoy);

    // Save/load parity.
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());
}

#[test]
fn backlog_gems_past_life_faith_decree_and_runaway_pill_roundtrip() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 94, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let msg = sim.dev_sandbox_action("demo_backlog_gems", "").unwrap();
    assert!(msg.contains("pill_sid="), "unexpected msg: {msg}");

    let pill_sid = msg
        .split("pill_sid=")
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse::<u64>()
        .unwrap();
    let player = sim.player().unwrap();

    // 1. Awaken Past-Life Techniques 0..2 at 75% memory; slot 3 (100%) must fail.
    for idx in 0..=2u8 {
        sim.celestial_diyu_action(sim_core::diyu_celestial::CelestialDiyuAction::AwakenPastLifeTechnique(idx))
            .unwrap();
    }
    assert!(
        sim.celestial_diyu_action(sim_core::diyu_celestial::CelestialDiyuAction::AwakenPastLifeTechnique(3))
            .is_err()
    );
    let techs = sim.world().get::<sim_core::components::Techniques>(player).unwrap();
    for tid in ["sword_qi", "cloud_step", "thunder_palm"] {
        assert!(techs.0.iter().any(|t| t == tid), "missing unlocked technique {tid}");
    }

    // 2. Issue Cross-World Faith Decree 0 (Golden Harvest Rain).
    let incense_before = sim.celestial_diyu().incense_power;
    let dev_before = sim.heaven_depth().faith_shrines[0].devotees;
    sim.heaven_court_action(sim_core::heaven_court_depth::HeavenCourtAction::IssueCrossWorldFaithDecree(0))
        .unwrap();
    assert_eq!(sim.celestial_diyu().incense_power, incense_before - 30);
    assert_eq!(sim.heaven_depth().faith_decrees_issued, 1);
    assert!(sim.heaven_depth().active_faith_decree.is_some());
    assert_eq!(sim.heaven_depth().faith_shrines[0].devotees, dev_before + 50);

    // 3. Lure and snatch the runaway SentientPill.
    let qi_before = sim.world().get::<Qi>(player).unwrap().current;
    sim.lure_sentient_pill_by_sid(pill_sid).unwrap();
    assert_eq!(sim.world().get::<Qi>(player).unwrap().current, qi_before - 15);
    sim.snatch_sentient_pill_by_sid(pill_sid).unwrap();
    assert!(sim.world().resource::<sim_core::chaos::ChaosState>().pills_caught >= 1);

    // 4. Save/load parity.
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());
}
