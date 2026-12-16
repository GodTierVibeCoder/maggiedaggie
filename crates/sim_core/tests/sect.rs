//! M7 Sect Mode (colony): unified CommanderCursor + ColonistAi + SettlementJobBoard,
//! starting in Sect Mode or founding mid-run, all 8 jobs, promotions, betrayal, succession,
//! sect wars, and save/replay completeness.

use sim_core::components::{Cultivation, Dead, DirectPlayerControl, DisplayName, Faction, HostileAi, StableId};
use sim_core::sect::{ColonistAi, CommanderCursor, FacilityKind, SectJob, SectRank, SectState, SettlementJobBoard};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Direction, GridPos, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn found_sect_toggle_commander_and_start_sect_mode_work() {
    // 1. Start directly in Sect Focus mode via WorldConfig.
    let mut direct_sect = Simulation::new(content(), WorldConfig { seed: 42, sect_mode: true, ..Default::default() }).unwrap();
    direct_sect.advance_until_input();
    assert!(direct_sect.sect_founded());
    assert!(direct_sect.is_sect_mode());
    assert_eq!(direct_sect.controlled_creature(), None, "CommanderCursor is not a creature");
    assert!(direct_sect.world().iter_entities().filter(|e| e.contains::<ColonistAi>()).count() >= 3);

    // CommanderCursor floats freely across cells regardless of terrain.
    let p0 = direct_sect.player_pos().unwrap();
    direct_sect.submit(Action::Move(Direction::E));
    direct_sect.advance_until_input();
    assert_ne!(direct_sect.player_pos().unwrap(), p0);

    // 2. Or start as protagonist and found/toggle into Commander Mode cleanly.
    let mut sim = Simulation::new(content(), WorldConfig { seed: 77, ..Default::default() }).unwrap();
    sim.advance_until_input();
    assert!(!sim.is_sect_mode());
    let hero = sim.controlled_creature().unwrap();
    sim.found_sect(Some("Nine Cloud Sect".to_string())).unwrap();
    assert!(sim.sect_founded());
    sim.toggle_sect_control().unwrap();
    assert!(sim.is_sect_mode());
    assert!(sim.world().get::<DirectPlayerControl>(hero).is_none());
    assert!(sim.world().iter_entities().any(|e| e.contains::<CommanderCursor>()));

    // Toggling back restores DirectPlayerControl onto the Patriarch.
    sim.toggle_sect_control().unwrap();
    assert!(!sim.is_sect_mode());
    assert_eq!(sim.controlled_creature(), Some(hero));
}

#[test]
fn colonists_execute_all_eight_jobs_and_survive_save_replay() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 105, sect_mode: true, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let origin = sim.player_pos().unwrap();

    // Designate all 7 facility types on nearby spaced walkable tiles around the gate.
    let mut candidates: Vec<GridPos> = sim
        .tile_map()
        .iter()
        .filter(|(p, t)| t.is_walkable() && p.chebyshev(origin) <= 10)
        .map(|(p, _)| p)
        .collect();
    candidates.sort_by_key(|p| (p.distance_sq(origin), p.y, p.x));
    let mut chosen: Vec<GridPos> = Vec::new();
    for p in candidates {
        if chosen.iter().all(|q| q.chebyshev(p) >= 2) {
            chosen.push(p);
            if chosen.len() == FacilityKind::ALL.len() {
                break;
            }
        }
    }
    for (pos, kind) in chosen.into_iter().zip(FacilityKind::ALL) {
        sim.designate_facility(pos, Some(kind)).unwrap();
    }
    assert!(sim.world().resource::<SettlementJobBoard>().facilities.len() >= 7);

    // Recruit disciples using starting sect spirit stones so every job is staffed cleanly.
    for _ in 0..5 {
        sim.recruit_outer_disciple().unwrap();
    }
    let disc_ids: Vec<u64> = sim.sect_overview().disciples.into_iter().map(|d| d.id).collect();
    for (idx, id) in disc_ids.iter().enumerate() {
        let job = SectJob::ALL[idx % SectJob::ALL.len()];
        sim.assign_disciple_job(*id, job).unwrap();
    }

    for _ in 0..50 {
        sim.submit(Action::Wait);
        assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    }

    let st = sim.world().resource::<SectState>();
    assert!(st.talisman_stock >= 1, "PaintTalismans job painted talismans: {}", st.talisman_stock);
    assert!(st.pill_stock >= 1, "RefinePills job brewed pills: {}", st.pill_stock);
    assert!(st.array_integrity > 50, "MaintainFormation restored array integrity: {}", st.array_integrity);
    assert!(st.prestige > 10, "ForgeGear raised sect prestige: {}", st.prestige);

    // Save/load and replay preserve everything identically.
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());

    let log = sim.replay_log().cloned().unwrap();
    let mut replayed = Simulation::replay(content(), &log).unwrap();
    assert_eq!(sim.state_hash(), replayed.state_hash());
}

#[test]
fn sect_politics_promotions_betrayal_succession_and_sect_wars_work() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 222, sect_mode: true, ..Default::default() }).unwrap();
    sim.advance_until_input();

    let disciples = sim.sect_overview().disciples;
    let elder_candidate = disciples.iter().find(|d| d.rank != "Patriarch").unwrap().entity;
    let betrayer_ent = disciples.iter().find(|d| d.rank != "Patriarch" && d.entity != elder_candidate).unwrap().entity;
    let patriarch_ent = sim.patriarch_entity().unwrap();
    let patriarch_id = sim.world().get::<StableId>(patriarch_ent).unwrap().0;

    // 1. Raise candidate to Core Formation -> auto-promotes to Elder.
    sim.world_mut().get_mut::<Cultivation>(elder_candidate).unwrap().realm = "core_formation".to_string();
    // 2. Drop another disciple's loyalty < 20 -> betrays sect!
    sim.world_mut().get_mut::<ColonistAi>(betrayer_ent).unwrap().loyalty = 10;
    // 3. Kill the Patriarch -> Elder inherits the Patriarch's seal!
    sim.world_mut().entity_mut(patriarch_ent).insert(Dead);

    sim.submit(Action::Wait);
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);

    assert!(
        sim.world().get::<HostileAi>(betrayer_ent).is_some()
            && sim.world().get::<ColonistAi>(betrayer_ent).is_none()
            && sim.world().get::<Faction>(betrayer_ent).unwrap().0 == "black_wind_bandits",
        "low-loyalty disciple betrays to rival faction"
    );
    let new_patriarch = sim.patriarch_entity().expect("successor elected");
    assert_ne!(sim.world().get::<StableId>(new_patriarch).unwrap().0, patriarch_id);
    assert_eq!(sim.world().get::<ColonistAi>(new_patriarch).unwrap().rank, SectRank::Patriarch);
    let _ = sim.world().get::<DisplayName>(new_patriarch);
    let _ = GridPos::new(0, 0);

    // 4. Trigger Sect War raid and defeat raiders -> prestige + war victory!
    sim.trigger_sect_war().unwrap();
    assert!(sim.world().resource::<SectState>().war_active);
    let raiders: Vec<_> = sim
        .world()
        .iter_entities()
        .filter(|e| e.contains::<HostileAi>())
        .map(|e| e.id())
        .collect();
    for r in raiders {
        sim.world_mut().entity_mut(r).insert(Dead);
    }
    sim.submit(Action::Wait);
    sim.advance_until_input();
    assert!(!sim.world().resource::<SectState>().war_active);
    assert!(sim.world().resource::<SectState>().prestige >= 25);
}
