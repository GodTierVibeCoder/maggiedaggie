//! Phase 2 (`v0.5.30`) deterministic tests:
//! 1. Empty Turn-1 `QuestLog`, physical `town_bulletin_board` / `biaoju_escort_desk` spawning,
//!    idempotent contract discovery, and NPC `"local_troubles"` dialogue posting.
//! 2. *Biaoju* Caravan tactical skirmish (`44×26` road pass, `spirit_ox_caravan_cart` defense):
//!    pristine win (`>75%` Cart HP bonus + Tally Merit) and Cart destruction failure.
//! 3. `"biaoju_escort_guard"` scenario + `SaveGame` / `Replay` hash parity.

use sim_core::biaoju_caravan::{BiaojuTallyRank, enter_biaoju_ambush_skirmish, tick_biaoju_skirmish};
use sim_core::components::{Dead, DisplayName, Health, HostileAi, PlacedFurniture, StableId};
use sim_core::furniture::FurnitureAction;
use sim_core::grid::GridPos;
use sim_core::quests::{QuestObjectiveKind, QuestStatus, QuestStream};
use sim_core::{AdvanceOutcome, CharacterSpec, ContentRegistry, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn turn1_quest_log_is_empty_and_physical_boards_post_coordinate_contracts() {
    let mut sim = Simulation::new(
        content(),
        WorldConfig {
            seed: 5320,
            biome: Some("market_town".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    assert!(
        sim.quest_log().quests.is_empty(),
        "Turn-1 QuestLog must start empty (zero thin-air quests)"
    );

    // Confirm market_town spawns physical town_bulletin_board & biaoju_escort_desk.
    let mut board_sid: Option<(u64, GridPos)> = None;
    let mut desk_sid: Option<(u64, GridPos)> = None;
    for er in sim.world().iter_entities() {
        if let (Some(pf), Some(sid), Some(pos)) = (
            er.get::<PlacedFurniture>(),
            er.get::<StableId>(),
            er.get::<GridPos>().copied(),
        ) {
            if pf.def_id == "town_bulletin_board" && board_sid.is_none() {
                board_sid = Some((sid.0, pos));
            } else if pf.def_id == "biaoju_escort_desk" && desk_sid.is_none() {
                desk_sid = Some((sid.0, pos));
            }
        }
    }
    let (bsid, bpos) = board_sid.expect("market_town must spawn town_bulletin_board");
    let (dsid, dpos) = desk_sid.expect("market_town must spawn biaoju_escort_desk");

    // Walk next to board & inspect -> posts coordinate-pinned 1★-9★ notices idempotently.
    let p_ent = sim.player().unwrap();
    *sim.world_mut().get_mut::<GridPos>(p_ent).unwrap() = bpos;
    sim.furniture_action(bsid, FurnitureAction::InspectBulletinBoard)
        .unwrap();
    let count_first = sim.quest_log().quests.len();
    assert!(count_first >= 2, "bulletin board must post coordinate-pinned contracts");
    assert!(
        sim.quest_log()
            .quests
            .iter()
            .all(|q| q.target_coords.is_some() && q.star_rating >= 1 && q.star_rating <= 9),
        "all board contracts must carry exact Overworld coordinates & 1..=9 star rating"
    );
    sim.furniture_action(bsid, FurnitureAction::InspectBulletinBoard)
        .unwrap();
    assert_eq!(sim.quest_log().quests.len(), count_first, "board inspection must be idempotent");

    // Inspect Biaoju desk -> adds EscortBiaojuCaravan contracts.
    *sim.world_mut().get_mut::<GridPos>(p_ent).unwrap() = dpos;
    sim.furniture_action(dsid, FurnitureAction::InspectBulletinBoard)
        .unwrap();
    assert!(
        sim.quest_log()
            .quests
            .iter()
            .any(|q| q.objective == QuestObjectiveKind::EscortBiaojuCaravan)
    );

    // NPC "local_troubles" dialogue posts a PersonalNpcVow contract.
    let npc = sim.spawn_creature("villager", GridPos::new(dpos.x + 1, dpos.y), false).unwrap();
    let npc_sid = sim.world().get::<StableId>(npc).unwrap().0;
    sim.world_mut()
        .get_mut::<DisplayName>(npc)
        .unwrap()
        .0 = "Old Miller Wu".to_string();
    let (_pl, reply) = sim.converse_npc_topic(npc_sid, "local_troubles").unwrap();
    assert!(reply.contains("Quests"));
    assert!(
        sim.quest_log()
            .quests
            .iter()
            .any(|q| q.stream == QuestStream::PersonalNpcVow && q.target_coords.is_some())
    );
}

#[test]
fn biaoju_caravan_tactical_skirmish_cart_defense_pristine_win_and_destruction_fail() {
    // Part A: Pristine Win (>75% Cart HP) across multi-wave ambush + Tally Merit payout.
    let mut sim = Simulation::new(
        content(),
        WorldConfig {
            seed: 5321,
            biome: Some("market_town".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    let posted = sim.discover_board_contracts("biaoju_desk");
    assert!(posted >= 1);
    let escort_qid = sim
        .quest_log()
        .quests
        .iter()
        .find(|q| q.objective == QuestObjectiveKind::EscortBiaojuCaravan)
        .unwrap()
        .id;
    sim.quest_board_action("accept", escort_qid, "biaoju_desk")
        .unwrap();
    assert!(sim.biaoju_state().active_escort.is_some());

    enter_biaoju_ambush_skirmish(&mut sim).unwrap();
    assert_eq!(sim.tile_map().width(), 44);
    assert_eq!(sim.tile_map().height(), 26);
    assert!(sim.biaoju_state().active_escort.as_ref().unwrap().in_skirmish);
    let cart_sid = sim
        .biaoju_state()
        .active_escort
        .as_ref()
        .unwrap()
        .cart_sid
        .expect("skirmish must spawn spirit_ox_caravan_cart");
    assert!(
        sim.world()
            .iter_entities()
            .any(|er| er.get::<StableId>().is_some_and(|s| s.0 == cart_sid))
    );

    // Clear every wave while preserving cart HP > 75%.
    for _ in 0..4 {
        let hostiles: Vec<_> = sim
            .world()
            .iter_entities()
            .filter(|er| er.get::<HostileAi>().is_some() && er.get::<Dead>().is_none())
            .map(|er| er.id())
            .collect();
        for h in hostiles {
            sim.world_mut().entity_mut(h).insert(Dead);
        }
        tick_biaoju_skirmish(&mut sim);
        if !sim.biaoju_state().active_escort.as_ref().unwrap().in_skirmish {
            break;
        }
    }
    let ae = sim.biaoju_state().active_escort.as_ref().unwrap();
    assert!(ae.ambush_resolved && !ae.in_skirmish);
    assert!(ae.pristine_bonus, "full-HP Spirit-Ox Cart must earn pristine bonus");

    let q_status = sim
        .quest_log()
        .quests
        .iter()
        .find(|q| q.id == escort_qid)
        .unwrap()
        .status;
    assert_eq!(q_status, QuestStatus::Completed);
    let claim = sim
        .quest_board_action("claim", escort_qid, "biaoju_desk")
        .unwrap();
    assert!(claim.contains("Pristine Cargo"));
    assert!(sim.biaoju_state().tally_merit >= 30, "pristine escort should promote past Iron Tally");
    assert_eq!(sim.biaoju_state().escorts_completed, 1);

    // Part B: Cart destruction -> escort failure & cleanup.
    let mut fsim = Simulation::new(
        content(),
        WorldConfig {
            seed: 5322,
            biome: Some("market_town".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(fsim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    fsim.discover_board_contracts("biaoju_desk");
    let fq = fsim
        .quest_log()
        .quests
        .iter()
        .find(|q| q.objective == QuestObjectiveKind::EscortBiaojuCaravan)
        .unwrap()
        .id;
    fsim.quest_board_action("accept", fq, "biaoju_desk").unwrap();
    enter_biaoju_ambush_skirmish(&mut fsim).unwrap();
    let f_cart_sid = fsim.biaoju_state().active_escort.as_ref().unwrap().cart_sid.unwrap();
    let f_cart_e = fsim
        .world()
        .iter_entities()
        .find_map(|er| er.get::<StableId>().is_some_and(|s| s.0 == f_cart_sid).then_some(er.id()))
        .unwrap();
    fsim.world_mut().get_mut::<Health>(f_cart_e).unwrap().current = 0;
    fsim.world_mut().entity_mut(f_cart_e).insert(Dead);
    tick_biaoju_skirmish(&mut fsim);
    assert!(fsim.biaoju_state().active_escort.is_none());
    assert_eq!(fsim.biaoju_state().escorts_failed, 1);
}

#[test]
fn biaoju_scenario_and_save_replay_hash_parity() {
    let reg = content();
    assert!(reg.scenarios.contains_key("biaoju_escort_guard"));
    let mut sim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 5323,
            biome: Some("market_town".into()),
            character: Some(CharacterSpec {
                scenario: Some("biaoju_escort_guard".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    assert_eq!(sim.biaoju_state().tally_merit, 10);
    assert_eq!(sim.biaoju_state().rank(), BiaojuTallyRank::Iron);

    sim.quest_board_action("discover", 0, "biaoju_desk").unwrap();
    let qid = sim.quest_log().quests[0].id;
    sim.quest_board_action("accept", qid, "biaoju_desk").unwrap();

    let json = sim.save().to_json();
    let mut loaded = Simulation::load(reg.clone(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), sim.state_hash());

    let mut replayed = Simulation::replay(reg, sim.replay_log().unwrap()).unwrap();
    assert_eq!(replayed.state_hash(), sim.state_hash());
}
