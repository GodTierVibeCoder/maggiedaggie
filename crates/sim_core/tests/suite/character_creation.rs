//! Deterministic character creation, backgrounds, portrait preview alignment, and save/replay.

use sim_core::components::{DisplayName, Health, InnatePhysiques, Persona, PersonalityTraits, Sex, SpiritRoot};
use sim_core::{Action, CharacterSpec, ContentRegistry, SaveGame, Simulation, WorldConfig, character_backgrounds};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn custom_character_creation_applies_stats_gear_and_matches_preview_deterministically() {
    let reg = content();
    assert!(character_backgrounds().len() >= 5);

    let spec = CharacterSpec {
        name: Some("Shen Qingqiu".to_string()),
        sex: Some(Sex::Female),
        age: Some(21),
        spirit_root: Some("heavenly_root".to_string()),
        // `cruel` is mutually exclusive with `kind`; `sociable` should be kept as the 2nd trait.
        traits: vec!["kind".to_string(), "cruel".to_string(), "sociable".to_string()],
        physique: Some("iron_bone_body".to_string()),
        portrait_seed: Some(98765),
        background: Some("fallen_clan".to_string()),
        ..Default::default()
    };

    let cfg = WorldConfig { seed: 42, character: Some(spec.clone()), ..Default::default() };
    let mut sim = Simulation::new(reg.clone(), cfg).unwrap();
    sim.advance_until_input();

    let player = sim.player().expect("player exists");
    assert_eq!(sim.world().get::<DisplayName>(player).unwrap().0, "Shen Qingqiu");
    assert_eq!(*sim.world().get::<Persona>(player).unwrap(), Persona { sex: Sex::Female, age: 21 });
    assert_eq!(sim.world().get::<SpiritRoot>(player).unwrap().0, "heavenly_root");
    assert_eq!(sim.world().get::<PersonalityTraits>(player).unwrap().0, vec!["kind", "sociable"]);
    assert_eq!(sim.world().get::<InnatePhysiques>(player).unwrap().0, vec!["iron_bone_body"]);

    // Iron Bone Body grants +8 max_hp over base wanderer 24 HP = 32 HP, filled to full on turn 0.
    let hp = sim.world().get::<Health>(player).unwrap();
    assert_eq!((hp.current, hp.max), (32, 32));

    // Fallen Clan Scion replaces rusted jian with spirit-iron jian and carries sutra + stone.
    let inv = sim.inventory(player).unwrap();
    let weapon_name = inv.weapon.map(|(n, _)| n).unwrap_or_default();
    assert!(weapon_name.contains("spirit-iron jian"), "expected spirit-iron jian, got {weapon_name}");
    assert!(inv.carried.iter().any(|i| i.display_name.contains("Weeping Jade Sutra")));
    assert_eq!(sim.wallet(player).unwrap().low_stones, 1);

    // Portrait preview RGBA must match the spawned protagonist's composed portrait under the reference palette.
    let (psize, preview) = sim_core::portrait::preview_rgba(&reg, 42, 98765, Sex::Female, 21, Some("iron_bone_body")).unwrap();
    let palette = reg.palettes.get(sim_core::content::REFERENCE_PALETTE).unwrap();
    let rendered = sim.portrait_image(player).unwrap();
    assert_eq!(rendered.size, psize);
    assert_eq!(rendered.to_rgba(&palette.colors), preview);

    // Save/load & replay round-trip cleanly.
    sim.submit(Action::Wait);
    sim.submit(Action::Meditate);
    sim.advance_until_input();

    let json = sim.save().to_json();
    // Sparse serialization keeps EntitySave compact.
    assert!(!json.contains("\"proper_name\": false"));
    let mut loaded = Simulation::load(reg.clone(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), sim.state_hash());

    let log = sim.replay_log().unwrap().clone();
    let mut replayed = Simulation::replay(reg, &log).unwrap();
    assert_eq!(replayed.state_hash(), sim.state_hash());
}
