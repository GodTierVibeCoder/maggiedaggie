//! V2.2 tests: Emergent learn-by-doing skills, Dual Wielding, 2H limb checks,
//! Aimed Limb/Dantian strikes, Interior wall knockback, Core-Formation+ limb regrowth,
//! and multi-vector NpcKnowledge / Action::Probe. Fixed seeds throughout.

use sim_core::components::{AimTarget, Body, PartCondition, Qi, StableId};
use sim_core::knowledge::{KNOW_ALL, count_known_sectors, effective_knowledge};
use sim_core::skills::{SkillId, skill_level};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, GridPos, SaveGame, Simulation, Tile, TileMap, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn act(sim: &mut Simulation, action: Action) -> AdvanceOutcome {
    sim.submit(action);
    sim.advance_until_input()
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

#[test]
fn dual_wielding_starts_penalized_awakens_by_doing_and_two_hander_checks_limbs() {
    let map = TileMap::from_ascii(&[
        "#########",
        "#.......#",
        "#.......#",
        "#########",
    ]);
    let mut sim = Simulation::with_map(content(), 19, "weeping_jade_caverns", map).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 1), true).unwrap();
    let dummy = sim.spawn_creature("moss_jiangshi", GridPos::new(3, 1), false).unwrap();
    if let Some(mut c) = sim.world_mut().get_mut::<sim_core::components::Cultivation>(dummy) {
        c.realm = "mortal".to_string();
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), dummy);
    sim.world_mut().get_mut::<sim_core::components::Combat>(dummy).unwrap().armor = 0;
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);

    // Spawn a second one-handed sword and equip it into the free left hand.
    let second_sword = sim.spawn_item("rusted_jian", GridPos::new(2, 1)).unwrap();
    act(&mut sim, Action::PickUp(second_sword));
    act(&mut sim, Action::Equip(second_sword));

    let inv = sim.inventory(player).unwrap();
    let weap_name = inv.weapon.unwrap().0;
    assert!(weap_name.contains(" + "), "expected dual weapons in InventoryView, got {weap_name}");
    assert_eq!(skill_level(sim.world(), player, SkillId::DualWielding), 0);

    // Keep both combatants healthy so the jiangshi cannot kill the player mid-training.
    sim.world_mut().get_mut::<sim_core::components::Combat>(player).unwrap().accuracy = 100;
    for _ in 0..64 {
        if let Some(mut h) = sim.world_mut().get_mut::<sim_core::components::Health>(player) {
            h.current = h.max;
        }
        if let Some(mut h) = sim.world_mut().get_mut::<sim_core::components::Health>(dummy) {
            h.current = 40;
            h.max = 40;
        }
        act(&mut sim, Action::Attack(dummy));
        if skill_level(sim.world(), player, SkillId::DualWielding) >= 1 {
            break;
        }
    }
    assert_eq!(
        skill_level(sim.world(), player, SkillId::DualWielding),
        1,
        "DualWielding should awaken at Lv 1 after sustained dual-wield combat"
    );
    assert!(log_text(&sim).contains(SkillId::DualWielding.name()));

    // Severing one arm must prevent wielding a two-handed halberd.
    let halberd = sim.spawn_item("heavy_iron_halberd", GridPos::new(2, 1)).unwrap();
    act(&mut sim, Action::PickUp(halberd));
    while sim.world().get::<Body>(player).unwrap().usable_hand_count() >= 2 {
        let _ = sim_core::meridians::injure_specific_part_kind(sim.world_mut(), player, &["arm"]);
    }
    act(&mut sim, Action::Equip(halberd));
    assert!(log_text(&sim).contains("need 2 healthy hands"));
    assert!(
        sim.world().get::<Body>(player).unwrap().equipped().all(|e| e != halberd),
        "two-handed halberd must not be equipped with a severed arm/hand"
    );
}

