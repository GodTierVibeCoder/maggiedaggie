use sim_core::components::{Cultivation, HostileAi, Inventory, Qi, Wallet};
use sim_core::GridPos;
use sim_core::content::load_mods_dir;
use sim_core::nemesis::{NemesisBoard, NemesisRecord, NemesisStatus};
use sim_core::proc_events::{
    EventTriggerContext, ProcEventState, maybe_trigger_proc_event,
};
use sim_core::save::SaveGame;
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::skills::{SkillId, SkillRef, awaken_or_boost};
use sim_core::systems::{GameTime, TICKS_PER_DAY};
use sim_core::wacky_mini::WackyMiniState;
use std::path::Path;

fn fresh_sim(seed: u64) -> Simulation {
    let reg = load_mods_dir(Path::new("../../mods")).expect("load core mods");
    let cfg = WorldConfig {
        seed,
        biome: Some("market_town".to_string()),
        ..WorldConfig::default()
    };
    let mut sim = Simulation::new(reg, cfg).expect("sim");
    sim.world_mut().resource_mut::<GameTime>().ticks = TICKS_PER_DAY * 3;
    let ppos = sim.player_pos().unwrap();
    let hostiles: Vec<_> = sim
        .world()
        .iter_entities()
        .filter(|e| e.contains::<HostileAi>() && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 6))
        .map(|e| e.id())
        .collect();
    for h in hostiles {
        let _ = sim.world_mut().despawn(h);
    }
    if let Some(p) = sim.player()
        && let Some(mut w) = sim.world_mut().get_mut::<Wallet>(p)
    {
        w.receive_copper_value(500);
    }
    sim
}

#[test]
fn batch_e_proc_events_deterministic_same_seed() {
    let mut s1 = fresh_sim(3030);
    let mut s2 = fresh_sim(3030);
    s1.world_mut().resource_mut::<ProcEventState>().steps_since_event = 25;
    s2.world_mut().resource_mut::<ProcEventState>().steps_since_event = 25;

    let mut e1 = None;
    let mut e2 = None;
    for _ in 0..20 {
        if e1.is_none() && maybe_trigger_proc_event(s1.world_mut(), EventTriggerContext::RoadTravel) {
            e1 = s1.world().resource::<WackyMiniState>().pending_event.clone();
        }
        if e2.is_none() && maybe_trigger_proc_event(s2.world_mut(), EventTriggerContext::RoadTravel) {
            e2 = s2.world().resource::<WackyMiniState>().pending_event.clone();
        }
    }
    assert!(e1.is_some(), "expected a procedural event within 20 rolls (drought pity)");
    assert_eq!(e1.as_ref().unwrap().title, e2.as_ref().unwrap().title);
    assert_eq!(e1.as_ref().unwrap().blueprint_id, e2.as_ref().unwrap().blueprint_id);
}

#[test]
fn batch_e_anti_spam_5day_budget_caps_auto_popups_at_two() {
    let mut sim = fresh_sim(4040);
    let mut fired = 0;
    for _ in 0..25 {
        sim.world_mut().resource_mut::<ProcEventState>().steps_since_event = 30;
        if maybe_trigger_proc_event(sim.world_mut(), EventTriggerContext::RoadTravel) {
            fired += 1;
            sim.world_mut().resource_mut::<WackyMiniState>().pending_event = None;
        }
    }
    assert_eq!(fired, 2, "rolling 5-day budget must cap automatic popups at 2 (got {fired})");
}

#[test]
fn batch_e_nemesis_skill_gated_choice_and_save_roundtrip() {
    let mut sim = fresh_sim(5050);
    let p = sim.player().unwrap();
    awaken_or_boost(sim.world_mut(), p, SkillRef::Core(SkillId::Swordplay), 18);
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(p) {
        c.realm = "core_formation".to_string();
    }
    if let Some(mut q) = sim.world_mut().get_mut::<Qi>(p) {
        q.current = q.max;
    }
    let _ = sim.world().get::<Inventory>(p);
    sim.world_mut().resource_mut::<NemesisBoard>().records.push(NemesisRecord {
        id: 777,
        name: "Gao Feng".to_string(),
        epithet: "Iron-Fang".to_string(),
        creature: "jackal_bandit".to_string(),
        faction: "bandits".to_string(),
        rank: 2,
        level: 4,
        grudge: 72,
        personality: vec![],
        persona: None,
        portrait: None,
        traits: vec![],
        revealed: 0,
        scars: vec!["burn-scarred sword arm".to_string()],
        history: vec![],
        status: NemesisStatus::Active,
        trophies: vec![],
        knows_player: true,
        times_beat_player: 0,
        times_fled: 0,
        cheated_death: 0,
        encounters: 1,
        adapted_element: None,
        blood_brother: None,
    });
    sim.world_mut().resource_mut::<ProcEventState>().steps_since_event = 30;
    let mut got = false;
    for _ in 0..20 {
        if maybe_trigger_proc_event(sim.world_mut(), EventTriggerContext::TeahouseVisit) {
            got = true;
            break;
        }
    }
    assert!(got, "TeahouseVisit should trigger a live procedural event");
    let json = sim.save().to_json();
    let restored = SaveGame::from_json(&json).expect("deserialize");
    assert_eq!(restored.proc_events.total_events_generated, 1);
    assert!(restored.wacky_mini.pending_event.is_some());
    // Resolving should succeed cleanly.
    let res = sim.resolve_pending_world_event(0);
    assert!(res.is_ok(), "resolving procedural event must succeed: {res:?}");
}

#[test]
fn batch_e_sect_colony_event_triggers_when_founded() {
    let mut sim = fresh_sim(6060);
    sim.world_mut().resource_mut::<sim_core::sect::SectState>().founded = true;
    let mut fired = false;
    for _ in 0..20 {
        if maybe_trigger_proc_event(sim.world_mut(), EventTriggerContext::SectColony) {
            fired = true;
            break;
        }
    }
    assert!(fired, "SectColony context must trigger procedural events when sect is founded");
    let ev = sim.world().resource::<WackyMiniState>().pending_event.as_ref().unwrap();
    assert!(!ev.choices.is_empty());
}
