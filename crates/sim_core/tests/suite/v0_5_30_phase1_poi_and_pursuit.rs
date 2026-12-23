//! Phase 1 (`v0.5.30`) deterministic tests:
//! 1. Fog-gated POI directory hiding unspotted indoor NPCs/stations, Town Directory Signpost reveal & floor reset.
//! 2. Pure Soul `soul_tier >= 2` Divine Sense wall-sweep revealing dungeon creatures/chests/stairs behind walls.
//! 3. Dynamic `TravelTarget::Entity` pursuit opening unlocked doors (respecting locked doors), preferring bridges,
//!    tracking moving NPCs, stopping adjacent, and queuing `ArrivalUiTrigger::OpenDialogue`.
//! 4. Danger auto-abort (hostile sight & HP drop) + `SaveGame` round-trip and `Simulation::replay` hash parity.

use sim_core::ascension_paths::AscensionPathsState;
use sim_core::components::{DisplayName, Health, NpcSchedule, PlacedFurniture, StableId};
use sim_core::furniture::{FurnitureAction, spawn_furniture};
use sim_core::poi_directory::{ArrivalUiTrigger, PursuitArrivalAction, TravelTarget};
use sim_core::surfaces::{SurfaceCell, SurfaceKind, SurfaceMap};
use sim_core::{
    Action, AdvanceOutcome, ContentRegistry, GridPos, SaveGame, Simulation, Tile, TileMap, WorldConfig,
};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn poi_fog_gating_signpost_reveal_and_floor_reset() {
    let reg = content();
    let map = TileMap::from_ascii(&[
        "########################",
        "#..........#...........#",
        "#..........#...........#",
        "#..........#...........#",
        "#..........#...........#",
        "########################",
    ]);
    let mut sim = Simulation::with_map(reg, 5301, "market_town", map).unwrap();
    let _player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    let sign_e = spawn_furniture(
        sim.world_mut(),
        "town_directory_signpost",
        Some("ironwood"),
        GridPos::new(4, 2),
        None,
        false,
        None,
    )
    .unwrap();
    let sign_sid = sim.world().get::<StableId>(sign_e).unwrap().0;

    // Hidden behind solid wall in unexplored room (x >= 12).
    let hidden_npc = sim.spawn_creature("merchant", GridPos::new(18, 2), false).unwrap();
    sim.world_mut().get_mut::<DisplayName>(hidden_npc).unwrap().0 = "Hidden Silk Merchant".to_string();
    let hidden_npc_sid = sim.world().get::<StableId>(hidden_npc).unwrap().0;
    let hidden_anvil = spawn_furniture(
        sim.world_mut(),
        "smithing_anvil",
        Some("iron"),
        GridPos::new(20, 3),
        None,
        false,
        None,
    )
    .unwrap();
    let hidden_anvil_sid = sim.world().get::<StableId>(hidden_anvil).unwrap().0;
    let floor_pill = sim.spawn_item("minor_healing_pill", GridPos::new(3, 2)).unwrap();
    let floor_pill_sid = sim.world().get::<StableId>(floor_pill).unwrap().0;

    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);

    // Before reading signpost: signpost is spotted, hidden NPC & anvil must remain fog-gated,
    // and loose ground items ("loot") must never appear in the POI finder/signpost!
    let pois_before = sim.list_known_pois();
    assert!(
        pois_before.iter().any(|p| p.is_signpost && p.sid == sign_sid),
        "spotted directory signpost must appear in POI finder"
    );
    assert!(
        !pois_before.iter().any(|p| p.role_tag == "loot" || p.sid == floor_pill_sid),
        "loose ground items must not appear in POI finder before reading signpost"
    );
    assert!(
        !pois_before.iter().any(|p| p.sid == hidden_npc_sid),
        "unspotted indoor merchant must remain hidden before reading signpost"
    );
    assert!(
        !pois_before.iter().any(|p| p.sid == hidden_anvil_sid),
        "unexplored workstation must remain hidden before reading signpost"
    );

    // Walk adjacent to signpost & read it via PursuitArrivalAction::ReadSignpost.
    let res = sim
        .start_poi_pursuit(TravelTarget::Tile {
            pos: GridPos::new(4, 2),
            interact_prop_sid: Some(sign_sid),
            arrival: PursuitArrivalAction::ReadSignpost,
        })
        .unwrap();
    assert!(!res.is_empty());
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    assert!(sim.poi_directory_state().current_floor_revealed);
    assert_eq!(sim.drain_arrival_ui_trigger(), Some(ArrivalUiTrigger::OpenPoiFinder));

    // After reading signpost: both hidden merchant and workstation appear tagged "Town Directory",
    // and loose ground items remain excluded.
    let pois_after = sim.list_known_pois();
    assert!(
        !pois_after.iter().any(|p| p.role_tag == "loot" || p.sid == floor_pill_sid),
        "loose ground items must not appear in town signpost / POI finder after reveal"
    );
    let m_entry = pois_after
        .iter()
        .find(|p| p.sid == hidden_npc_sid)
        .expect("reading signpost must reveal indoor merchant");
    assert_eq!(m_entry.source_tag, "Town Directory");
    assert!(m_entry.can_trade);
    let a_entry = pois_after
        .iter()
        .find(|p| p.sid == hidden_anvil_sid)
        .expect("reading signpost must reveal public workstation");
    assert_eq!(a_entry.source_tag, "Town Directory");

    // Direct FurnitureAction::ReadDirectorySignpost on a fresh floor also works & resets on floor change.
    let mut run = Simulation::new(
        content(),
        WorldConfig {
            seed: 5302,
            biome: Some("market_town".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(run.advance_until_input(), AdvanceOutcome::AwaitingInput);
    let town_sign = run
        .world()
        .iter_entities()
        .find_map(|er| {
            er.get::<PlacedFurniture>()
                .is_some_and(|pf| pf.def_id == "town_directory_signpost")
                .then(|| (*er.get::<GridPos>().unwrap(), er.get::<StableId>().unwrap().0))
        })
        .expect("generated market_town should place a town_directory_signpost");
    let p_ent = run.player().unwrap();
    *run.world_mut().get_mut::<GridPos>(p_ent).unwrap() = GridPos::new(town_sign.0.x, town_sign.0.y);
    run.furniture_action(town_sign.1, FurnitureAction::ReadDirectorySignpost).unwrap();
    assert!(run.poi_directory_state().current_floor_revealed);

    // Descend stairs -> directory reset!
    let stairs = run.tile_map().find(Tile::StairsDown).expect("stairs down in market_town");
    *run.world_mut().get_mut::<GridPos>(p_ent).unwrap() = stairs;
    run.submit(Action::Descend);
    assert_eq!(run.advance_until_input(), AdvanceOutcome::AwaitingInput);
    assert!(
        !run.poi_directory_state().current_floor_revealed,
        "floor transition must reset Town Directory reveal state"
    );
}

#[test]
fn divine_sense_wall_sweep_reveals_dungeon_pois() {
    let reg = content();
    let map = TileMap::from_ascii(&[
        "####################",
        "#........#.........#",
        "#........#...>...=.#",
        "#........#.........#",
        "####################",
    ]);
    let mut sim = Simulation::with_map(reg, 5303, "weeping_jade_caverns", map).unwrap();
    let _player = sim.spawn_creature("wanderer", GridPos::new(3, 2), true).unwrap();
    let mob = sim.spawn_creature("lantern_moth", GridPos::new(12, 2), false).unwrap();
    let mob_sid = sim.world().get::<StableId>(mob).unwrap().0;
    let chest = spawn_furniture(
        sim.world_mut(),
        "wooden_chest",
        Some("wood"),
        GridPos::new(15, 2),
        None,
        true,
        None,
    )
    .unwrap();
    let chest_sid = sim.world().get::<StableId>(chest).unwrap().0;

    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    let without_ds = sim.list_known_pois();
    assert!(!without_ds.iter().any(|p| p.sid == mob_sid));
    assert!(!without_ds.iter().any(|p| p.sid == chest_sid));
    assert!(!without_ds.iter().any(|p| p.role_tag == "stairs"));

    // Grant Pure Soul tier 2 -> wall-sweep radius 20 reveals creature, chest & stairs!
    sim.world_mut().resource_mut::<AscensionPathsState>().soul.soul_tier = 2;
    let with_ds = sim.list_known_pois();
    assert_eq!(
        with_ds.iter().find(|p| p.sid == mob_sid).map(|p| p.source_tag.as_str()),
        Some("Divine Sense")
    );
    assert_eq!(
        with_ds.iter().find(|p| p.sid == chest_sid).map(|p| p.source_tag.as_str()),
        Some("Divine Sense")
    );
    assert_eq!(
        with_ds.iter().find(|p| p.role_tag == "stairs").map(|p| p.source_tag.as_str()),
        Some("Divine Sense")
    );
}

#[test]
fn dynamic_pursuit_opens_doors_prefers_bridges_tracks_npc_and_opens_dialogue() {
    let reg = content();
    let mut map = TileMap::from_ascii(&[
        "########################",
        "#......#~~~.~~~#.......#",
        "#......#~~~=~~~#.......#",
        "#......#~~~.~~~#.......#",
        "#......#~~~.~~~#.......#",
        "########################",
    ]);
    // Doorways at x=7 and x=15 must be walkable floor beneath PlacedFurniture doors.
    map.set(GridPos::new(7, 2), Tile::Floor);
    map.set(GridPos::new(15, 2), Tile::Floor);
    // Set canal water column x=8..=10, x=12..=14 with a single dry bridge at y=2 and open corridor at x=11.
    for y in 1..=4 {
        for x in [8, 9, 10, 12, 13, 14] {
            map.set(GridPos::new(x, y), if y == 2 { Tile::Bridge } else { Tile::CanalWater });
        }
        map.set(GridPos::new(11, y), if y == 2 { Tile::Bridge } else { Tile::CanalWater });
    }
    let mut sim = Simulation::with_map(reg, 5304, "market_town", map).unwrap();
    let _player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    let unlocked_door = spawn_furniture(
        sim.world_mut(),
        "wooden_door",
        None,
        GridPos::new(7, 2),
        None,
        true,
        None,
    )
    .unwrap();
    let locked_door = spawn_furniture(
        sim.world_mut(),
        "wooden_door",
        None,
        GridPos::new(15, 2),
        None,
        true,
        None,
    )
    .unwrap();
    // Leave locked_door unlocked for the first test run to test full pursuit, then check locked door separately.
    let npc = sim.spawn_creature("villager", GridPos::new(18, 2), false).unwrap();
    let npc_sid = sim.world().get::<StableId>(npc).unwrap().0;
    sim.world_mut().entity_mut(npc).insert(NpcSchedule {
        work_pos: GridPos::new(21, 3),
        leisure_pos: GridPos::new(21, 3),
        bed_pos: GridPos::new(21, 3),
        night_watch: false,
    });
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);

    // Check dotted path prefers dry bridge row y=2!
    sim.start_poi_pursuit(TravelTarget::Entity {
        sid: npc_sid,
        on_arrival: PursuitArrivalAction::Talk,
    })
    .unwrap();
    let preview = sim.active_pursuit_path();
    assert!(!preview.is_empty(), "pursuit should report a live dotted path");
    assert!(
        preview.iter().filter(|p| (8..=14).contains(&p.x)).all(|p| p.y == 2),
        "pursuit path must prefer dry bridge at y=2 over canal water: {preview:?}"
    );

    // Run to arrival: opens both unlocked doors, tracks moving villager, stops adjacent & queues dialogue!
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    assert!(!sim.world().get::<PlacedFurniture>(unlocked_door).unwrap().closed);
    assert!(!sim.world().get::<PlacedFurniture>(locked_door).unwrap().closed);
    let p_pos = sim.player_pos().unwrap();
    let n_pos = *sim.world().get::<GridPos>(npc).unwrap();
    assert!(p_pos.chebyshev(n_pos) <= 1, "player must finish adjacent to moving NPC ({p_pos:?} vs {n_pos:?})");
    assert_eq!(sim.drain_arrival_ui_trigger(), Some(ArrivalUiTrigger::OpenDialogue(npc_sid)));

    // Verify locked door blocks pursuit cleanly.
    let lock_map = TileMap::from_ascii(&[
        "############",
        "#....#.....#",
        "#....#.....#",
        "############",
    ]);
    let mut lsim = Simulation::with_map(content(), 5305, "market_town", lock_map).unwrap();
    let _lp = lsim.spawn_creature("wanderer", GridPos::new(2, 1), true).unwrap();
    let b_door = spawn_furniture(lsim.world_mut(), "wooden_door", None, GridPos::new(5, 1), None, true, None).unwrap();
    lsim.world_mut().get_mut::<PlacedFurniture>(b_door).unwrap().locked = true;
    let lnpc = lsim.spawn_creature("villager", GridPos::new(9, 1), false).unwrap();
    let lnpc_sid = lsim.world().get::<StableId>(lnpc).unwrap().0;
    assert_eq!(lsim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    assert!(
        lsim.start_poi_pursuit(TravelTarget::Entity {
            sid: lnpc_sid,
            on_arrival: PursuitArrivalAction::Talk,
        })
        .is_err(),
        "locked door must block pursuit routing"
    );
}

#[test]
fn pursuit_aborts_on_danger_and_persists_save_replay_parity() {
    let reg = content();
    let map = TileMap::from_ascii(&[
        "####################",
        "#..................#",
        "#..................#",
        "####################",
    ]);

    // 1. Surface hazard abort.
    let mut hsim = Simulation::with_map(reg.clone(), 5306, "weeping_jade_caverns", map.clone()).unwrap();
    let _hp = hsim.spawn_creature("wanderer", GridPos::new(2, 1), true).unwrap();
    hsim.world_mut()
        .resource_mut::<SurfaceMap>()
        .0
        .insert(GridPos::new(5, 1), SurfaceCell { kind: SurfaceKind::Fire, ttl: Some(20) });
    assert_eq!(hsim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    hsim.start_poi_pursuit(TravelTarget::Tile {
        pos: GridPos::new(15, 1),
        interact_prop_sid: None,
        arrival: PursuitArrivalAction::None,
    })
    .unwrap();
    assert_eq!(hsim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    let stopped_at = hsim.player_pos().unwrap();
    assert!(stopped_at.x < 5, "pursuit must abort before stepping onto fire hazard (got {stopped_at:?})");

    // 2. Hostile sight abort.
    let mut es = Simulation::with_map(reg.clone(), 5307, "weeping_jade_caverns", map.clone()).unwrap();
    let _ep = es.spawn_creature("wanderer", GridPos::new(2, 1), true).unwrap();
    es.spawn_creature("lantern_moth", GridPos::new(16, 1), false).unwrap();
    assert_eq!(es.advance_until_input(), AdvanceOutcome::AwaitingInput);
    es.start_poi_pursuit(TravelTarget::Tile {
        pos: GridPos::new(17, 1),
        interact_prop_sid: None,
        arrival: PursuitArrivalAction::None,
    })
    .unwrap();
    assert_eq!(es.advance_until_input(), AdvanceOutcome::AwaitingInput);
    assert!(es.player_pos().unwrap().x < 15, "pursuit must stop on spotting a hostile");

    // 3. Damage-taken abort.
    let mut dsim = Simulation::with_map(reg.clone(), 5308, "weeping_jade_caverns", map.clone()).unwrap();
    let dp = dsim.spawn_creature("wanderer", GridPos::new(2, 1), true).unwrap();
    assert_eq!(dsim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    dsim.start_poi_pursuit(TravelTarget::Tile {
        pos: GridPos::new(16, 1),
        interact_prop_sid: None,
        arrival: PursuitArrivalAction::None,
    })
    .unwrap();
    dsim.world_mut().get_mut::<Health>(dp).unwrap().current -= 2;
    assert_eq!(dsim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    assert_eq!(dsim.player_pos().unwrap(), GridPos::new(2, 1), "damage taken must abort pursuit immediately");

    // 4. SaveGame round-trip & replay determinism parity.
    let mut rsim = Simulation::new(
        reg,
        WorldConfig {
            seed: 5309,
            biome: Some("market_town".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(rsim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    let rpos = rsim.player_pos().unwrap();
    let goal = GridPos::new(rpos.x + 2, rpos.y);
    if rsim.tile_map().is_walkable(goal) {
        rsim.start_poi_pursuit(TravelTarget::Tile {
            pos: goal,
            interact_prop_sid: None,
            arrival: PursuitArrivalAction::None,
        })
        .unwrap();
        while rsim.is_auto_running() {
            rsim.step_auto_once();
        }
    }
    let json = rsim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), rsim.state_hash());

    let mut replayed = Simulation::replay(content(), rsim.replay_log().unwrap()).unwrap();
    assert_eq!(replayed.state_hash(), rsim.state_hash());
}

#[test]
fn dev_arena_enter_and_return_preserves_prior_map() {
    let mut sim = Simulation::new(
        content(),
        WorldConfig {
            seed: 5310,
            biome: Some("market_town".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    let orig_zone = sim.zone_name().to_string();
    let orig_pos = sim.player_pos().unwrap();
    let marker = sim.spawn_item("minor_healing_pill", orig_pos).unwrap();
    let marker_sid = sim.world().get::<StableId>(marker).unwrap().0;
    let marker_name = "Town Persistence Marker".to_string();
    sim.world_mut()
        .entity_mut(marker)
        .insert(DisplayName(marker_name.clone()));

    let enter_msg = sim.dev_sandbox_action("enter_dev_arena", "").unwrap();
    assert!(enter_msg.contains("56×38"));
    assert!(sim.in_dev_arena());
    assert_eq!(sim.zone_name(), "Dev Playtest Proving Grounds");
    assert_eq!(sim.tile_map().width(), 56);
    assert_eq!(sim.tile_map().height(), 38);

    // Signpost is visible in the central courtyard while indoor Silk Merchant Shen starts fog-gated.
    let pois_before = sim.list_known_pois();
    let sign = pois_before
        .iter()
        .find(|p| p.is_signpost)
        .expect("Dev Playtest Arena must expose central town_directory_signpost");
    let sign_sid = sign.sid;
    assert!(
        !pois_before.iter().any(|p| p.label == "Silk Merchant Shen"),
        "indoor Silk Merchant Shen must start fog-gated before reading the arena signpost"
    );
    assert!(!pois_before.iter().any(|p| p.role_tag == "loot"));

    sim.start_poi_pursuit(TravelTarget::Tile {
        pos: sign.pos,
        interact_prop_sid: Some(sign_sid),
        arrival: PursuitArrivalAction::ReadSignpost,
    })
    .unwrap();
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    assert!(sim.poi_directory_state().current_floor_revealed);
    let pois_after = sim.list_known_pois();
    assert!(
        pois_after.iter().any(|p| p.label == "Silk Merchant Shen"),
        "reading the arena signpost must reveal indoor Silk Merchant Shen"
    );
    assert!(
        pois_after.iter().any(|p| p.category == "stations"),
        "reading the arena signpost must reveal East Wing workstations"
    );
    assert!(
        !pois_after.iter().any(|p| p.role_tag == "loot"),
        "arena signpost / POI finder must never include loose ground loot"
    );

    // Verify reset_poi_fog hides Silk Merchant Shen again.
    sim.dev_sandbox_action("reset_poi_fog", "").unwrap();
    assert!(!sim.poi_directory_state().current_floor_revealed);
    assert!(
        !sim.list_known_pois().iter().any(|p| p.label == "Silk Merchant Shen"),
        "reset_poi_fog must re-hide indoor NPCs"
    );

    // Leave Dev Arena -> prior market_town zone, position & marker entity are intact.
    sim.dev_sandbox_action("leave_dev_arena", "").unwrap();
    assert!(!sim.in_dev_arena());
    assert_eq!(sim.zone_name(), orig_zone);
    assert_eq!(sim.player_pos(), Some(orig_pos));
    let restored_marker = sim.world().iter_entities().any(|er| {
        er.get::<StableId>().is_some_and(|s| s.0 == marker_sid)
            && er.get::<DisplayName>().is_some_and(|d| d.0 == marker_name)
    });
    assert!(restored_marker, "returning from Dev Arena must restore prior town entities");
}