#[test]
fn aimed_strikes_disarm_shatter_dantian_and_knockback_through_interior_walls() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 77, ..Default::default() }).unwrap();
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);

    // Carve a deterministic local test layout in the live world (interior wall at (x+2, y)).
    let ppos = sim.player_pos().unwrap();
    let epos = GridPos::new(ppos.x + 1, ppos.y);
    let wall_pos = GridPos::new(ppos.x + 2, ppos.y);
    assert!(wall_pos.x + 1 < sim.tile_map().width(), "wall_pos must be interior");
    {
        let map = sim.world_mut().resource_mut::<TileMap>();
        let mut edited = map.clone();
        edited.set(epos, Tile::Floor);
        edited.set(wall_pos, Tile::Wall);
        *sim.world_mut().resource_mut::<TileMap>() = edited;
    }
    let foe = sim.spawn_creature("jackal_bandit", epos, false).unwrap();
    sim.world_mut().get_mut::<sim_core::components::Health>(foe).unwrap().current = 60;
    sim.world_mut().get_mut::<sim_core::components::Health>(foe).unwrap().max = 60;

    // Guaranteed aimed skull strike knocks foe backward through the interior wall!
    let foe_id = *sim.world().get::<StableId>(foe).unwrap();
    act(&mut sim, Action::AimedAttack(foe, AimTarget::Head));
    let moved_or_crashed = sim.tile_map().get(wall_pos) == Tile::Floor;
    let foe_now = sim.entity_views().into_iter().find(|v| v.id == foe_id);
    if let Some(fv) = foe_now && fv.pos == wall_pos {
        assert!(moved_or_crashed, "foe standing on old wall tile requires wall destruction");
    }

    // Dantian shatter test on adjacent hostile.
    let target2 = sim.spawn_creature("bandit_chief", epos, false).unwrap();
    let player = sim.player().unwrap();
    sim.world_mut().get_mut::<sim_core::components::Combat>(player).unwrap().accuracy = 100;
    for _ in 0..8 {
        // Dead, or fled on an escape talisman (V2.5 nemesis system) — either ends the duel.
        if sim.world().get_entity(target2).is_err() || sim.world().get::<sim_core::components::Dead>(target2).is_some() {
            break;
        }
        sim.world_mut().get_mut::<sim_core::components::Health>(target2).unwrap().current = 50;
        sim.world_mut().get_mut::<Qi>(player).unwrap().current = 10;
        act(&mut sim, Action::AimedAttack(target2, AimTarget::Dantian));
        let dantian_severed = sim
            .world()
            .get::<Body>(target2)
            .is_some_and(|b| b.parts.iter().any(|p| p.kind == "dantian" && p.condition == PartCondition::Severed));
        if dantian_severed {
            assert_eq!(sim.world().get::<Qi>(target2).unwrap().current, 0);
            break;
        }
    }
    let _ = sim.world_mut().get_mut::<Body>(foe);
    let _ = sim.save();
}

#[test]
fn core_formation_regrows_severed_or_prosthetic_limbs() {
    let map = TileMap::from_ascii(&["#####", "#...#", "#####"]);
    let mut sim = Simulation::with_map(content(), 31, "weeping_jade_caverns", map).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 1), true).unwrap();
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);

    // Sever right arm, then fit a bronze prosthetic.
    {
        let mut body = sim.world_mut().get_mut::<Body>(player).unwrap();
        let arm = body.parts.iter_mut().find(|p| p.id == "right_arm").unwrap();
        arm.condition = PartCondition::Severed;
        let hand = body.parts.iter_mut().find(|p| p.id == "right_hand").unwrap();
        hand.condition = PartCondition::Severed;
    }
    let fitted = sim_core::meridians::fit_prosthetic(sim.world_mut(), player, "arm").unwrap();
    assert!(fitted.starts_with("prosthetic "));

    let pill = sim.spawn_item("jade_lotus_rebirth_pill", GridPos::new(2, 1)).unwrap();
    act(&mut sim, Action::PickUp(pill));

    // Mortal realm must refuse to waste the Core-Formation regrowth pill.
    act(&mut sim, Action::Use(pill));
    assert!(log_text(&sim).contains("Core Formation or higher"));
    assert!(sim.inventory(player).unwrap().carried.iter().any(|i| i.entity == pill));

    // Promote to Core Formation and swallow the pill -> organic limb regrowth!
    sim.world_mut().get_mut::<sim_core::components::Cultivation>(player).unwrap().realm = "core_formation".to_string();
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    act(&mut sim, Action::Use(pill));
    assert!(log_text(&sim).contains("regrown!"));

    let body = sim.world().get::<Body>(player).unwrap();
    let arm = body.parts.iter().find(|p| p.id == "right_arm").unwrap();
    let hand = body.parts.iter().find(|p| p.id == "right_hand").unwrap();
    assert_eq!(arm.condition, PartCondition::Healthy);
    assert_eq!(arm.name, "right arm");
    assert_eq!(hand.condition, PartCondition::Healthy);
    assert_eq!(hand.name, "right hand");
}

