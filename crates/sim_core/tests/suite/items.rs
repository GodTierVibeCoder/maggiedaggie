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
    let mut sim = Simulation::with_map(content(), seed, "weeping_jade_caverns", room()).unwrap();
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
    assert_eq!(right_hand.item.as_ref().unwrap().name, "rusted jian");
    assert_eq!(carried_names(&sim, player), vec!["water gourd"]);
    assert_eq!(inv.weapon.as_ref().unwrap().0, "rusted jian");
    assert!((inv.weight - 3.0).abs() < 1e-6, "dagger 1.0 + water gourd 2.0");
    assert_eq!(inv.equipped.len(), 11, "humanoid body plan has 11 equipment slots");
}

#[test]
fn equipment_slots_come_from_the_body() {
    let (mut sim, _player) = scenario(2);
    let fly = sim.spawn_creature("lantern_moth", GridPos::new(6, 2), false).unwrap();
    let club = sim.spawn_item("notched_dao", GridPos::new(7, 2)).unwrap();
    let cap = sim.spawn_item("bamboo_hat", GridPos::new(7, 2)).unwrap();
    assert!(!sim.can_equip(fly, club), "insects have no hands");
    assert!(sim.can_equip(fly, cap), "but they do have a head");
}

#[test]
fn pick_up_and_drop_round_trip() {
    let (mut sim, player) = scenario(3);
    let here = GridPos::new(2, 2);
    let club = sim.spawn_item("notched_dao", here).unwrap();

    act(&mut sim, Action::PickUp(club));
    assert_eq!(carried_names(&sim, player), vec!["water gourd", "notched dao"]);
    assert!(sim.items_at(here).is_empty());
    assert_eq!(sim.time().ticks, 1, "picking up takes a turn");
    assert!(log_text(&sim).contains("You pick up the notched dao."));

    act(&mut sim, Action::Drop(club));
    assert_eq!(carried_names(&sim, player), vec!["water gourd"]);
    assert_eq!(sim.items_at(here).len(), 1);
    assert!(log_text(&sim).contains("You drop the notched dao."));
}

#[test]
fn items_out_of_reach_cannot_be_picked_up() {
    let (mut sim, player) = scenario(4);
    let club = sim.spawn_item("notched_dao", GridPos::new(3, 2)).unwrap();
    act(&mut sim, Action::PickUp(club));
    assert_eq!(carried_names(&sim, player), vec!["water gourd"]);
    assert_eq!(sim.time().ticks, 0, "a failed pickup costs no time");
    assert!(log_text(&sim).contains("out of reach"));
}

#[test]
fn carry_capacity_limits_pickups() {
    let (mut sim, player) = scenario(5);
    let here = GridPos::new(2, 2);
    // Capacity 40; starting load 3.0; vests weigh 5.0 → seven fit (38.0), the eighth doesn't.
    let vests: Vec<Entity> = (0..8).map(|_| sim.spawn_item("padded_robe", here).unwrap()).collect();
    for vest in &vests {
        act(&mut sim, Action::PickUp(*vest));
    }
    let inv = sim.inventory(player).unwrap();
    assert_eq!(inv.carried.iter().filter(|i| i.name == "padded robe").count(), 7);
    assert!((inv.weight - 38.0).abs() < 1e-6);
    assert!(log_text(&sim).contains("too heavy"));
    assert_eq!(sim.items_at(here).len(), 1);
}

#[test]
fn equipping_fills_free_parts_then_swaps() {
    let (mut sim, player) = scenario(6);
    let here = GridPos::new(2, 2);
    let club = sim.spawn_item("notched_dao", here).unwrap();
    let dagger2 = sim.spawn_item("rusted_jian", here).unwrap();
    act(&mut sim, Action::PickUp(club));
    act(&mut sim, Action::PickUp(dagger2));

    act(&mut sim, Action::Equip(club));
    let inv = sim.inventory(player).unwrap();
    let left = inv.equipped.iter().find(|s| s.part_name == "left hand").unwrap();
    assert_eq!(left.item.as_ref().unwrap().name, "notched dao", "goes to the free hand");
    assert!(log_text(&sim).contains("You wield the notched dao in your left hand."));

    // Both hands full: the second dagger swaps out whatever is in the first hand.
    act(&mut sim, Action::Equip(dagger2));
    let inv = sim.inventory(player).unwrap();
    let right = inv.equipped.iter().find(|s| s.part_name == "right hand").unwrap();
    assert_eq!(right.item.as_ref().unwrap().entity, dagger2);
    assert_eq!(carried_names(&sim, player), vec!["water gourd", "rusted jian"]);

    act(&mut sim, Action::Unequip(club));
    assert!(carried_names(&sim, player).contains(&"notched dao".to_string()));
}

