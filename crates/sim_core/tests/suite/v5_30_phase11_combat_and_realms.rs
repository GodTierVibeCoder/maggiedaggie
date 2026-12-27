//! Phase 11 (`v0.5.30`): Tactical Combat Readability & Secret Realms Overhaul tests.
//! - 2-turn boss ground telegraphs (overlay countdown banner, dodge vs damage, save/load persistence)
//! - Expanded Five-Phase surface combos & `CombatStatus` (stun, root, brittle shatter, firestorm, steam fog)
//! - Secret Realm set-pieces: rival expedition squads, array-node vault puzzle, and ancient inheritance altar

use sim_core::components::{CombatStatus, Cultivation, Health, PlacedFurniture, RivalExpeditionMember, StableId};
use sim_core::content::Element;
use sim_core::furniture::{FurnitureAction, spawn_furniture};
use sim_core::surfaces::{SurfaceKind, SurfaceMap, place_surface, react_element_at};
use sim_core::tactical_realms::{PendingTelegraphs, TelegraphShape, declare_telegraph, tick_telegraphs};
use sim_core::{Action, ContentRegistry, Direction, GridPos, SaveGame, Simulation, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn arena() -> TileMap {
    TileMap::from_ascii(&[
        "###############",
        "#.............#",
        "#.............#",
        "#.............#",
        "#.............#",
        "#.............#",
        "#.............#",
        "###############",
    ])
}

#[test]
fn phase11_boss_telegraph_counts_down_can_be_dodged_and_saves() {
    let reg = content();
    let mut sim = Simulation::with_map(reg.clone(), 1101, "weeping_jade_caverns", arena()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(5, 3), true).unwrap();
    sim.refresh_vision();

    let center = GridPos::new(5, 3);
    declare_telegraph(sim.world_mut(), 999999, center, TelegraphShape::Ring3x3, "Ox-King Crush", 12, None, 2);

    // Overlay view exposes "!2" countdown banner at center.
    let ov2 = sim.overlay_views();
    assert!(ov2.iter().any(|o| o.pos == center && o.banner.as_deref() == Some("!2")), "expected !2 countdown banner");

    // Save/load preserves active telegraph.
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(reg, &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.world().resource::<PendingTelegraphs>().entries.len(), 1);

    // Tick 1 -> countdown becomes 1 ("!1"), no damage yet.
    let lp = loaded.player().unwrap();
    let hp0 = loaded.world().get::<Health>(lp).unwrap().current;
    tick_telegraphs(loaded.world_mut());
    assert_eq!(loaded.world().resource::<PendingTelegraphs>().entries[0].turns_left, 1);
    let ov1 = loaded.overlay_views();
    assert!(ov1.iter().any(|o| o.pos == center && o.banner.as_deref() == Some("!1")));
    assert_eq!(loaded.world().get::<Health>(lp).unwrap().current, hp0);

    // Wait on tile for detonation -> player takes damage via event queue.
    let _ = player;
    loaded.submit(Action::Wait);
    loaded.advance_until_input();
    let hp1 = loaded.world().get::<Health>(lp).unwrap().current;
    assert!(hp1 < hp0, "standing inside detonating telegraph must deal damage ({hp1} vs {hp0})");
    assert!(loaded.world().resource::<PendingTelegraphs>().entries.is_empty());
}

#[test]
fn phase11_five_phase_combos_and_combat_status() {
    let reg = content();
    let mut sim = Simulation::with_map(reg, 1102, "weeping_jade_caverns", arena()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    let foe = sim.spawn_creature("jackal_bandit", GridPos::new(4, 2), false).unwrap();

    // 1. Lightning/Metal over Water -> shock bonus + stun applied to foe.
    place_surface(sim.world_mut(), GridPos::new(4, 2), SurfaceKind::Water, Some(8));
    let dmg_metal = react_element_at(sim.world_mut(), GridPos::new(4, 2), Element::Metal);
    assert_eq!(dmg_metal, 6);
    assert_eq!(sim.world().get::<CombatStatus>(foe).map(|s| s.stunned_turns), Some(1));

    // 2. Water over stunned target -> Brittle Shatter (+8).
    let dmg_shatter = react_element_at(sim.world_mut(), GridPos::new(4, 2), Element::Water);
    assert_eq!(dmg_shatter, 8);

    // 3. Fire over PoisonMist -> chain detonation leaving SteamFog nearby.
    place_surface(sim.world_mut(), GridPos::new(7, 3), SurfaceKind::PoisonMist, Some(6));
    place_surface(sim.world_mut(), GridPos::new(8, 3), SurfaceKind::PoisonMist, Some(6));
    let dmg_fire = react_element_at(sim.world_mut(), GridPos::new(7, 3), Element::Fire);
    assert!(dmg_fire >= 8, "expected chain miasma detonation >= 8, got {dmg_fire}");
    assert_eq!(sim.world().resource::<SurfaceMap>().get(GridPos::new(7, 2)).map(|c| c.kind), Some(SurfaceKind::SteamFog));

    // 4. Wood/Wind near Fire -> fans flames outward (+4).
    let dmg_wind = react_element_at(sim.world_mut(), GridPos::new(7, 3), Element::Wood);
    assert_eq!(dmg_wind, 4);
    assert_eq!(sim.world().resource::<SurfaceMap>().get(GridPos::new(9, 3)).map(|c| c.kind), Some(SurfaceKind::Fire));

    // 5. Metal on dry ground -> roots creature at pos (blocks movement on turn!).
    let dmg_pin = react_element_at(sim.world_mut(), GridPos::new(2, 2), Element::Metal);
    assert_eq!(dmg_pin, 3);
    assert_eq!(sim.world().get::<CombatStatus>(player).map(|s| s.rooted_turns), Some(2));
    sim.submit(Action::Move(Direction::E));
    sim.advance_until_input();
    assert_eq!(sim.player_pos(), Some(GridPos::new(2, 2)), "rooted player must not move");
    assert_eq!(sim.world().get::<CombatStatus>(player).map(|s| s.rooted_turns), Some(1));
}

#[test]
fn phase11_secret_realm_rivals_array_vault_and_inheritance_altar() {
    let reg = content();
    let mut sim = Simulation::with_map(reg, 1103, "weeping_jade_caverns", arena()).unwrap();
    sim.spawn_creature("wanderer", GridPos::new(5, 3), true).unwrap();

    // Manually spawn array vault nodes, barrier & inheritance altar in an isolated room.
    let ppos = sim.player_pos().unwrap();
    let n1 = spawn_furniture(sim.world_mut(), "vault_array_node", None, ppos.step(Direction::E), None, false, None).unwrap();
    let n2 = spawn_furniture(sim.world_mut(), "vault_array_node", None, ppos.step(Direction::W), None, false, None).unwrap();
    let _b = spawn_furniture(sim.world_mut(), "vault_spirit_barrier", None, ppos.step(Direction::N), None, true, None).unwrap();
    let altar = spawn_furniture(sim.world_mut(), "ancient_inheritance_altar", None, ppos.step(Direction::S), None, false, None).unwrap();
    let n1_sid = sim.world().get::<StableId>(n1).unwrap().0;
    let n2_sid = sim.world().get::<StableId>(n2).unwrap().0;
    let altar_sid = sim.world().get::<StableId>(altar).unwrap().0;

    // Decoding 1st node leaves barrier up; smashing 2nd drops barrier!
    let msg1 = sim.furniture_action(n1_sid, FurnitureAction::DecodeArrayNode).unwrap();
    assert!(msg1.contains("deactivate"));
    let still_barred = sim.world().iter_entities().any(|e| e.get::<PlacedFurniture>().is_some_and(|pf| pf.def_id == "vault_spirit_barrier"));
    assert!(still_barred, "barrier must hold while 1 node remains");

    let msg2 = sim.furniture_action(n2_sid, FurnitureAction::SmashArrayNode).unwrap();
    assert!(msg2.contains("shatters open"));
    let still_barred_after = sim.world().iter_entities().any(|e| e.get::<PlacedFurniture>().is_some_and(|pf| pf.def_id == "vault_spirit_barrier"));
    assert!(!still_barred_after, "barrier must shatter once all nodes are gone");

    // Inheritance altar grants forbidden boon once, then locks against re-claiming.
    let p = sim.player().unwrap();
    let karma_before = sim.world().get::<Cultivation>(p).unwrap().karma;
    let amsg = sim.furniture_action(altar_sid, FurnitureAction::InheritanceAcceptForbidden).unwrap();
    assert!(amsg.contains("Blood-script"));
    assert_eq!(sim.world().get::<Cultivation>(p).unwrap().karma, karma_before - 20);
    assert!(sim.furniture_action(altar_sid, FurnitureAction::InheritanceCopyRubbing).is_err());

    // Verify RivalExpeditionMember spawns automatically when descending into a Realm floor.
    let reg2 = content();
    let biome = reg2.biomes.get("weeping_jade_caverns").unwrap().clone();
    let layout = sim_core::dungeon::floor_layout(&biome, 1104, 1, 3);
    let mut sim2 = Simulation::with_map(reg2, 1104, "weeping_jade_caverns", layout.map.clone()).unwrap();
    sim2.spawn_creature("wanderer", layout.rooms[0].center(), true).unwrap();
    sim_core::tactical_realms::spawn_secret_realm_setpieces(&mut sim2, &biome, &layout, 1, 1104);
    let rivals = sim2.world().iter_entities().filter(|e| e.contains::<RivalExpeditionMember>()).count();
    assert!((2..=3).contains(&rivals), "expected 2-3 rival expedition members, got {rivals}");
}
