//! Phase 1 (Storage & Container UI): World Chests, Storage Rings, Matching Deposits & Replay Determinism.

use sim_core::components::*;
use sim_core::content::{ContentRegistry, load_mods_dir};
use sim_core::furniture::{FurnitureAction, spawn_furniture};
use sim_core::grid::GridPos;
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::storage_stacking::effective_carried_weight;
use std::path::PathBuf;

fn load_core() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    load_mods_dir(&dir).expect("load mods")
}

fn spawn_test_sim(seed: u64) -> Simulation {
    Simulation::new(
        load_core(),
        WorldConfig {
            seed,
            biome: Some("river_village".to_string()),
            ..Default::default()
        },
    )
    .expect("new sim")
}

fn give_item(sim: &mut Simulation, player: sim_core::Entity, def_id: &str) -> u64 {
    let pos = sim.player_pos().unwrap_or(GridPos::new(1, 1));
    let e = sim.spawn_item(def_id, pos).expect("spawn item");
    let sid = sim.world().get::<StableId>(e).expect("sid").0;
    let _ = sim.world_mut().entity_mut(e).remove::<GridPos>();
    sim.world_mut()
        .get_mut::<Inventory>(player)
        .expect("inv")
        .items
        .push(e);
    sid
}

fn add_chest_item(sim: &mut Simulation, chest: sim_core::Entity, def_id: &str) -> u64 {
    let e = sim.spawn_item(def_id, GridPos::new(1, 1)).expect("spawn item");
    let sid = sim.world().get::<StableId>(e).expect("sid").0;
    let _ = sim.world_mut().entity_mut(e).remove::<GridPos>();
    if sim.world().get::<Inventory>(chest).is_none() {
        sim.world_mut().entity_mut(chest).insert(Inventory::default());
    }
    sim.world_mut()
        .get_mut::<Inventory>(chest)
        .expect("chest inv")
        .items
        .push(e);
    sid
}

#[test]
fn inspect_storage_trap_barrier_and_theft_boundaries() {
    let mut sim = spawn_test_sim(7101);
    let player = sim.player().expect("player");
    let ppos = sim.player_pos().expect("ppos");
    let adj = GridPos::new(ppos.x + 1, ppos.y);

    // 1. Barrier-sealed locked chest rejects InspectStorage & world_storage_view.
    let chest = spawn_furniture(
        sim.world_mut(),
        "wooden_chest",
        Some("wood"),
        adj,
        Some("azure_cloud_sect"),
        false,
        Some(ChestTrapKind::PoisonNeedle),
    )
    .expect("spawn chest");
    sim.world_mut()
        .get_mut::<PlacedFurniture>(chest)
        .expect("pf")
        .locked = true;
    let chest_sid = sim.world().get::<StableId>(chest).expect("sid").0;
    let barrier = spawn_furniture(
        sim.world_mut(),
        "vault_spirit_barrier",
        Some("spirit_jade"),
        GridPos::new(ppos.x + 2, ppos.y),
        Some("azure_cloud_sect"),
        true,
        None,
    )
    .expect("spawn barrier");
    let loot_sid = add_chest_item(&mut sim, chest, "blood_ginseng");

    assert!(sim.furniture_action(chest_sid, FurnitureAction::InspectStorage).is_err());
    assert!(sim.world_storage_view(chest_sid).is_none());

    // Despawn barrier; armed trap still blocks world_storage_view until inspected.
    sim.world_mut().despawn(barrier);
    assert!(sim.world_storage_view(chest_sid).is_none());

    // Inspecting triggers the armed trap, opens cleanly, and causes NO theft crime/rep loss.
    let hp_before = sim.world().get::<Health>(player).expect("hp").current;
    let rep_before = sim
        .reputation()
        .0
        .get("azure_cloud_sect")
        .copied()
        .unwrap_or(0);
    let open_msg = sim
        .furniture_action(chest_sid, FurnitureAction::InspectStorage)
        .expect("inspect after barrier");
    assert!(open_msg.contains("Poison-Needle") || open_msg.contains("Opened"), "got: {open_msg}");
    let hp_after = sim.world().get::<Health>(player).expect("hp").current;
    assert!(hp_after < hp_before, "armed trap should damage player on open");
    assert_eq!(
        sim.reputation()
            .0
            .get("azure_cloud_sect")
            .copied()
            .unwrap_or(0),
        rep_before,
        "peeking a faction chest must not penalize reputation"
    );

    // Now world_storage_view succeeds and still holds the item.
    let view = sim.world_storage_view(chest_sid).expect("storage view");
    assert_eq!(view.total_items, 1);

    // Withdrawing marks the item stolen_from = owner_faction.
    sim.withdraw_from_world_storage(chest_sid, loot_sid, false, None)
        .expect("withdraw");
    let stolen_tag = sim
        .world()
        .get::<Inventory>(player)
        .expect("inv")
        .items
        .iter()
        .find(|&&e| sim.world().get::<StableId>(e).is_some_and(|s| s.0 == loot_sid))
        .and_then(|&e| sim.world().get::<ItemInstance>(e))
        .and_then(|i| i.stolen_from.clone());
    assert_eq!(stolen_tag.as_deref(), Some("azure_cloud_sect"));
}

