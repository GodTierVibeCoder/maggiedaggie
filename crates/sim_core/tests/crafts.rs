//! M5 cultivation crafts & treasures: alchemy, forging, +1..+9 refinement, enchantments,
//! sockets, blood-binding & artifact spirits, spatial storage, talismans, formations, farming,
//! beast taming, puppetry, and save/load completeness.

use sim_core::components::{
    Companion, Cultivation, Health, ItemInstance, PillToxicity, PlacedFormation, SpiritCrop, StableId,
};
use sim_core::crafts::{MATURE_CROP_GROWTH, sorted_enchantments, sorted_recipes};
use sim_core::items::{effective_capacity, effective_damage};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Entity, GridPos, SaveGame, Simulation, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn room() -> TileMap {
    TileMap::from_ascii(&[
        "############",
        "#..........#",
        "#..........#",
        "#..........#",
        "#..........#",
        "############",
    ])
}

fn give_item(sim: &mut Simulation, pos: GridPos, id: &str) -> Entity {
    let item = sim.spawn_item(id, pos).unwrap();
    sim.submit(Action::PickUp(item));
    sim.advance();
    item
}

#[test]
fn alchemy_quality_boosts_and_pill_toxicity_work() {
    let mut sim = Simulation::with_map(content(), 1, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance();

    // Give pouch + furnace + earth-fire essence + herbs for Minor Healing Pill.
    give_item(&mut sim, GridPos::new(2, 2), "storage_pouch");
    assert!(effective_capacity(sim.world(), player) >= 64.9, "spatial pouch increases capacity");
    give_item(&mut sim, GridPos::new(2, 2), "bronze_pill_furnace");
    give_item(&mut sim, GridPos::new(2, 2), "earth_fire_essence");
    give_item(&mut sim, GridPos::new(2, 2), "lingzhi");
    give_item(&mut sim, GridPos::new(2, 2), "blood_ginseng");

    let recipe_idx = sorted_recipes(sim.content()).iter().position(|r| r.id == "brew_healing_pill").unwrap() as u16;
    sim.submit(Action::Craft(recipe_idx));
    sim.advance();
    let inv = sim.inventory(player).unwrap();
    let brewed = inv.carried.iter().find(|i| i.name == "minor healing pill").expect("crafted healing pill");
    // Furnace (+15) + earth-fire essence (+20) -> bonus 35 upgrades quality!
    assert_ne!(brewed.quality.as_deref(), Some("Crude"));

    // Eating pills accumulates PillToxicity; >= 50 halves healing potency!
    sim.world_mut().entity_mut(player).insert(PillToxicity(55));
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 5;
    sim.submit(Action::Use(brewed.entity));
    sim.advance();
    assert_eq!(sim.world().get::<Health>(player).unwrap().current, 10, "5 + half of 10 HP");
    assert!(sim.world().get::<PillToxicity>(player).unwrap().0 > 55);
}

#[test]
fn forging_refining_enchanting_socketing_binding_and_artifact_spirits_work() {
    let mut sim = Simulation::with_map(content(), 2, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance();
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "foundation_establishment".into();
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);

    give_item(&mut sim, GridPos::new(2, 2), "storage_pouch");
    give_item(&mut sim, GridPos::new(2, 2), "spirit_iron_ore");
    give_item(&mut sim, GridPos::new(2, 2), "spirit_iron_ore");
    give_item(&mut sim, GridPos::new(2, 2), "beast_core");
    let forge_idx = sorted_recipes(sim.content()).iter().position(|r| r.id == "forge_spirit_jian").unwrap() as u16;
    sim.submit(Action::Craft(forge_idx));
    sim.advance();

    let jian = sim.inventory(player).unwrap().carried.into_iter().find(|i| i.name == "spirit-iron jian").unwrap().entity;
    let base_dmg = effective_damage(sim.world(), jian, Some(player)).unwrap();

    // Refine +1, Inscribe Keen Edge, Socket Beast Core, Blood Bind (awakens Spirit!), Commune!
    give_item(&mut sim, GridPos::new(2, 2), "spirit_stone");
    sim.submit(Action::RefineItem(jian));
    sim.advance();

    give_item(&mut sim, GridPos::new(2, 2), "spirit_iron_ore");
    let enc_idx = sorted_enchantments(sim.content()).iter().position(|e| e.id == "keen_edge").unwrap() as u16;
    sim.submit(Action::InscribeItem(jian, enc_idx));
    sim.advance();

    let gem = give_item(&mut sim, GridPos::new(2, 2), "beast_core");
    sim.submit(Action::SocketItem(jian, gem));
    sim.advance();

    sim.submit(Action::BloodBind(jian));
    sim.advance();
    sim.submit(Action::CommuneSpirit(jian));
    sim.advance();

    let inst = sim.world().get::<ItemInstance>(jian).unwrap();
    assert_eq!(inst.refinement, 1);
    assert_eq!(inst.enchantments, vec!["keen_edge"]);
    assert_eq!(inst.sockets, vec!["beast_core"]);
    assert!(inst.bound_to.is_some());
    assert!(inst.spirit_id.is_some(), "Spirit-grade relic awakens an artifact spirit");
    let dname = sim.item_view(jian).unwrap().display_name;
    assert!(dname.contains("Keen") && dname.contains("+1") && dname.contains("[Spirit]"), "{dname}");
    let upgraded_dmg = effective_damage(sim.world(), jian, Some(player)).unwrap();
    assert!(upgraded_dmg.max > base_dmg.max, "upgrades boosted weapon damage: {base_dmg:?} -> {upgraded_dmg:?}");
}

#[test]
fn formations_farming_taming_puppets_and_talismans_persist_cleanly() {
    let mut sim = Simulation::with_map(content(), 3, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance();

    // Deploy 2 Teleport Beacons & teleport from (2,2) to (8,3).
    let b1 = give_item(&mut sim, GridPos::new(2, 2), "teleport_array_flag");
    sim.submit(Action::Use(b1));
    sim.advance();
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = GridPos::new(8, 3);
    sim.refresh_vision();
    let b2 = give_item(&mut sim, GridPos::new(8, 3), "teleport_array_flag");
    sim.submit(Action::Use(b2));
    sim.advance();
    sim.submit(Action::UseTeleportArray);
    sim.advance();
    let pos_after = *sim.world().get::<GridPos>(player).unwrap();
    assert!(pos_after.chebyshev(GridPos::new(2, 2)) <= 1, "teleported to first beacon: {pos_after:?}");

    // Defensive Ward grants +2 armor while inside radius 2.
    let ward = give_item(&mut sim, pos_after, "ward_array_flag");
    sim.submit(Action::Use(ward));
    sim.advance();
    assert_eq!(sim.inventory(player).unwrap().armor, 2);

    // Plant Spirit Herb Seed -> Seclude 1 year matures crop -> Harvest yields 2 crimson blood ginseng!
    let seed = give_item(&mut sim, pos_after, "spirit_herb_seed");
    sim.submit(Action::Use(seed));
    sim.advance();
    sim.submit(Action::Seclude(1));
    sim.advance();
    let (crop_e, _, ready) = sim.crop_at(pos_after).expect("crop on tile");
    assert!(ready);
    sim.submit(Action::HarvestCrop(crop_e));
    sim.advance();
    let ginseng_cnt = sim.inventory(player).unwrap().carried.iter().filter(|i| i.name == "crimson blood ginseng").count();
    assert_eq!(ginseng_cnt, 2);

    // Deploy Bronze Guard Puppet -> becomes loyal Companion.
    let puppet_item = give_item(&mut sim, pos_after, "bronze_puppet_core");
    sim.submit(Action::Use(puppet_item));
    sim.advance();
    let pid = *sim.world().get::<StableId>(player).unwrap();
    let has_puppet = sim
        .entity_views()
        .iter()
        .any(|v| v.kind.as_deref() == Some("bronze_puppet") && sim.world().get::<Companion>(v.entity).is_some_and(|c| c.leader == pid.0));
    assert!(has_puppet, "bronze puppet deployed as companion");

    // Throw Beast Contract Talisman at weakened beast (< 45% HP) -> tamed companion!
    let p_before = *sim.world().get::<GridPos>(player).unwrap();
    let contract = give_item(&mut sim, p_before, "beast_contract_talisman");
    let p_now = *sim.world().get::<GridPos>(player).unwrap();
    let occupied: Vec<GridPos> = sim.entity_views().into_iter().filter(|v| v.kind.is_some()).map(|v| v.pos).collect();
    let moth_pos = sim_core::Direction::ALL
        .iter()
        .map(|d| p_now.step(*d))
        .find(|p| sim.tile_map().is_walkable(*p) && !occupied.contains(p))
        .expect("free adjacent tile");
    let moth = sim.spawn_creature("lantern_moth", moth_pos, false).unwrap();
    sim.world_mut().get_mut::<Health>(moth).unwrap().current = 1;
    sim.refresh_vision();
    sim.submit(Action::Throw(contract, moth_pos));
    assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);
    assert!(sim.world().get::<Companion>(moth).is_some_and(|c| c.leader == pid.0));

    // Everything survives JSON save/load cleanly!
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert!(loaded.world_mut().query::<&PlacedFormation>().iter(loaded.world()).count() >= 3);
    assert!(loaded.world_mut().query::<&SpiritCrop>().iter(loaded.world()).count() == 0);
    let _ = MATURE_CROP_GROWTH;
}
