//! M2.1 portraits and profiles. Fixed seeds.

use sim_core::components::{Persona, Portrait, StableId};
use sim_core::{AdvanceOutcome, ContentRegistry, Entity, GridPos, SaveGame, Simulation, TileMap, WorldConfig};
use std::path::PathBuf;

fn mods_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods")
}

fn content() -> ContentRegistry {
    sim_core::load_mods_dir(&mods_dir()).unwrap_or_else(|e| panic!("{e}"))
}

fn room() -> TileMap {
    TileMap::from_ascii(&["############", "#..........#", "#..........#", "#..........#", "############"])
}

fn scenario(seed: u64) -> (Simulation, Entity) {
    let mut sim = Simulation::with_map(content(), seed, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);
    (sim, player)
}

#[test]
fn people_have_personas_and_portraits_beasts_do_not() {
    let (mut sim, player) = scenario(1);
    let persona = *sim.world().get::<Persona>(player).expect("the wanderer is a person");
    assert!((17..=24).contains(&persona.age), "wanderer age {}", persona.age);
    assert!(sim.world().get::<Portrait>(player).is_some());
    let moth = sim.spawn_creature("lantern_moth", GridPos::new(8, 2), false).unwrap();
    assert!(sim.world().get::<Persona>(moth).is_none());
    assert!(sim.portrait_image(moth).is_none());
}

#[test]
fn portraits_are_deterministic_and_varied() {
    let face = |seed: u64| {
        let (sim, player) = scenario(seed);
        sim.world().get::<Portrait>(player).unwrap().clone()
    };
    assert_eq!(face(5), face(5));
    let distinct: std::collections::BTreeSet<Vec<String>> = (1..=12).map(|s| face(s).parts).collect();
    assert!(distinct.len() >= 6, "only {} distinct faces in 12 seeds", distinct.len());
}

#[test]
fn composed_portraits_fill_the_canvas_and_show_deviations() {
    let (mut sim, player) = scenario(2);
    let plain = sim.portrait_image(player).unwrap();
    assert_eq!(plain.pixels.len(), (plain.size * plain.size) as usize);
    let opaque = plain.pixels.iter().filter(|p| p.is_some()).count();
    assert!(opaque > 300, "portrait has only {opaque} opaque pixels");
    sim_core::cultivation::apply_mutation(sim.world_mut(), player, "ghost_sight");
    let mutated = sim.portrait_image(player).unwrap();
    assert_ne!(plain, mutated, "the ghost-sight overlay changes the face");
}

#[test]
fn portraits_survive_save_and_load() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 9, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let player = sim.player().unwrap();
    let before = sim.portrait_image(player);
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&sim.save().to_json()).unwrap()).unwrap();
    let player = loaded.player().unwrap();
    assert_eq!(loaded.portrait_image(player), before);
}

#[test]
fn malformed_portrait_parts_are_rejected() {
    let mut sources: Vec<(String, String)> = Vec::new();
    for entry in std::fs::read_dir(mods_dir().join("core")).unwrap().flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "toml") {
            sources.push((path.display().to_string(), std::fs::read_to_string(&path).unwrap()));
        }
    }
    sources.push((
        "bad.toml".into(),
        "[[portrait_part]]\nid = \"bad_eyes\"\nslot = \"eyes\"\nx = 127\ny = 0\npixels = '''\nKK\nK\nZ.\n'''\n".into(),
    ));
    let refs: Vec<(&str, &str)> = sources.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let errors = sim_core::load_sources(&refs).unwrap_err().to_string();
    assert!(errors.contains("rows of different widths"), "{errors}");
    assert!(errors.contains("does not fit"), "{errors}");
    assert!(errors.contains("neither a role letter"), "{errors}");
}

#[test]
fn profiles_explain_relationships() {
    let (mut sim, player) = scenario(3);
    let bandit = sim.spawn_creature("jackal_bandit", GridPos::new(8, 2), false).unwrap();
    let pid = *sim.world().get::<StableId>(player).unwrap();
    let bid = *sim.world().get::<StableId>(bandit).unwrap();
    sim.remember(bid, pid, "spared my life", 30, false);

    let theirs = sim.profile(bandit).unwrap();
    assert_eq!(theirs.species, "jackal-faced bandit");
    assert!(theirs.persona.is_some() && theirs.has_portrait);
    assert_eq!(theirs.toward_player.as_ref().map(|r| r.opinion), Some(30));

    let mine = sim.profile(player).unwrap();
    assert!(mine.is_player);
    assert_eq!(mine.stage.as_deref(), Some("Mortal"));
    // The player sees nothing from their own side yet; the bandit's feelings show on theirs.
    assert!(mine.relations.is_empty());
    // Names are remembered even after the person leaves the floor.
    sim.world_mut().despawn(bandit);
    assert!(sim.known_name(bid).is_some());
}