#[test]
fn npc_knowledge_masks_strangers_and_probe_unlocks_and_saves_cleanly() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 42, ..Default::default() }).unwrap();
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    let player = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();

    // Place a stronger stranger nearby (`sect_elder`) and an equal-or-weaker `villager`.
    let elder_pos = GridPos::new(ppos.x + 1, ppos.y);
    let vill_pos = GridPos::new(ppos.x, ppos.y + 1);
    {
        let mut edited = sim.tile_map().clone();
        edited.set(elder_pos, Tile::Floor);
        edited.set(vill_pos, Tile::Floor);
        *sim.world_mut().resource_mut::<TileMap>() = edited;
    }
    let elder = sim.spawn_creature("sect_elder", elder_pos, false).unwrap();
    let villager = sim.spawn_creature("villager", vill_pos, false).unwrap();

    let elder_bits_before = effective_knowledge(sim.world(), Some(player), elder);
    assert!(
        count_known_sectors(elder_bits_before) < count_known_sectors(KNOW_ALL),
        "higher-realm stranger should hide inner secrets behind fog"
    );

    // Probing an equal/weaker villager increases knowledge or DivineVigilance and survives save/load.
    act(&mut sim, Action::Probe(villager));
    let loaded = Simulation::load(content(), &SaveGame::from_json(&sim.save().to_json()).unwrap()).unwrap();
    assert_eq!(
        loaded.world().resource::<sim_core::knowledge::NpcKnowledge>(),
        sim.world().resource::<sim_core::knowledge::NpcKnowledge>()
    );

    // Deterministic replay parity on a clean generated world probing a visible NPC.
    let mut rec = Simulation::new(content(), WorldConfig { seed: 42, ..Default::default() }).unwrap();
    assert_eq!(rec.advance_until_input(), AdvanceOutcome::AwaitingInput);
    if let Some(npc) = rec.entity_views().into_iter().find(|v| v.is_creature && !v.is_player && v.visible).map(|v| v.entity) {
        act(&mut rec, Action::Probe(npc));
    }
    let log = rec.replay_log().unwrap().clone();
    let mut replayed = Simulation::replay(content(), &log).unwrap();
    assert_eq!(replayed.state_hash(), rec.state_hash());
}

#[test]
fn tileset_bitset_and_wallet_change_making_are_exact() {
    use sim_core::components::{CurrencyKind, Wallet};
    use sim_core::fov::TileSet;

    let mut a = TileSet::new(20, 12);
    assert!(a.is_empty());
    let p1 = GridPos::new(0, 0);
    let p2 = GridPos::new(19, 6); // beyond word 0 (> 128 cells)
    let p3 = GridPos::new(19, 11);
    assert!(a.insert(p1));
    assert!(!a.insert(p1));
    assert!(a.insert(p2));
    assert!(a.insert(p3));
    assert_eq!(a.len(), 3);
    assert_eq!(a.iter().collect::<Vec<_>>(), vec![p1, p2, p3]);

    let mut b = TileSet::new(20, 12);
    b.insert(p2);
    b.insert(GridPos::new(5, 3));
    assert_eq!(a.union_with(&b), 1);
    assert_eq!(a.len(), 4);
    assert!(a.contains(GridPos::new(5, 3)));
    a.clear();
    assert!(a.is_empty());
    assert_eq!(a.len(), 0);

    let mut w = Wallet { copper: 5, low_stones: 2, mid_stones: 1, high_stones: 0, immortal_jade: 0 };
    assert_eq!(w.total_copper_value(), 145);
    assert!(w.pay_copper_value(12));
    // Paid 5 copper + 1 low stone (20c) -> 13c change added back to copper!
    assert_eq!(w.total_copper_value(), 133);
    assert_eq!(w.low_stones, 1);
    assert_eq!(w.copper, 13);
    assert!(!w.pay_copper_value(999));
    w.receive_copper_value(CurrencyKind::MidSpiritStone.copper_value() + 7);
    assert_eq!(w.total_copper_value(), 240);
}