#[test]
fn non_equippable_items_are_refused() {
    let (mut sim, player) = scenario(7);
    let gourd = sim.inventory(player).unwrap().carried[0].entity;
    act(&mut sim, Action::Equip(gourd));
    assert!(log_text(&sim).contains("You can't equip the water gourd."));
    assert_eq!(sim.time().ticks, 0);
}

#[test]
fn armor_absorbs_damage() {
    let (mut sim, player) = scenario(8);
    let here = GridPos::new(2, 2);
    let vest = sim.spawn_item("padded_robe", here).unwrap();
    act(&mut sim, Action::PickUp(vest));
    act(&mut sim, Action::Equip(vest));
    assert_eq!(sim.inventory(player).unwrap().armor, 2);

    // Glowflies bite for 1-2: armor 2 stops every bite.
    sim.spawn_creature("lantern_moth", GridPos::new(3, 2), false).unwrap();
    for _ in 0..30 {
        act(&mut sim, Action::Wait);
    }
    assert_eq!(sim.world().get::<Health>(player).unwrap().current, 24);
    assert!(log_text(&sim).contains("glances off"), "{}", log_text(&sim));
}

#[test]
fn attacks_use_the_wielded_weapon() {
    let (mut sim, _player) = scenario(9);
    let jaw = sim.spawn_creature("jackal_bandit", GridPos::new(3, 2), false).unwrap();
    for _ in 0..20 {
        if sim.entity_views().iter().all(|v| v.entity != jaw) {
            break;
        }
        act(&mut sim, Action::Attack(jaw));
    }
    assert!(log_text(&sim).contains("with your rusted jian"), "{}", log_text(&sim));
}

#[test]
fn dead_creatures_drop_their_belongings() {
    let (mut sim, _player) = scenario(10);
    let jaw_pos = GridPos::new(3, 2);
    let jaw = sim.spawn_creature("jackal_bandit", jaw_pos, false).unwrap();
    // Hand the bandit a club directly, and make it fragile.
    let club = sim.spawn_item("notched_dao", GridPos::new(8, 3)).unwrap();
    {
        let world = sim.world_mut();
        world.entity_mut(club).remove::<GridPos>();
        world.get_mut::<Inventory>(jaw).unwrap().items.push(club);
        world.get_mut::<Health>(jaw).unwrap().current = 1;
    }
    for _ in 0..30 {
        if sim.entity_views().iter().all(|v| v.entity != jaw || v.dead) {
            break;
        }
        act(&mut sim, Action::Attack(jaw));
    }
    assert!(sim.entity_views().iter().all(|v| v.entity != jaw || v.dead), "bandit should be dead");
    assert!(sim.items_at(jaw_pos).iter().any(|i| i.entity == club), "its club lies where it fell");
}

// ---------------------------------------------------------------------------
// Using and throwing
// ---------------------------------------------------------------------------

fn hp(sim: &Simulation, who: Entity) -> i32 {
    sim.world().get::<Health>(who).unwrap().current
}

fn set_hp(sim: &mut Simulation, who: Entity, value: i32) {
    sim.world_mut().get_mut::<Health>(who).unwrap().current = value;
}

#[test]
fn eating_food_heals_and_uses_it_up() {
    let (mut sim, player) = scenario(11);
    let here = GridPos::new(2, 2);
    let cap = sim.spawn_item("lingzhi", here).unwrap();
    act(&mut sim, Action::PickUp(cap));
    set_hp(&mut sim, player, 10);

    assert_eq!(sim.item_view(cap).unwrap().use_verb.as_deref(), Some("eat"));
    act(&mut sim, Action::Use(cap));
    assert_eq!(hp(&sim, player), 14, "lingzhi heals 4");
    assert!(sim.item_view(cap).is_none(), "eaten food is gone");
    assert!(log_text(&sim).contains("You eat the luminous lingzhi. Warmth spreads through your limbs. (+4 HP)"), "{}", log_text(&sim));
}

#[test]
fn healing_never_exceeds_max_hp() {
    let (mut sim, player) = scenario(12);
    let meat = sim.spawn_item("meat_bun", GridPos::new(2, 2)).unwrap();
    act(&mut sim, Action::PickUp(meat));
    set_hp(&mut sim, player, 22);
    act(&mut sim, Action::Use(meat));
    assert_eq!(hp(&sim, player), 24);
    assert!(log_text(&sim).contains("(+2 HP)"));
}

