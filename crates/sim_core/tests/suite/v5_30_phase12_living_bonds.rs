//! Phase 12 (`v0.5.30`): Living Family, Companions & Lineage Drama tests.
//! - Proactive bond events (Dual Cultivation, Breakthrough Plea, Marriage Alliance, Broken Engagement -> 3-Year Duel Pact)
//! - Adult heir 3-path choice (`KeepInParty`, `AssignToSect`, `SendToRoamJianghu`)
//! - Roaming heirs age, send claimable `JadeSlipLetter` gifts, and appear on `TianjiState` Prodigy Scroll
//! - Save/load round-trip preserves `LivingBondsState`

use sim_core::components::{Companion, Cultivation, DisplayName, Persona, Sex, StableId, Wallet};
use sim_core::living_bonds::{HeirPath, LivingBondEventKind, tick_living_bonds};
use sim_core::sect::ColonistAi;
use sim_core::systems::{GameTime, TICKS_PER_DAY};
use sim_core::tianji_scrolls::{RankingBoard, TianjiState};
use sim_core::{ContentRegistry, GridPos, SaveGame, Simulation, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn hall() -> TileMap {
    TileMap::from_ascii(&[
        "###############",
        "#.............#",
        "#.............#",
        "#.............#",
        "#.............#",
        "#.............#",
        "###############",
    ])
}

#[test]
fn phase12_proactive_bond_events_and_three_year_duel_pact() {
    let reg = content();
    let mut sim = Simulation::with_map(reg.clone(), 1201, "weeping_jade_caverns", hall()).unwrap();
    let p = sim.spawn_creature("wanderer", GridPos::new(3, 3), true).unwrap();

    // Dual cultivation invite restores Qi and adds Dao progress.
    let ev1 = sim.push_living_bond_event(LivingBondEventKind::DualCultivationInvite, "Lin Yue");
    let m1 = sim.resolve_living_bond_event(ev1, 0).unwrap();
    assert!(m1.contains("Qi harmonizes"));

    // Noble marriage alliance grants +80c dowry.
    let c0 = sim.world().get::<Wallet>(p).map_or(0, |w| w.copper);
    let ev2 = sim.push_living_bond_event(LivingBondEventKind::MarriageAllianceProposal, "Cloud-Crane House");
    sim.resolve_living_bond_event(ev2, 0).unwrap();
    assert_eq!(sim.world().get::<Wallet>(p).map_or(0, |w| w.copper), c0 + 80);

    // Broken engagement -> Choice 1 schedules a 3-Year Duel Pact (360 days).
    let ev3 = sim.push_living_bond_event(LivingBondEventKind::BrokenEngagementDrama, "Proud Scion Wu");
    let m3 = sim.resolve_living_bond_event(ev3, 1).unwrap();
    assert!(m3.contains("Duel pact set with"));
    assert_eq!(sim.living_bonds().duel_pacts.len(), 1);
    assert_eq!(sim.living_bonds().duel_pacts[0].due_day, 360);

    // Save/load preserves pending duel pact cleanly.
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(reg, &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.living_bonds().duel_pacts.len(), 1);

    let dm = loaded.resolve_three_year_duel_pact(0).unwrap();
    assert!(dm.contains("redeeming your Three-Year Duel Pact"));
    assert!(loaded.living_bonds().duel_pacts[0].won);
}

#[test]
fn phase12_adult_heirs_paths_letters_and_tianji_prodigy_roll() {
    let reg = content();
    let mut sim = Simulation::with_map(reg, 1202, "weeping_jade_caverns", hall()).unwrap();
    let p = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();

    // Helper spawning an adult heir at age 18.
    let spawn_heir = |s: &mut Simulation, name: &str, pos: GridPos| -> u64 {
        let e = s.spawn_creature("villager", pos, false).unwrap();
        if let Some(mut cp) = s.world_mut().get_mut::<Persona>(e) {
            cp.age = 18;
        } else {
            s.world_mut().entity_mut(e).insert(Persona { sex: Sex::Female, age: 18 });
        }
        if let Some(mut c) = s.world_mut().get_mut::<Cultivation>(e) {
            c.realm = "core_formation".to_string();
        }
        s.world_mut().entity_mut(e).insert(DisplayName(name.to_string()));
        s.world().get::<StableId>(e).unwrap().0
    };

    let h1 = spawn_heir(&mut sim, "Heir Alpha", GridPos::new(4, 2));
    let h2 = spawn_heir(&mut sim, "Heir Beta", GridPos::new(5, 2));
    let h3 = spawn_heir(&mut sim, "Heir Gamma", GridPos::new(6, 2));

    sim.assign_adult_heir_path(h1, HeirPath::KeepInParty).unwrap();
    sim.assign_adult_heir_path(h2, HeirPath::AssignToSect).unwrap();
    sim.assign_adult_heir_path(h3, HeirPath::SendToRoamJianghu).unwrap();

    assert!(sim.world().iter_entities().any(|e| e.get::<StableId>().is_some_and(|s| s.0 == h1) && e.contains::<Companion>()));
    assert!(sim.world().iter_entities().any(|e| e.get::<StableId>().is_some_and(|s| s.0 == h2) && e.contains::<ColonistAi>()));
    assert_eq!(sim.living_bonds().roaming_heirs.len(), 1);
    assert_eq!(sim.living_bonds().jade_letters.len(), 1);

    // Advance 31 days (aligned 30d/yr clock) -> roaming heir ages, sends a new jade-slip letter, and ascends onto Tianji Prodigy Scroll!
    sim.world_mut().resource_mut::<GameTime>().ticks = TICKS_PER_DAY * 31;
    tick_living_bonds(sim.world_mut());

    assert!(sim.living_bonds().jade_letters.len() >= 2);
    assert!(sim.living_bonds().roaming_heirs[0].tianji_ranked);
    assert!(
        sim.world()
            .resource::<TianjiState>()
            .entries
            .iter()
            .any(|e| e.board == RankingBoard::ProdigyRoll && e.name == "Heir Gamma")
    );

    // Claim gift from farewell letter.
    let lid = sim.living_bonds().jade_letters[0].id;
    let c0 = sim.world().get::<Wallet>(p).map_or(0, |w| w.copper);
    sim.claim_jade_letter(lid).unwrap();
    assert!(sim.world().get::<Wallet>(p).map_or(0, |w| w.copper) > c0);
}