#[test]
fn world_chest_deposit_withdraw_matching_and_coin_transfers() {
    let mut sim = spawn_test_sim(7102);
    let player = sim.player().expect("player");
    let ppos = sim.player_pos().expect("ppos");
    let chest = spawn_furniture(
        sim.world_mut(),
        "wooden_chest",
        Some("wood"),
        GridPos::new(ppos.x + 1, ppos.y),
        None,
        false,
        None,
    )
    .expect("spawn chest");
    let chest_sid = sim.world().get::<StableId>(chest).expect("sid").0;

    // Seed player with 3 blood_ginseng (2 loose, 1 inside ring), 1 lingzhi, 1 locked herb, and coin.
    let ring_sid = give_item(&mut sim, player, "cosmos_storage_ring");
    let g1 = give_item(&mut sim, player, "blood_ginseng");
    let g2 = give_item(&mut sim, player, "blood_ginseng");
    let g_ring = give_item(&mut sim, player, "blood_ginseng");
    let g_locked = give_item(&mut sim, player, "blood_ginseng");
    let l1 = give_item(&mut sim, player, "lingzhi");
    sim.move_stack_to_container(g_ring, Some(ring_sid), false)
        .expect("store in ring");
    sim.toggle_item_lock(g_locked).expect("lock herb");

    // Non-empty storage ring cannot be deposited into chest.
    assert!(sim.deposit_to_world_storage(chest_sid, ring_sid, false).is_err());
    // Locked herb cannot be deposited into chest.
    assert!(sim.deposit_to_world_storage(chest_sid, g_locked, false).is_err());

    // Deposit single blood_ginseng to chest -> creates matching key.
    sim.deposit_to_world_storage(chest_sid, g1, false)
        .expect("deposit g1");
    assert_eq!(sim.world_storage_view(chest_sid).unwrap().total_items, 1);

    // Deposit matching moves g2 (loose) into chest, leaving g_ring (in ring), g_locked (locked), and l1 (non-matching).
    let dm = sim
        .deposit_matching_to_world_storage(chest_sid)
        .expect("deposit matching");
    assert!(dm.contains("1 matching"), "got: {dm}");
    let chest_items = sim.world_storage_view(chest_sid).unwrap().total_items;
    assert_eq!(chest_items, 2);

    // Ensure non-matching lingzhi is still in player pack, and g_ring stayed in ring.
    let p_items = sim.world().get::<Inventory>(player).unwrap().items.clone();
    assert!(p_items.iter().any(|&e| sim.world().get::<StableId>(e).unwrap().0 == l1));
    assert!(p_items.iter().any(|&e| sim.world().get::<StableId>(e).unwrap().0 == g_locked));
    let g_ring_cid = p_items
        .iter()
        .find(|&&e| sim.world().get::<StableId>(e).unwrap().0 == g_ring)
        .and_then(|&e| sim.world().get::<ItemInstance>(e))
        .and_then(|i| i.container_sid);
    assert_eq!(g_ring_cid, Some(ring_sid));

    // Deposit/withdraw coin (copper + low_stones).
    if sim.world().get::<Wallet>(player).is_none() {
        sim.world_mut().entity_mut(player).insert(Wallet::default());
    }
    {
        let mut pw = sim.world_mut().get_mut::<Wallet>(player).unwrap();
        pw.copper = 100;
        pw.low_stones = 5;
    }
    sim.transfer_world_storage_coin(chest_sid, 40, 2)
        .expect("deposit coin");
    let v = sim.world_storage_view(chest_sid).unwrap();
    assert_eq!((v.copper, v.low_stones), (40, 2));
    assert_eq!(sim.world().get::<Wallet>(player).unwrap().copper, 60);
    assert_eq!(sim.world().get::<Wallet>(player).unwrap().low_stones, 3);

    sim.transfer_world_storage_coin(chest_sid, -15, -1)
        .expect("withdraw coin");
    let v2 = sim.world_storage_view(chest_sid).unwrap();
    assert_eq!((v2.copper, v2.low_stones), (25, 1));

    // Take all empties items and remaining coin.
    sim.take_all_from_world_storage(chest_sid, None)
        .expect("take all");
    let v3 = sim.world_storage_view(chest_sid).unwrap();
    assert_eq!(v3.total_items, 0);
    assert_eq!((v3.copper, v3.low_stones), (0, 0));
    assert_eq!(sim.world().get::<Wallet>(player).unwrap().copper, 100);
    assert_eq!(sim.world().get::<Wallet>(player).unwrap().low_stones, 5);
    let _ = g2;
}

