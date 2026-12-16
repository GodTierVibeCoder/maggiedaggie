//! Item grades, quality, refinement, durability and repair. Fixed seeds throughout.

use sim_core::components::{Cultivation, ItemInstance};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Entity, GridPos, Simulation, TileMap, WorldConfig};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn scenario(seed: u64) -> (Simulation, Entity) {
    let map = TileMap::from_ascii(&["##########", "#........#", "#........#", "#........#", "##########"]);
    let mut sim = Simulation::with_map(content(), seed, "weeping_jade_caverns", map).unwrap();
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

fn starting_jian(sim: &Simulation, player: Entity) -> Entity {
    let inv = sim.inventory(player).unwrap();
    inv.equipped.iter().find(|s| s.part_name == "right hand").unwrap().item.as_ref().unwrap().entity
}

fn with_instance(sim: &mut Simulation, item: Entity, f: impl FnOnce(&mut ItemInstance)) {
    let mut inst = sim.world_mut().get_mut::<ItemInstance>(item).unwrap();
    f(&mut inst);
}

#[test]
fn starting_gear_is_common_mortal_low() {
    let (sim, player) = scenario(1);
    let view = sim.item_view(starting_jian(&sim, player)).unwrap();
    assert_eq!(view.grade, Some(("Mortal".to_string(), "Low".to_string())));
    assert_eq!(view.quality.as_deref(), Some("Common"));
    assert_eq!(view.durability, Some((60, 60)));
    assert_eq!(view.display_name, "rusted jian", "common quality isn't shown in names");
    assert_eq!(view.damage.map(|d| (d.min, d.max)), Some((1, 4)));
}

#[test]
fn quality_and_refinement_scale_stats_and_names() {
    let (mut sim, player) = scenario(2);
    let jian = starting_jian(&sim, player);
    with_instance(&mut sim, jian, |i| i.quality = "masterwork".into());
    let view = sim.item_view(jian).unwrap();
    assert_eq!(view.display_name, "Masterwork rusted jian");
    assert_eq!(view.damage.map(|d| (d.min, d.max)), Some((2, 6)), "1-4 at 150%");

    with_instance(&mut sim, jian, |i| i.refinement = 2);
    let view = sim.item_view(jian).unwrap();
    assert_eq!(view.display_name, "Masterwork rusted jian +2");
    assert_eq!(view.damage.map(|d| (d.min, d.max)), Some((2, 7)), "1-4 at 170%");
}

#[test]
fn high_grade_items_need_the_realm_to_wield_fully() {
    let (mut sim, player) = scenario(3);
    let jian = starting_jian(&sim, player);
    let spirit = sim.spawn_item("spirit_iron_jian", GridPos::new(2, 2)).unwrap();
    act(&mut sim, Action::Unequip(jian));
    act(&mut sim, Action::PickUp(spirit));
    act(&mut sim, Action::Equip(spirit));

    let weapon = sim.inventory(player).unwrap().weapon.unwrap();
    assert_eq!(weapon.0, "spirit-iron jian");
    assert_eq!((weapon.1.min, weapon.1.max), (2, 5), "Spirit grade (150%) halved for a mortal: 3-7 at 75%");

    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "qi_condensation".into();
    let weapon = sim.inventory(player).unwrap().weapon.unwrap();
    assert_eq!((weapon.1.min, weapon.1.max), (5, 11), "full power at Qi Condensation: 3-7 at 150%");
    assert!(sim.describe_item(spirit).iter().any(|l| l.contains("full power from Qi Condensation")));
}

#[test]
fn weapons_wear_out_and_break() {
    let (mut sim, player) = scenario(4);
    let jian = starting_jian(&sim, player);
    with_instance(&mut sim, jian, |i| i.durability.as_mut().unwrap().current = 1);
    let bandit = sim.spawn_creature("jackal_bandit", GridPos::new(3, 2), false).unwrap();
    for _ in 0..30 {
        if sim.item_view(jian).unwrap().broken || sim.entity_views().iter().all(|v| v.entity != bandit) {
            break;
        }
        act(&mut sim, Action::Attack(bandit));
    }
    let view = sim.item_view(jian).unwrap();
    assert!(view.broken, "{}", log_text(&sim));
    assert_eq!(view.display_name, "broken rusted jian");
    assert!(log_text(&sim).contains("Your rusted jian breaks!"));
    assert!(sim.inventory(player).unwrap().weapon.is_none(), "a broken weapon no longer counts");
}

#[test]
fn armor_wears_when_struck() {
    let (mut sim, player) = scenario(5);
    let robe = sim.spawn_item("padded_robe", GridPos::new(2, 2)).unwrap();
    act(&mut sim, Action::PickUp(robe));
    act(&mut sim, Action::Equip(robe));
    sim.spawn_creature("lantern_moth", GridPos::new(3, 2), false).unwrap();
    for _ in 0..40 {
        act(&mut sim, Action::Wait);
    }
    let (cur, max) = sim.item_view(robe).unwrap().durability.unwrap();
    assert!(cur < max, "moth bites wore the robe: {cur}/{max}");
    let _ = player;
}

#[test]
fn repair_kits_restore_durability() {
    let (mut sim, player) = scenario(6);
    let jian = starting_jian(&sim, player);
    with_instance(&mut sim, jian, |i| i.durability.as_mut().unwrap().current = 0);
    assert!(sim.inventory(player).unwrap().weapon.is_none());

    let kit = sim.spawn_item("whetstone", GridPos::new(2, 2)).unwrap();
    act(&mut sim, Action::PickUp(kit));
    act(&mut sim, Action::Use(kit));
    assert_eq!(sim.item_view(jian).unwrap().durability, Some((25, 60)));
    assert!(sim.inventory(player).unwrap().weapon.is_some());
    assert!(log_text(&sim).contains("+25 durability"), "{}", log_text(&sim));
}

#[test]
fn loot_quality_is_rolled_and_deterministic() {
    let qualities = |seed: u64| {
        let mut sim = Simulation::new(content(), WorldConfig { seed, ..Default::default() }).unwrap();
        let mut found = Vec::new();
        for view in sim.entity_views().into_iter().filter(|v| !v.is_creature) {
            if let Some(q) = sim.item_view(view.entity).and_then(|i| i.quality) {
                found.push(q);
            }
        }
        found
    };
    assert_eq!(qualities(21), qualities(21));
    let all: BTreeSet<String> = (21..31).flat_map(qualities).collect();
    assert!(all.len() >= 3, "several qualities appear across worlds: {all:?}");
}
