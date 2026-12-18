//! Save / load and replay: a loaded or replayed world must be indistinguishable from the original.

use sim_core::{Action, AdvanceOutcome, ContentRegistry, Direction, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn new_world(seed: u64) -> Simulation {
    let mut sim = Simulation::new(content(), WorldConfig { seed, ..Default::default() }).unwrap();
    sim.advance_until_input();
    sim
}

/// A deterministic mix of actions, including ones that reference entities by id.
fn scripted_action(sim: &mut Simulation, step: usize) -> Action {
    let player = sim.player().unwrap();
    let here = sim.entity_views().into_iter().find(|v| v.entity == player).unwrap().pos;
    if let Some(item) = sim.items_at(here).first() {
        return Action::PickUp(item.entity);
    }
    match step % 9 {
        0 => Action::Wait,
        4 => Action::Meditate,
        _ => Action::Move(Direction::ALL[(step * 5 + step / 3) % 8]),
    }
}

fn play(sim: &mut Simulation, steps: std::ops::Range<usize>) -> Vec<u64> {
    let mut hashes = Vec::new();
    for step in steps {
        let action = scripted_action(sim, step);
        sim.submit(action);
        let outcome = sim.advance_until_input();
        hashes.push(sim.state_hash());
        if outcome == AdvanceOutcome::PlayerDead {
            break;
        }
    }
    hashes
}

#[test]
fn save_and_load_preserve_the_exact_state() {
    let mut original = new_world(77);
    play(&mut original, 0..40);

    let json = original.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), original.state_hash());
    assert_eq!(loaded.zone_name(), original.zone_name());
    assert_eq!(loaded.time(), original.time());

    // Both worlds must continue identically: RNG streams resume at the same position.
    let a = play(&mut original, 40..100);
    let b = play(&mut loaded, 40..100);
    assert_eq!(a, b);
}

#[test]
fn saving_a_loaded_game_produces_the_same_file() {
    let mut original = new_world(78);
    play(&mut original, 0..25);
    let first = original.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&first).unwrap()).unwrap();
    assert_eq!(loaded.save().to_json(), first, "stable ids make saves independent of entity layout");
}

#[test]
fn replaying_the_command_log_rebuilds_the_world() {
    let mut original = new_world(79);
    play(&mut original, 0..60);
    let log = original.replay_log().unwrap().clone();
    assert!(!log.commands.is_empty());

    let mut replayed = Simulation::replay(content(), &log).unwrap();
    assert_eq!(replayed.state_hash(), original.state_hash());
    assert_eq!(replayed.replay_log().unwrap().commands, log.commands);
}

#[test]
fn replay_survives_a_save_and_load() {
    let mut original = new_world(80);
    play(&mut original, 0..20);
    let mut loaded = Simulation::load(content(), &original.save()).unwrap();
    play(&mut loaded, 20..40);
    play(&mut original, 20..40);
    let log = loaded.replay_log().unwrap().clone();
    let mut replayed = Simulation::replay(content(), &log).unwrap();
    assert_eq!(replayed.state_hash(), original.state_hash());
}

#[test]
fn equipment_inventory_and_cultivation_round_trip() {
    let mut original = new_world(81);
    let player = original.player().unwrap();
    original.submit(Action::Meditate);
    original.advance_until_input();
    let before_inv = original.inventory(player).unwrap();
    let before_cult = original.cultivation(player).unwrap();

    let mut loaded = Simulation::load(content(), &original.save()).unwrap();
    let p2 = loaded.player().unwrap();
    let after_inv = loaded.inventory(p2).unwrap();
    let names = |inv: &sim_core::InventoryView| {
        (
            inv.equipped.iter().map(|s| s.item.as_ref().map(|i| i.display_name.clone())).collect::<Vec<_>>(),
            inv.carried.iter().map(|i| (i.display_name.clone(), i.durability, i.charges)).collect::<Vec<_>>(),
        )
    };
    assert_eq!(names(&after_inv), names(&before_inv));
    assert_eq!(loaded.cultivation(p2).unwrap(), before_cult);
}

#[test]
fn save_files_round_trip_on_disk() {
    let mut sim = new_world(82);
    play(&mut sim, 0..10);
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("saves/test_save.json");
    sim.save().write_to(&path).unwrap();
    let mut loaded = Simulation::load(content(), &SaveGame::read_from(&path).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), sim.state_hash());
}

#[test]
fn bad_save_files_are_rejected_clearly() {
    let err = SaveGame::from_json("{ not json").unwrap_err();
    assert!(err.to_string().contains("corrupt"), "{err}");

    let mut sim = new_world(83);
    let mut save = sim.save();
    save.version = 999;
    let err = SaveGame::from_json(&save.to_json()).unwrap_err();
    assert!(err.to_string().contains("version 999"), "{err}");
}

#[test]
fn legacy_older_version_save_without_new_fields_loads_cleanly() {
    let mut sim = new_world(84);
    play(&mut sim, 0..12);
    let mut val: serde_json::Value = serde_json::from_str(&sim.save().to_json()).unwrap();
    let obj = val.as_object_mut().unwrap();
    obj.insert("version".to_string(), serde_json::json!(8));
    obj.remove("game_version");
    obj.remove("tutorial");
    obj.remove("celestial_diyu");
    obj.remove("ecology");
    obj.remove("quest_log");
    obj.remove("mortal_empire");

    let legacy_json = serde_json::to_string_pretty(&val).unwrap();
    let parsed = SaveGame::from_json(&legacy_json).expect("legacy save should parse");
    assert!(parsed.is_legacy_version());
    assert!(parsed.effective_game_version().contains("<=v0.5.10"));

    let mut loaded = Simulation::load(content(), &parsed).expect("legacy save should migrate into v0.5.11");
    let hashes = play(&mut loaded, 12..22);
    assert!(!hashes.is_empty());
}

#[test]
fn save_with_removed_mod_item_and_unknown_biome_migrates_gracefully() {
    let mut sim = new_world(85);
    play(&mut sim, 0..8);
    let mut save = sim.save();
    save.biome = "deleted_mod_biome_v9".to_string();
    for ent in &mut save.entities {
        if ent.item.is_some() {
            ent.item = Some("deleted_mod_sword_999".to_string());
            break;
        }
    }
    if let Some(player) = save.entities.iter_mut().find(|e| e.player) {
        player.mutations.get_or_insert_with(Default::default).0.push("nonexistent_mutation".to_string());
    }

    let mut loaded = Simulation::load(content(), &save).expect("removed mod entries should migrate cleanly");
    assert_eq!(loaded.biome().id, "river_village");
    let hashes = play(&mut loaded, 8..16);
    assert!(!hashes.is_empty());
}