#[test]
fn direct_chest_to_storage_ring_and_replay_determinism() {
    let mut sim = spawn_test_sim(7103);
    let player = sim.player().expect("player");
    let ppos = sim.player_pos().expect("ppos");
    let chest = spawn_furniture(
        sim.world_mut(),
        "wooden_chest",
        Some("wood"),
        GridPos::new(ppos.x + 1, ppos.y),
        None,
        false,
        None,
    )
    .expect("spawn chest");
    let chest_sid = sim.world().get::<StableId>(chest).expect("sid").0;

    let ring_sid = give_item(&mut sim, player, "cosmos_storage_ring");
    let c1 = add_chest_item(&mut sim, chest, "raw_timber_log");
    let _c2 = add_chest_item(&mut sim, chest, "raw_timber_log");
    let p1 = give_item(&mut sim, player, "lingzhi");
    let _p2 = give_item(&mut sim, player, "lingzhi");

    // Capture baseline weight after spawning loose items, then withdraw chest stack directly into ring.
    let wt_before_move = effective_carried_weight(sim.world(), player);
    sim.move_stack_to_container(p1, Some(ring_sid), true)
        .expect("move stack into ring");
    let wt_after_move = effective_carried_weight(sim.world(), player);
    assert!(
        wt_after_move < wt_before_move,
        "moving stack into cosmos_storage_ring should reduce effective weight ({wt_before_move} -> {wt_after_move})"
    );

    // Withdraw whole timber stack from chest directly into cosmos_storage_ring.
    sim.withdraw_from_world_storage(chest_sid, c1, true, Some(ring_sid))
        .expect("withdraw directly to ring");
    assert_eq!(sim.world_storage_view(chest_sid).unwrap().total_items, 0);

    // Cannot nest a container inside another container.
    let pouch_sid = give_item(&mut sim, player, "herb_satchel");
    assert!(sim.move_stack_to_container(pouch_sid, Some(ring_sid), false).is_err());

    // Confirm both withdrawn timber logs carry container_sid == Some(ring_sid).
    let timber_in_ring = sim
        .world()
        .get::<Inventory>(player)
        .unwrap()
        .items
        .iter()
        .filter(|&&e| {
            sim.world()
                .get::<ItemKind>(e)
                .is_some_and(|k| k.0 == "raw_timber_log")
                && sim
                    .world()
                    .get::<ItemInstance>(e)
                    .is_some_and(|i| i.container_sid == Some(ring_sid))
        })
        .count();
    assert_eq!(timber_in_ring, 2);

    // Save/load round-trip determinism check (SaveGame preserves exact state & replay log).
    let saved = sim.save();
    let snap_bytes = saved.to_json();
    let parsed = sim_core::save::SaveGame::from_json(&snap_bytes).expect("deserialize");
    let mut reloaded = Simulation::load(load_core(), &parsed).expect("restore");
    let rp = reloaded.player().expect("reloaded player");
    let reloaded_timber_in_ring = reloaded
        .world()
        .get::<Inventory>(rp)
        .unwrap()
        .items
        .iter()
        .filter(|&&e| {
            reloaded
                .world()
                .get::<ItemKind>(e)
                .is_some_and(|k| k.0 == "raw_timber_log")
                && reloaded
                    .world()
                    .get::<ItemInstance>(e)
                    .is_some_and(|i| i.container_sid == Some(ring_sid))
        })
        .count();
    assert_eq!(reloaded_timber_in_ring, 2);

    // Verify all 6 new ReplayCommand variants serialize and deserialize cleanly.
    use sim_core::save::ReplayCommand;
    for cmd in [
        ReplayCommand::MoveStackToContainer { item: p1, container: Some(ring_sid), whole_stack: true },
        ReplayCommand::DepositWorldStorage { chest: chest_sid, item: p1, whole_stack: false },
        ReplayCommand::WithdrawWorldStorage { chest: chest_sid, item: c1, whole_stack: true, dest_container: Some(ring_sid) },
        ReplayCommand::DepositMatchingWorldStorage { chest: chest_sid },
        ReplayCommand::TakeAllWorldStorage { chest: chest_sid, dest_container: Some(ring_sid) },
        ReplayCommand::TransferWorldStorageCoin { chest: chest_sid, copper_delta: 25, low_stones_delta: -1 },
    ] {
        let j = serde_json::to_string(&cmd).expect("serialize replay cmd");
        let rt: ReplayCommand = serde_json::from_str(&j).expect("deserialize replay cmd");
        assert_eq!(serde_json::to_string(&rt).unwrap(), j);
    }
}