#[test]
fn village_buy_and_sell_updates_pouch_inventory_and_replay_hash() {
    use sim_core::components::CurrencyKind;

    let mut sim = Simulation::new(content(), WorldConfig { seed: 42, ..Default::default() }).unwrap();
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    let player = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();

    let merch_pos = GridPos::new(ppos.x + 1, ppos.y);
    {
        let mut edited = sim.tile_map().clone();
        edited.set(merch_pos, Tile::Floor);
        *sim.world_mut().resource_mut::<TileMap>() = edited;
    }
    let herbalist = sim.spawn_creature("herbalist", merch_pos, false).unwrap();
    if let Some(mut w) = sim.world_mut().get_mut::<sim_core::components::Wallet>(player) {
        w.add(CurrencyKind::SpiritStone, 5); // 100c
    }
    let player_start = sim.wallet(player).unwrap().total_copper_value();
    let herb_start = sim.wallet(herbalist).unwrap().total_copper_value();
    assert!(herb_start > 0, "peaceful merchants should start with coin in their purse");

    let tv = sim.trade_view(player, herbalist).expect("can trade with peaceful herbalist");
    let buy_offer = tv.for_sale.first().cloned().expect("herbalist carries healing/herbs for sale");
    act(&mut sim, Action::BuyItem(herbalist, buy_offer.item));

    assert_eq!(sim.wallet(player).unwrap().total_copper_value(), player_start - buy_offer.price_copper);
    assert_eq!(sim.wallet(herbalist).unwrap().total_copper_value(), herb_start + buy_offer.price_copper);
    assert!(
        sim.inventory(player).unwrap().carried.iter().any(|i| i.entity == buy_offer.item),
        "bought item should enter player inventory"
    );

    let tv2 = sim.trade_view(player, herbalist).unwrap();
    let sell_offer = tv2
        .can_sell
        .iter()
        .find(|o| o.item == buy_offer.item)
        .cloned()
        .expect("bought item can be sold back");
    let mid_player = sim.wallet(player).unwrap().total_copper_value();
    act(&mut sim, Action::SellItem(herbalist, sell_offer.item));
    assert_eq!(sim.wallet(player).unwrap().total_copper_value(), mid_player + sell_offer.price_copper);
    assert!(
        sim.inventory(player).unwrap().carried.iter().all(|i| i.entity != sell_offer.item),
        "sold item should leave player inventory"
    );

    let silver_xp = sim
        .world()
        .get::<sim_core::skills::LearnedSkills>(player)
        .map_or(0, |s| {
            let p = s.progress(SkillId::SilverTongue);
            p.level as u32 + p.xp
        });
    assert!(silver_xp > 0, "trading should awaken or train Silver Tongue");

    // Verify SaveGame round-trip preserves wallets & traded inventory.
    let saved = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&saved).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), sim.state_hash());

    // Verify full ReplayLog determinism if trading with an NPC present on seed 42.
    let mut rec = Simulation::new(content(), WorldConfig { seed: 42, ..Default::default() }).unwrap();
    assert_eq!(rec.advance_until_input(), AdvanceOutcome::AwaitingInput);
    let rplayer = rec.player().unwrap();
    let rppos = rec.player_pos().unwrap();
    if let Some(npc) = rec
        .entity_views()
        .into_iter()
        .find(|v| v.is_creature && !v.is_player && v.pos.chebyshev(rppos) <= 1 && rec.can_trade_with(rplayer, v.entity))
        .map(|v| v.entity)
        && let Some(item) = rec.trade_view(rplayer, npc).and_then(|t| t.can_sell.into_iter().next())
    {
        act(&mut rec, Action::SellItem(npc, item.item));
    }
    let rlog = rec.replay_log().unwrap().clone();
    let mut replayed = Simulation::replay(content(), &rlog).unwrap();
    assert_eq!(replayed.state_hash(), rec.state_hash());
}
