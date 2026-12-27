//! v0.5.30 Pillar 1: Anti-Grind QoL Presets & Auto-Loot verification:
//! - Safe salvage breaks down unlocked Crude/Common junk while strictly protecting locked, curio, set, refined & unique gear
//! - AutoCollectRules always_collect_curios bypass, auto_bag_on_pickup routing, and SaveGame roundtrip
//! - Party share_healing_pills distributes spares evenly while keeping 2+ in the player's bag

use sim_core::components::{Companion, DisplayName, Inventory, ItemInstance, ItemKind, StableId};
use sim_core::content::load_mods_dir;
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
fn pillar1_safe_salvage_protects_locked_curio_set_and_refined() {
    let mut sim = make_sim(6101);
    let player = sim.player().unwrap();
    let reg = sim.content().clone();

    let give = |s: &mut Simulation, id: &str, quality: &str| {
        let e = s.spawn_item(id, GridPos::new(0, 0)).expect("spawn item");
        s.world_mut().entity_mut(e).remove::<GridPos>();
        if let Some(mut inst) = s.world_mut().get_mut::<ItemInstance>(e) {
            inst.quality = quality.to_string();
        }
        s.world_mut().get_mut::<Inventory>(player).unwrap().items.push(e);
        e
    };

    let junk = give(&mut sim, "spirit_iron_jian", "common");
    let locked_junk = give(&mut sim, "spirit_iron_jian", "crude");
    let locked_sid = sim.world().get::<StableId>(locked_junk).unwrap().0;
    sim.toggle_item_lock(locked_sid).expect("lock item");

    let curio_junk = give(&mut sim, "spirit_iron_jian", "common");
    sim_core::proc_systems::attach_procedural_curio(
        sim.world_mut(),
        curio_junk,
        99,
        "Protected Test Relic".to_string(),
    );

    let refined_junk = give(&mut sim, "spirit_iron_jian", "common");
    sim.world_mut().get_mut::<ItemInstance>(refined_junk).unwrap().refinement = 1;

    let set_id = reg
        .items
        .values()
        .find(|d| d.set_id.is_some())
        .map(|d| d.id.clone());
    let set_item = set_id.as_deref().map(|sid| give(&mut sim, sid, "common"));

    let msg = sim.salvage_unlocked_junk().expect("salvage junk");
    assert!(msg.contains("Salvaged 1"), "unexpected salvage msg: {msg}");

    let bag = sim.world().get::<Inventory>(player).unwrap().items.clone();
    assert!(!bag.contains(&junk), "common junk should be salvaged");
    assert!(bag.contains(&locked_junk), "locked junk must be kept");
    assert!(bag.contains(&curio_junk), "curio gear must be kept");
    assert!(bag.contains(&refined_junk), "refined gear must be kept");
    if let Some(si) = set_item {
        assert!(bag.contains(&si), "set piece must be kept");
    }
}

#[test]
fn pillar1_auto_collect_curio_bypass_autobag_and_save_roundtrip() {
    let mut sim = make_sim(6102);
    let player = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();

    let mut rules = sim.auto_collect_rules().clone();
    rules.min_quality = Some("legendary".to_string());
    rules.always_collect_curios = true;
    rules.auto_bag_on_pickup = true;
    sim.set_auto_collect_rules(rules);

    let curio = sim.spawn_item("spirit_iron_jian", ppos).expect("spawn curio");
    sim_core::proc_systems::attach_procedural_curio(
        sim.world_mut(),
        curio,
        777,
        "Saved Curio".to_string(),
    );
    assert!(
        sim_core::explore::passes_rules(sim.world(), sim.auto_collect_rules(), curio),
        "always_collect_curios must bypass strict quality filters"
    );

    let pouch = sim.spawn_item("storage_pouch", ppos).expect("spawn pouch");
    sim.world_mut().entity_mut(pouch).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(pouch);
    let pouch_sid = sim.world().get::<StableId>(pouch).unwrap().0;

    sim_core::items::handle_picked_up(sim.world_mut(), player, curio);
    assert_eq!(
        sim.world().get::<ItemInstance>(curio).and_then(|i| i.container_sid),
        Some(pouch_sid),
        "auto_bag_on_pickup should tuck newly picked-up curio into storage pouch"
    );

    let json = sim.save().to_json();
    let loaded = SaveGame::from_json(&json).expect("load save");
    let loaded_ac = loaded.auto_collect.expect("auto_collect persisted");
    assert!(loaded_ac.auto_bag_on_pickup);
    assert!(loaded_ac.always_collect_curios);
}

#[test]
fn pillar1_share_healing_pills_keeps_player_reserve() {
    let mut sim = make_sim(6103);
    let player = sim.player().unwrap();
    let psid = sim.world().get::<StableId>(player).unwrap().0;
    let ppos = sim.player_pos().unwrap();

    let comp = sim.spawn_creature("villager", ppos.step(sim_core::Direction::E), false).expect("spawn comp");
    sim.world_mut().entity_mut(comp).insert((
        Companion { leader: psid },
        DisplayName("Junior Li".to_string()),
    ));
    if sim.world().get::<Inventory>(comp).is_none() {
        sim.world_mut().entity_mut(comp).insert(Inventory { items: Vec::new(), capacity: 100.0 });
    }

    for _ in 0..5 {
        let pill = sim.spawn_item("minor_healing_pill", ppos).expect("pill");
        sim.world_mut().entity_mut(pill).remove::<GridPos>();
        sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(pill);
    }

    let msg = sim.companion_studio_action(0, "share_healing_pills", 0).expect("share pills");
    assert!(msg.contains("Shared 2"), "unexpected share msg: {msg}");

    let p_pills = sim.world().get::<Inventory>(player).unwrap().items.iter().filter(|&&e| {
        sim.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "minor_healing_pill")
    }).count();
    let c_pills = sim.world().get::<Inventory>(comp).unwrap().items.iter().filter(|&&e| {
        sim.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "minor_healing_pill")
    }).count();
    assert!(p_pills >= 2, "player must keep >= 2 pills");
    assert_eq!(c_pills, 2, "companion should be topped up to 2 pills");
}
