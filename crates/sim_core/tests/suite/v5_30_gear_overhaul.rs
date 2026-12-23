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
