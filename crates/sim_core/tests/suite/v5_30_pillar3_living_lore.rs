//! v0.5.30 Pillar 3: Caves-of-Qud-style Living Lore, Biased Chronicles & Handcrafted Mythos:
//! - Deterministic biased grammar differs across Orthodox vs Demonic spins on identical WorldHistory
//! - Reading physical lore prop grants payoff, records myth + inscription once, and survives SaveGame

use sim_core::content::load_mods_dir;
use sim_core::lore_codex::{
    FactionSpin, HANDCRAFTED_MYTHS, LoreCodexState, compose_seed_chronicle_entry,
    read_lore_inscription,
};
use sim_core::save::SaveGame;
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::GridPos;
use std::path::Path;

fn make_sim(seed: u64) -> Simulation {
    let reg = load_mods_dir(Path::new("../../mods")).expect("load core mods");
    Simulation::new(
        reg,
        WorldConfig {
            seed,
            biome: Some("market_town".to_string()),
            ..Default::default()
        },
    )
    .expect("sim init")
}

#[test]
fn pillar3_biased_chronicle_spins_differ_deterministically() {
    let sim = make_sim(6301);
    let hist = &sim.world_state().history;
    let (ot, ob, _) = compose_seed_chronicle_entry(6301, hist, FactionSpin::Orthodox, 77);
    let (dt, db, _) = compose_seed_chronicle_entry(6301, hist, FactionSpin::Demonic, 77);
    let (ot2, ob2, _) = compose_seed_chronicle_entry(6301, hist, FactionSpin::Orthodox, 77);
    assert_eq!((ot.clone(), ob.clone()), (ot2, ob2), "composer must be deterministic");
    assert!(ot != dt || ob != db, "Orthodox vs Demonic spins must differ");
    assert_eq!(HANDCRAFTED_MYTHS.len(), 8);
    for m in &HANDCRAFTED_MYTHS {
        assert!(!m.summary.contains('\u{2014}'), "no em-dash in myth {}", m.id);
    }
}

#[test]
fn pillar3_read_lore_prop_records_once_and_roundtrips_save() {
    let mut sim = make_sim(6302);
    let player = sim.player().unwrap();
    let p = GridPos::new(5, 5);
    let msg1 = read_lore_inscription(sim.world_mut(), player, p).expect("first read");
    assert!(msg1.contains("Myth recorded"), "first read should unlock a myth: {msg1}");

    let codex = sim.world().resource::<LoreCodexState>();
    assert_eq!(codex.discovered_myth_ids.len(), 1);
    assert_eq!(codex.discovered_inscriptions.len(), 1);

    // Reading exact same prop again must NOT duplicate inscription or unlock a second myth.
    let _ = read_lore_inscription(sim.world_mut(), player, p).expect("second read");
    let codex2 = sim.world().resource::<LoreCodexState>();
    assert_eq!(codex2.discovered_myth_ids.len(), 1);
    assert_eq!(codex2.discovered_inscriptions.len(), 1);

    let json = sim.save().to_json();
    let loaded = SaveGame::from_json(&json).expect("load save");
    assert_eq!(loaded.lore_codex.discovered_myth_ids.len(), 1);
    assert_eq!(loaded.lore_codex.discovered_inscriptions.len(), 1);
}
