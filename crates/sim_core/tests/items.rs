//! Anatomy, inventory, equipment and their effect on combat. Fixed seeds throughout.

use sim_core::components::{Health, Inventory};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Entity, GridPos, Simulation, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn room() -> TileMap {
    TileMap::from_ascii(&["##########", "#........#", "#........#", "#........#", "##########"])
}

fn scenario(seed: u64) -> (Simulation, Entity) {
    let mut sim = Simulation::with_map(content(), seed, "fungal_caves", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);
    (sim, player)
}

fn act(sim: &mut Simulation, action: Action) -> AdvanceOutcome {
    sim.submit(action);
    sim.advance()
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

fn carried_names(sim: &Simulation, who: Entity) -> Vec<String> {
    sim.inventory(who).unwrap().carried.into_iter().map(|i| i.name).collect()
}

#[test]
fn wanderer_starts_with_gear_from_toml() {
    let (sim, player) = scenario(1);
    let inv = sim.inventory(player).unwrap();
    let right_hand = inv.equipped.iter().find(|s| s.part_name == "right hand").unwrap();
    assert_eq!(right_hand.item.as_ref().unwrap().name, "rusty dagger");
    assert_eq!(carried_names(&sim, player), vec!["waterskin"]);
    assert_eq!(inv.weapon.as_ref().unwrap().0, "rusty dagger");
    assert!((inv.weight - 3.0).abs() < 1e-6, "dagger 1.0 + waterskin 2.0");
    assert_eq!(inv.equipped.len(), 8, "humanoid body plan has 8 parts");
}

#[test]
fn equipment_slots_come_from_the_body() {
    let (mut sim, _player) = scenario(2);
    let fly = sim.spawn_creature("glowfly", GridPos::new(6, 2), false).unwrap();
    let club = sim.spawn_item("bone_club", GridPos::new(7, 2)).unwrap();
    let cap = sim.spawn_item("leather_cap", GridPos::new(7, 2)).unwrap();
    assert!(!sim.can_equip(fly, club), "insects have no hands");
    assert!(sim.can_equip(fly, cap), "but they do have a head");
}

#[test]
fn pick_up_and_drop_round_trip() {
    let (mut sim, player) = scenario(3);
    let here = GridPos::new(2, 2);
    let club = sim.spawn_item("bone_club", here).unwrap();

    act(&mut sim, Action::PickUp(club));
    assert_eq!(carried_names(&sim, player), vec!["waterskin", "bone club"]);
    assert!(sim.items_at(here).is_empty());
    assert_eq!(sim.time().ticks, 1, "picking up takes a turn");
    assert!(log_text(&sim).contains("You pick up the bone club."));

    act(&mut sim, Action::Drop(club));
    assert_eq!(carried_names(&sim, player), vec!["waterskin"]);
    assert_eq!(sim.items_at(here).len(), 1);
    assert!(log_text(&sim).contains("You drop the bone club."));
}

#[test]
fn items_out_of_reach_cannot_be_picked_up() {
    let (mut sim, player) = scenario(4);
    let club = sim.spawn_item("bone_club", GridPos::new(3, 2)).unwrap();
    act(&mut sim, Action::PickUp(club));
    assert_eq!(carried_names(&sim, player), vec!["waterskin"]);
    assert_eq!(sim.time().ticks, 0, "a failed pickup costs no time");
    assert!(log_text(&sim).contains("out of reach"));
}

#[test]
fn carry_capacity_limits_pickups() {
    let (mut sim, player) = scenario(5);
    let here = GridPos::new(2, 2);
    // Capacity 40; starting load 3.0; vests weigh 5.0 → seven fit (38.0), the eighth doesn't.
    let vests: Vec<Entity> = (0..8).map(|_| sim.spawn_item("hide_vest", here).unwrap()).collect();
    for vest in &vests {
        act(&mut sim, Action::PickUp(*vest));
    }
    let inv = sim.inventory(player).unwrap();
    assert_eq!(inv.carried.iter().filter(|i| i.name == "hide vest").count(), 7);
    assert!((inv.weight - 38.0).abs() < 1e-6);
    assert!(log_text(&sim).contains("too heavy"));
    assert_eq!(sim.items_at(here).len(), 1);
}

#[test]
fn equipping_fills_free_parts_then_swaps() {
    let (mut sim, player) = scenario(6);
    let here = GridPos::new(2, 2);
    let club = sim.spawn_item("bone_club", here).unwrap();
    let dagger2 = sim.spawn_item("rusty_dagger", here).unwrap();
    act(&mut sim, Action::PickUp(club));
    act(&mut sim, Action::PickUp(dagger2));

    act(&mut sim, Action::Equip(club));
    let inv = sim.inventory(player).unwrap();
    let left = inv.equipped.iter().find(|s| s.part_name == "left hand").unwrap();
    assert_eq!(left.item.as_ref().unwrap().name, "bone club", "goes to the free hand");
    assert!(log_text(&sim).contains("You wield the bone club in your left hand."));

    // Both hands full: the second dagger swaps out whatever is in the first hand.
    act(&mut sim, Action::Equip(dagger2));
    let inv = sim.inventory(player).unwrap();
    let right = inv.equipped.iter().find(|s| s.part_name == "right hand").unwrap();
    assert_eq!(right.item.as_ref().unwrap().entity, dagger2);
    assert_eq!(carried_names(&sim, player), vec!["waterskin", "rusty dagger"]);

    act(&mut sim, Action::Unequip(club));
    assert!(carried_names(&sim, player).contains(&"bone club".to_string()));
}

#[test]
fn non_equippable_items_are_refused() {
    let (mut sim, player) = scenario(7);
    let waterskin = sim.inventory(player).unwrap().carried[0].entity;
    act(&mut sim, Action::Equip(waterskin));
    assert!(log_text(&sim).contains("You can't equip the waterskin."));
    assert_eq!(sim.time().ticks, 0);
}

#[test]
fn armor_absorbs_damage() {
    let (mut sim, player) = scenario(8);
    let here = GridPos::new(2, 2);
    let vest = sim.spawn_item("hide_vest", here).unwrap();
    act(&mut sim, Action::PickUp(vest));
    act(&mut sim, Action::Equip(vest));
    assert_eq!(sim.inventory(player).unwrap().armor, 2);

    // Glowflies bite for 1-2: armor 2 stops every bite.
    sim.spawn_creature("glowfly", GridPos::new(3, 2), false).unwrap();
    for _ in 0..30 {
        act(&mut sim, Action::Wait);
    }
    assert_eq!(sim.world().get::<Health>(player).unwrap().current, 24);
    assert!(log_text(&sim).contains("glances off"), "{}", log_text(&sim));
}

#[test]
fn attacks_use_the_wielded_weapon() {
    let (mut sim, _player) = scenario(9);
    let jaw = sim.spawn_creature("snapjaw", GridPos::new(3, 2), false).unwrap();
    for _ in 0..20 {
        if sim.entity_views().iter().all(|v| v.entity != jaw) {
            break;
        }
        act(&mut sim, Action::Attack(jaw));
    }
    assert!(log_text(&sim).contains("with your rusty dagger"), "{}", log_text(&sim));
}

#[test]
fn dead_creatures_drop_their_belongings() {
    let (mut sim, _player) = scenario(10);
    let jaw_pos = GridPos::new(3, 2);
    let jaw = sim.spawn_creature("snapjaw", jaw_pos, false).unwrap();
    // Hand the snapjaw a club directly, and make it fragile.
    let club = sim.spawn_item("bone_club", GridPos::new(8, 3)).unwrap();
    {
        let world = sim.world_mut();
        world.entity_mut(club).remove::<GridPos>();
        world.get_mut::<Inventory>(jaw).unwrap().items.push(club);
        world.get_mut::<Health>(jaw).unwrap().current = 1;
    }
    for _ in 0..30 {
        if sim.entity_views().iter().all(|v| v.entity != jaw) {
            break;
        }
        act(&mut sim, Action::Attack(jaw));
    }
    assert!(sim.entity_views().iter().all(|v| v.entity != jaw), "snapjaw should be dead");
    assert!(sim.items_at(jaw_pos).iter().any(|i| i.entity == club), "its club lies where it fell");
}
