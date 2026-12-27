//! V5.30 Gear Overhaul integration tests:
//! - 11 active humanoid equipment slots (including arm bracers, legs greaves, feet boots, waist, 2 rings)
//! - No free HP/Qi heal exploit on equip/unequip
//! - Accessory slots (`waist`, `ring`) immune to limb injury/severing
//! - Upper-realm `% Realm Resonance` scaling + under-realmed half-penalty
//! - 2-pc and 4-pc Sect & Dao Set Bonuses + combat procs
//! - Boss unique relic drops with provenance history
//! - Save/load state-hash determinism + legacy 8-slot body migration to 11 slots

use sim_core::components::{Body, Cultivation, Health, Inventory, ItemInstance, ItemKind, PartCondition, Qi};
use sim_core::gear::{equipped_gear_summary, item_resonance_pct};
use sim_core::items::total_armor;
use sim_core::{Action, AdvanceOutcome, ContentRegistry, GridPos, SaveGame, Simulation, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn room() -> TileMap {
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

fn act(sim: &mut Simulation, action: Action) -> AdvanceOutcome {
    sim.submit(action);
    sim.advance_until_input()
}

fn give_and_equip(sim: &mut Simulation, actor: sim_core::Entity, item_id: &str) -> sim_core::Entity {
    let pos = sim.world().get::<GridPos>(actor).copied().unwrap_or(GridPos::new(2, 2));
    let item = sim.spawn_item(item_id, pos).unwrap();
    sim.world_mut().entity_mut(item).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(actor).unwrap().items.push(item);
    act(sim, Action::Equip(item));
    item
}

#[test]
fn eleven_slots_equip_without_free_heal_and_legacy_save_migrates() {
    let mut sim = Simulation::with_map(content(), 5301, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance_until_input();

    // Put player at partial HP to verify equipping +% HP gear never grants a free heal.
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 12;
    let inv = sim.inventory(player).unwrap();
    assert_eq!(inv.equipped.len(), 11, "humanoid body plan has 11 equipment slots");

    give_and_equip(&mut sim, player, "azure_cloud_coronet");
    give_and_equip(&mut sim, player, "azure_cloud_dao_robe");
    give_and_equip(&mut sim, player, "azure_sword_bracers");
    give_and_equip(&mut sim, player, "imperial_iron_vambraces");
    give_and_equip(&mut sim, player, "vajra_bronze_greaves");
    give_and_equip(&mut sim, player, "cloud_step_boots");
    give_and_equip(&mut sim, player, "jade_clarity_pendant");
    let r1 = give_and_equip(&mut sim, player, "spirit_gathering_band");
    give_and_equip(&mut sim, player, "copper_ward_ring");

    let hp_after = sim.world().get::<Health>(player).unwrap().current;
    assert_eq!(hp_after, 12, "equipping +% HP gear must not heal current HP");

    // Verify waist and rings are intact and accessory slots hold items.
    let body = sim.world().get::<Body>(player).unwrap();
    for kind in ["head", "body", "arm", "legs", "feet", "waist", "ring"] {
        assert!(
            body.parts.iter().any(|p| p.kind == kind && p.equipped.is_some()),
            "expected slot kind `{kind}` to be equipped"
        );
    }

    // Check 4-pc Azure Cloud set active (coronet + robe + bracers + boots + pendant = 5).
    let gsum = equipped_gear_summary(sim.world(), player);
    assert!(
        gsum.active_sets.iter().any(|s| s.id == "azure_cloud_set" && s.count >= 4),
        "Azure Cloud 4-pc set should be active"
    );
    assert!(gsum.passives.contains("sword_arc"));

    // Verify save/load hash determinism.
    let h = sim.state_hash();
    let json = sim.save().to_json();
    let saved = SaveGame::from_json(&json).unwrap();
    let mut loaded = Simulation::load(content(), &saved).unwrap();
    assert_eq!(loaded.state_hash(), h);

    // Verify legacy 8-slot save migrates cleanly to 11 slots by stripping waist/ring from JSON.
    let mut val: serde_json::Value = serde_json::from_str(&json).unwrap();
    for ent in val["entities"].as_array_mut().unwrap() {
        if let Some(parts) = ent.get_mut("body").and_then(|b| b.as_array_mut()) {
            parts.retain(|p| {
                let k = p["kind"].as_str().unwrap_or("");
                k != "waist" && k != "ring"
            });
        }
    }
    let legacy_save = SaveGame::from_json(&val.to_string()).unwrap();
    let mut legacy_loaded = Simulation::load(content(), &legacy_save).unwrap();
    let lp = legacy_loaded.player().unwrap();
    let linv = legacy_loaded.inventory(lp).unwrap();
    assert_eq!(linv.equipped.len(), 11, "legacy 8-slot save should migrate to 11 slots");

    // Unequip ring works cleanly.
    act(&mut sim, Action::Unequip(r1));
    assert!(sim.world().get::<Inventory>(player).unwrap().items.contains(&r1));
}

#[test]
fn upper_realm_resonance_scales_and_underleveled_penalizes() {
    let mut sim = Simulation::with_map(content(), 5302, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance_until_input();

    let sword = give_and_equip(&mut sim, player, "haotian_celestial_jian");
    let mortal_res = item_resonance_pct(sim.world(), sword, Some(player));

    // Promote to Immortal Monarch (order 18) and compare resonance + full celestial set bonuses.
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "immortal_monarch".into();
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    let immortal_res = item_resonance_pct(sim.world(), sword, Some(player));
    assert!(
        immortal_res > mortal_res * 3 / 2,
        "immortal resonance ({immortal_res}) should far exceed under-realmed mortal resonance ({mortal_res})"
    );

    let armor_before = total_armor(sim.world(), player);
    give_and_equip(&mut sim, player, "celestial_jade_diadem");
    give_and_equip(&mut sim, player, "empyrean_cloud_armor");
    give_and_equip(&mut sim, player, "haotian_jade_seal_sash");
    let armor_after = total_armor(sim.world(), player);
    let gsum = equipped_gear_summary(sim.world(), player);

    assert!(armor_after > armor_before + 50_000, "resonance DEF scaling should be meaningful at Immortal Monarch ({armor_before} -> {armor_after})");
    assert!(gsum.weiya_pierce, "4-pc Celestial Court should grant Weiya Pierce");
    assert!(gsum.tribulation_ward_pct >= 50, "Celestial Court set + pieces should grant strong Tribulation Ward");
    assert!(gsum.passives.contains("chain_lightning"));
    assert!(sim.world().get::<Qi>(player).unwrap().max > 1_000_000);
}

#[test]
fn accessory_slots_never_sever_and_bosses_drop_unique_relics() {
    let mut sim = Simulation::with_map(content(), 5303, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance_until_input();

    // Repeated random limb injuries must never damage or sever waist/ring accessory slots.
    for _ in 0..80 {
        let _ = sim_core::meridians::injure_limb_or_meridian(sim.world_mut(), player);
    }
    let body = sim.world().get::<Body>(player).unwrap();
    for p in body.parts.iter().filter(|p| matches!(p.kind.as_str(), "waist" | "ring")) {
        assert_eq!(p.condition, PartCondition::Healthy, "accessory slot `{}` must stay Healthy", p.id);
    }

    // Slaying Jade Sovereign Haotian drops one of his signature Divine Unique relics with provenance.
    let boss_pos = GridPos::new(6, 2);
    let boss = sim.spawn_creature("jade_sovereign_haotian", boss_pos, false).unwrap();
    sim.world_mut().resource_mut::<sim_core::events::EventQueue>().push(
        sim_core::events::SimEvent::Died { entity: boss, killer: Some(player) },
    );
    sim_core::systems::process_events(sim.world_mut());

    let dropped_unique = sim
        .items_at(boss_pos)
        .into_iter()
        .any(|iv| {
            let kind = sim.world().get::<ItemKind>(iv.entity).map(|k| k.0.as_str()).unwrap_or("");
            matches!(
                kind,
                "haotian_celestial_jian" | "haotian_jade_seal_sash" | "empyrean_dao_sovereign_ring"
            ) && sim
                .world()
                .get::<ItemInstance>(iv.entity)
                .and_then(|i| i.history.as_ref())
                .is_some()
        });
    assert!(dropped_unique, "Haotian must drop a Divine Unique relic with ItemHistory provenance");
}

#[test]
fn closed_wooden_and_lattice_doors_block_fog_of_war_and_keep_sprite() {
    use sim_core::components::{Appearance, StableId};
    use sim_core::furniture::{FurnitureAction, spawn_furniture};
    use sim_core::{GridPos, Simulation, TileMap};

    let reg = content();
    for (door_def, closed_sprite) in [("wooden_door", "furn_door"), ("lattice_door", "furn_lattice_door")] {
        let map = TileMap::from_ascii(&[
            "###########",
            "#....#....#",
            "#....#....#",
            "#.........#",
            "#....#....#",
            "#....#....#",
            "###########",
        ]);
        let mut sim = Simulation::with_map(reg.clone(), 4242, "weeping_jade_caverns", map).unwrap();
        sim.spawn_creature("wanderer", GridPos::new(4, 3), true).unwrap();
        let door_pos = GridPos::new(5, 3);
        let behind = GridPos::new(7, 3);
        let de = spawn_furniture(sim.world_mut(), door_def, None, door_pos, None, false, None).unwrap();
        let dsid = sim.world().get::<StableId>(de).unwrap().0;

        sim.refresh_vision();
        assert!(sim.player_vision().visible.contains(behind), "{door_def}: open door must allow sight behind it");

        sim.furniture_action(dsid, FurnitureAction::ToggleDoor).unwrap();
        assert!(
            !sim.player_vision().visible.contains(behind),
            "{door_def}: closed door MUST block fog of war behind it"
        );
        assert_eq!(
            sim.world().get::<Appearance>(de).and_then(|a| a.sprite.as_deref()),
            Some(closed_sprite),
            "{door_def}: closing must preserve own closed sprite"
        );

        sim.furniture_action(dsid, FurnitureAction::ToggleDoor).unwrap();
        assert!(sim.player_vision().visible.contains(behind), "{door_def}: reopening must restore sight");
    }
}

#[test]
fn surface_maps_open_borders_for_seamless_edge_walking() {
    use sim_core::{Action, Direction, GridPos, Simulation, WorldConfig};

    let reg = content();
    let mut sim = Simulation::new(reg, WorldConfig { seed: 7331, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let (w, h) = (sim.tile_map().width(), sim.tile_map().height());
    // Cardinal outer edges of the starting surface village must be open and walkable.
    assert!(sim.tile_map().is_walkable(GridPos::new(w - 1, h / 2)), "east edge must be open");
    assert!(sim.tile_map().is_walkable(GridPos::new(0, h / 2)), "west edge must be open");
    let before_pos = sim.world_state().player_overworld_pos();
    // Place player right on the open east border and walk east off the map.
    let edge = GridPos::new(w - 1, h / 2);
    if let Some(p) = sim.player() {
        *sim.world_mut().get_mut::<GridPos>(p).unwrap() = edge;
    }
    sim.submit(Action::Move(Direction::E));
    sim.advance_until_input();
    let after_pos = sim.world_state().player_overworld_pos();
    assert_eq!(after_pos, (before_pos.0 + 1, before_pos.1), "walking off open east edge must seamlessly enter east overworld tile");
}

#[test]
fn multi_tile_sect_districts_are_linked_furnished_and_persistent() {
    use sim_core::world_sim::SiteKind;
    use sim_core::{Action, Direction, GridPos, Simulation, WorldConfig};

    let reg = content();
    let mut sim = Simulation::new(reg, WorldConfig { seed: 9102, ..Default::default() }).unwrap();
    sim.advance_until_input();
    // Find a multi-tile sect with at least one adjacent claimed footprint cell.
    let (sect_id, ax, ay, dx, dy) = sim
        .world_state()
        .sites
        .iter()
        .find_map(|s| {
            if s.kind != SiteKind::Sect || s.footprint.is_empty() {
                return None;
            }
            let nb = s.footprint.iter().copied().find(|&(fx, fy)| (fx - s.x).abs() + (fy - s.y).abs() == 1)?;
            Some((s.id, s.x, s.y, nb.0 - s.x, nb.1 - s.y))
        })
        .expect("expected a multi-tile sect with an adjacent footprint cell");

    sim.travel_to_site(sect_id).unwrap();
    assert_eq!(sim.world_state().active_district, None);
    let main_zone = sim.zone_name().to_string();

    // Place player on the border pointing straight toward the adjacent sect district tile.
    let (w, h) = (sim.tile_map().width(), sim.tile_map().height());
    let edge = GridPos::new(
        if dx > 0 { w - 1 } else if dx < 0 { 0 } else { w / 2 },
        if dy > 0 { h - 1 } else if dy < 0 { 0 } else { h / 2 },
    );
    let dir = match (dx, dy) {
        (1, 0) => Direction::E,
        (-1, 0) => Direction::W,
        (0, 1) => Direction::S,
        _ => Direction::N,
    };
    if let Some(p) = sim.player() {
        *sim.world_mut().get_mut::<GridPos>(p).unwrap() = edge;
    }
    let ticks_before = sim.world().resource::<sim_core::systems::GameTime>().ticks;
    sim.submit(Action::Move(dir));
    sim.advance_until_input();
    let ticks_after = sim.world().resource::<sim_core::systems::GameTime>().ticks;

    assert_eq!(sim.world_state().active_district, Some((ax + dx, ay + dy)), "must enter adjacent sect district");
    assert_eq!(sim.world_state().current_site, sect_id, "must remain inside same sect site");
    assert_ne!(sim.zone_name(), main_zone, "district must have its own distinct district ZoneName");
    assert_eq!((sim.tile_map().width(), sim.tile_map().height()), (104, 68), "district must be a full 104x68 compound");
    assert!(ticks_after - ticks_before <= 20, "strolling between sect districts should be near-instant");

    // Walk straight back across the opposite border to return to the main peak.
    let (dw, dh) = (sim.tile_map().width(), sim.tile_map().height());
    let back_edge = GridPos::new(
        if dx > 0 { 0 } else if dx < 0 { dw - 1 } else { dw / 2 },
        if dy > 0 { 0 } else if dy < 0 { dh - 1 } else { dh / 2 },
    );
    if let Some(p) = sim.player() {
        *sim.world_mut().get_mut::<GridPos>(p).unwrap() = back_edge;
    }
    sim.submit(Action::Move(dir.opposite()));
    sim.advance_until_input();
    assert_eq!(sim.world_state().active_district, None, "walking back must return to main sect anchor");
    assert_eq!(sim.zone_name(), main_zone);
}