#[test]
fn drinking_uses_charges_until_empty() {
    let (mut sim, player) = scenario(13);
    let skin = sim.inventory(player).unwrap().carried[0].entity;
    assert_eq!(sim.item_view(skin).unwrap().charges, Some(3));
    assert_eq!(sim.item_view(skin).unwrap().use_verb.as_deref(), Some("drink"));
    set_hp(&mut sim, player, 10);

    for _ in 0..3 {
        act(&mut sim, Action::Use(skin));
    }
    assert_eq!(hp(&sim, player), 16, "three drams of water heal 2 each");
    assert_eq!(sim.item_view(skin).unwrap().charges, Some(0));
    let ticks = sim.time().ticks;

    act(&mut sim, Action::Use(skin));
    assert!(log_text(&sim).contains("The water gourd is empty."));
    assert_eq!(sim.time().ticks, ticks, "failing to drink costs no time");
    assert!(sim.item_view(skin).is_some(), "the empty water gourd is kept");
}

#[test]
fn unusable_items_are_refused() {
    let (mut sim, _player) = scenario(14);
    let club = sim.spawn_item("notched_dao", GridPos::new(2, 2)).unwrap();
    act(&mut sim, Action::PickUp(club));
    act(&mut sim, Action::Use(club));
    assert!(log_text(&sim).contains("You can't use the notched dao."));
}

#[test]
fn thrown_items_strike_the_first_creature_in_line() {
    let (mut sim, player) = scenario(15);
    let stone = sim.spawn_item("throwing_stone", GridPos::new(2, 2)).unwrap();
    act(&mut sim, Action::PickUp(stone));
    let jaw = sim.spawn_creature("jackal_bandit", GridPos::new(5, 2), false).unwrap();
    let name = sim.world().get::<sim_core::components::DisplayName>(jaw).unwrap().0.clone();
    sim.refresh_vision();

    // Aim past the bandit: the stone stops at it.
    act(&mut sim, Action::Throw(stone, GridPos::new(8, 2)));
    let log = log_text(&sim);
    assert!(log.contains("You throw the throwing stone."), "{log}");
    assert!(
        log.contains(&format!("hits {name}")) || log.contains(&format!("misses {name}")) || log.contains("bounces off"),
        "{log}"
    );
    let jaw_pos = sim.entity_views().into_iter().find(|v| v.entity == jaw).map(|v| v.pos).unwrap_or(GridPos::new(5, 2));
    assert!(sim.items_at(jaw_pos).iter().any(|i| i.entity == stone) || sim.items_at(GridPos::new(5, 2)).iter().any(|i| i.entity == stone));
    assert!(sim.inventory(player).unwrap().carried.iter().all(|i| i.entity != stone));
}

#[test]
fn thrown_items_land_before_walls() {
    let (mut sim, _player) = scenario(16);
    let stone = sim.spawn_item("throwing_stone", GridPos::new(2, 2)).unwrap();
    act(&mut sim, Action::PickUp(stone));
    act(&mut sim, Action::Throw(stone, GridPos::new(9, 2)));
    assert!(sim.items_at(GridPos::new(8, 2)).iter().any(|i| i.entity == stone), "stops on the last floor cell before the wall");
}

#[test]
fn throws_must_be_visible_and_in_range() {
    let map = TileMap::from_ascii(&[
        "################",
        "#.....#........#",
        "#.....#........#",
        "################",
    ]);
    let mut sim = Simulation::with_map(content(), 17, "weeping_jade_caverns", map).unwrap();
    sim.spawn_creature("wanderer", GridPos::new(1, 1), true).unwrap();
    sim.advance();
    let stone = sim.spawn_item("throwing_stone", GridPos::new(1, 1)).unwrap();
    act(&mut sim, Action::PickUp(stone));
    let ticks = sim.time().ticks;

    act(&mut sim, Action::Throw(stone, GridPos::new(14, 1)));
    assert!(log_text(&sim).contains("too far"), "{}", log_text(&sim));
    // (8, 1) is within range 7 but hidden behind the wall at x = 6.
    act(&mut sim, Action::Throw(stone, GridPos::new(8, 1)));
    assert!(log_text(&sim).contains("can't see that spot"), "{}", log_text(&sim));
    assert_eq!(sim.time().ticks, ticks, "refused throws cost no time");
}

#[test]
fn use_and_throw_are_deterministic() {
    let run = || {
        let (mut sim, player) = scenario(18);
        let stone = sim.spawn_item("throwing_stone", GridPos::new(2, 2)).unwrap();
        act(&mut sim, Action::PickUp(stone));
        sim.spawn_creature("lantern_moth", GridPos::new(6, 2), false).unwrap();
        sim.refresh_vision();
        act(&mut sim, Action::Throw(stone, GridPos::new(6, 2)));
        let skin = sim.inventory(player).unwrap().carried[0].entity;
        act(&mut sim, Action::Use(skin));
        for _ in 0..10 {
            act(&mut sim, Action::Wait);
        }
        (sim.state_hash(), log_text(&sim))
    };
    assert_eq!(run(), run());
}
