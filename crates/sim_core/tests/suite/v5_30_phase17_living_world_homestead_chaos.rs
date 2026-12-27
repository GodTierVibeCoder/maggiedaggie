//! Phase 17 (`v0.5.30`): Dense living flora, harvesting tool multipliers & regrowth,
//! ambient wildlife AI, homestead herb beds/koi pond/relic rack + autonomous disciple chores,
//! knockback terrain physics (doors, water/rapids, fire/bamboo), and cultivation chaos systems.

use sim_core::chaos::{
    ChaosState, appease_sword_spirit, bind_sword_spirit, catch_sentient_pill,
    deploy_lightning_rod, notify_weapon_swapped, redirect_tribulation_bolt,
    spawn_disguised_old_monster, unveil_old_monster,
};
use sim_core::components::{
    CombatStatus, Cultivation, DisguisedOldMonster, HarvestableNode, Health,
    HostileAi, Inventory, ItemKind, PlacedFurniture, SentientPill, StableId, WildlifeAi,
};
use sim_core::{ContentRegistry, GridPos, SaveGame, Simulation, Tile, TileMap, WorldConfig};
use sim_core::furniture::{
    FurnitureAction, HomesteadState, populate_resource_nodes, populate_wildlife_and_microlife,
    spawn_furniture, spawn_harvest_node, tick_harvest_node_regrowth, tick_homestead_and_chores,
    tick_wildlife_ai,
};
use sim_core::persona_stats::PersonaStats;
use sim_core::rng::SimRng;
use sim_core::sect::{ColonistAi, SectJob, SectRank, SectState};
use sim_core::surfaces::{SurfaceKind, SurfaceMap, place_surface};
use sim_core::systems::{GameTime, TICKS_PER_DAY, knockback_entity};
use sim_core::worldgen::ClimateProvince;
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn open_sim(seed: u64, w: i32, h: i32) -> Simulation {
    let mut map = TileMap::new(w, h, Tile::Floor);
    for x in 0..w {
        map.set(GridPos::new(x, 0), Tile::Wall);
        map.set(GridPos::new(x, h - 1), Tile::Wall);
    }
    for y in 0..h {
        map.set(GridPos::new(0, y), Tile::Wall);
        map.set(GridPos::new(w - 1, y), Tile::Wall);
    }
    let mut sim = Simulation::with_map(content(), seed, "market_town", map).expect("map sim");
    sim.spawn_creature("wanderer", GridPos::new(w / 2, h / 2), true)
        .expect("player");
    sim
}

fn give_item(sim: &mut Simulation, player: sim_core::Entity, id: &str) -> sim_core::Entity {
    let it = sim.spawn_item(id, GridPos::new(1, 1)).expect(id);
    if let Ok(mut e) = sim.world_mut().get_entity_mut(it) {
        e.remove::<GridPos>();
    }
    sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(it);
    it
}

#[test]
fn dense_flora_tool_bonus_and_three_day_regrowth() {
    let mut sim = open_sim(1701, 36, 28);
    let mut rng = SimRng::derive(1701, 42);
    populate_resource_nodes(&mut sim, ClimateProvince::CentralJadePlains, 48, &mut rng);
    let node_count = sim
        .world()
        .iter_entities()
        .filter(|e| e.get::<HarvestableNode>().is_some())
        .count();
    assert!(node_count >= 45, "expected dense clustered nodes, got {node_count}");

    let player = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();
    let tree = spawn_harvest_node(
        sim.world_mut(),
        "tree",
        "pine_wood",
        "raw_timber_log",
        1,
        GridPos::new(ppos.x + 1, ppos.y),
    );
    give_item(&mut sim, player, "woodcutter_axe");
    let before = sim
        .world()
        .get::<Inventory>(player)
        .unwrap()
        .items
        .iter()
        .filter(|&&it| sim.world().get::<ItemKind>(it).is_some_and(|k| k.0 == "raw_timber_log"))
        .count();
    let msg = sim.harvest_node(tree).expect("harvest with axe");
    assert!(msg.contains("Harvested"), "{msg}");
    let after = sim
        .world()
        .get::<Inventory>(player)
        .unwrap()
        .items
        .iter()
        .filter(|&&it| sim.world().get::<ItemKind>(it).is_some_and(|k| k.0 == "raw_timber_log"))
        .count();
    assert!(after - before >= 2, "woodcutter axe must add +1 guaranteed bonus yield");

    let depleted = sim.world().get::<HarvestableNode>(tree).unwrap();
    assert_eq!(depleted.remaining, 0);
    assert!(depleted.regrow_at_tick > 0);
    assert!(sim.harvest_node(tree).is_err(), "depleted node refuses harvest until regrown");

    sim.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY * 3;
    tick_harvest_node_regrowth(sim.world_mut());
    let regrown = sim.world().get::<HarvestableNode>(tree).unwrap();
    assert!(regrown.remaining >= 1, "node must regrow after 3 days");
}

#[test]
fn wildlife_spawns_flees_and_microlife_seeds_old_monster() {
    let mut sim = open_sim(1702, 42, 34);
    let mut rng = SimRng::derive(1702, 99);
    populate_wildlife_and_microlife(&mut sim, ClimateProvince::CentralJadePlains, true, &mut rng);

    let wild_count = sim
        .world()
        .iter_entities()
        .filter(|e| e.get::<WildlifeAi>().is_some())
        .count();
    assert!(wild_count >= 4, "expected at least 4 wildlife creatures, got {wild_count}");

    let monster_exists = sim
        .world()
        .iter_entities()
        .any(|e| e.get::<DisguisedOldMonster>().is_some());
    assert!(monster_exists, "settlements should seed a disguised old monster");

    let ppos = sim.player_pos().unwrap();
    let deer = sim
        .spawn_creature("spirit_deer", GridPos::new(ppos.x + 1, ppos.y), false)
        .expect("deer");
    sim.world_mut().entity_mut(deer).insert(WildlifeAi {
        kind: "spirit_deer".to_string(),
        skittish: true,
        fleeing_turns: 0,
        home_pos: Some(GridPos::new(ppos.x + 1, ppos.y)),
        graze_cooldown: 0,
    });
    sim.world_mut().resource_mut::<GameTime>().ticks = 2;
    tick_wildlife_ai(sim.world_mut());
    let new_pos = sim.world().get::<GridPos>(deer).copied().unwrap();
    assert!(new_pos.chebyshev(ppos) > 1, "skittish deer should flee from adjacent player");
}

#[test]
fn homestead_fixtures_disciple_chores_and_save_roundtrip() {
    let mut sim = open_sim(1703, 24, 20);
    let player = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();
    let bed = spawn_furniture(sim.world_mut(), "spirit_herb_bed", Some("wood"), GridPos::new(ppos.x + 1, ppos.y), None, false, None).unwrap();
    let pond = spawn_furniture(sim.world_mut(), "spirit_koi_pond", Some("spirit_jade"), GridPos::new(ppos.x - 1, ppos.y), None, false, None).unwrap();
    let rack = spawn_furniture(sim.world_mut(), "relic_display_rack", Some("ironwood"), GridPos::new(ppos.x, ppos.y + 1), None, false, None).unwrap();
    let dummy = spawn_furniture(sim.world_mut(), "sparring_dummy", Some("wood"), GridPos::new(ppos.x, ppos.y - 1), None, false, None).unwrap();
    let fire = spawn_furniture(sim.world_mut(), "roadside_campfire", Some("wood"), GridPos::new(ppos.x + 1, ppos.y + 1), None, false, None).unwrap();
    give_item(&mut sim, player, "jade_clarity_pendant");

    let bed_sid = sim.world().get::<StableId>(bed).unwrap().0;
    let pond_sid = sim.world().get::<StableId>(pond).unwrap().0;
    let rack_sid = sim.world().get::<StableId>(rack).unwrap().0;
    let dummy_sid = sim.world().get::<StableId>(dummy).unwrap().0;
    let fire_sid = sim.world().get::<StableId>(fire).unwrap().0;

    sim.world_mut().get_mut::<Health>(player).unwrap().current = 5;
    sim.world_mut().get_mut::<PersonaStats>(player).unwrap().sanity = 50;
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().heart_demon = 10;

    sim.furniture_action(bed_sid, FurnitureAction::PlantHerbBed).unwrap();
    sim.furniture_action(bed_sid, FurnitureAction::TendHerbBed).unwrap();
    sim.furniture_action(pond_sid, FurnitureAction::FeedKoiPond).unwrap();
    sim.furniture_action(rack_sid, FurnitureAction::DisplayRelic).unwrap();
    sim.furniture_action(dummy_sid, FurnitureAction::TrainAtDummy).unwrap();
    sim.furniture_action(fire_sid, FurnitureAction::RestAtCampfire).unwrap();

    let hs = sim.world().resource::<HomesteadState>();
    assert_eq!(hs.herb_plots.len(), 1);
    assert_eq!(hs.koi_harmony, 1);
    assert_eq!(hs.displayed_relics.len(), 1);
    assert_eq!(hs.sparring_sessions, 1);
    assert!(sim.world().get::<Health>(player).unwrap().current > 5);

    // Autonomous disciple tending harvests ripe plot.
    let disc = sim.spawn_creature("sect_disciple", GridPos::new(ppos.x + 2, ppos.y), false).unwrap();
    sim.world_mut().entity_mut(disc).insert(ColonistAi {
        job: SectJob::FarmHerbs,
        rank: SectRank::OuterDisciple,
        loyalty: 80,
    });
    sim.world_mut().resource_mut::<SectState>().spirit_stones = 0;
    sim.world_mut().resource_mut::<GameTime>().ticks = 120;
    tick_homestead_and_chores(sim.world_mut());
    sim.world_mut().resource_mut::<GameTime>().ticks = 240;
    tick_homestead_and_chores(sim.world_mut());
    assert!(sim.world().resource::<SectState>().spirit_stones >= 2, "farmer disciple must harvest ripe herb bed");

    let json = sim.save().to_json();
    let restored = SaveGame::from_json(&json).expect("deserialize");
    let loaded = Simulation::load(content(), &restored).expect("load");
    assert_eq!(loaded.world().resource::<HomesteadState>().koi_harmony, 1);
    assert_eq!(loaded.world().resource::<HomesteadState>().sparring_sessions, 1);
}

#[test]
fn knockback_door_smash_swift_river_and_fire_ignition() {
    let mut sim = open_sim(1704, 20, 14);
    let attacker = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();

    // 1. Closed door smash + stun.
    let victim = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x + 1, ppos.y), false).unwrap();
    let door = spawn_furniture(sim.world_mut(), "wooden_door", Some("wood"), GridPos::new(ppos.x + 2, ppos.y), None, true, None).unwrap();
    knockback_entity(sim.world_mut(), attacker, victim, 12, true);
    assert!(!sim.world().get::<PlacedFurniture>(door).unwrap().closed);
    assert_eq!(sim.world().get::<GridPos>(victim).copied(), Some(GridPos::new(ppos.x + 2, ppos.y)));
    assert!(sim.world().get::<CombatStatus>(victim).is_some_and(|cs| cs.stunned_turns >= 1));

    // 2. SwiftRiver downstream sweep.
    let river_pos = GridPos::new(ppos.x - 2, ppos.y);
    sim.world_mut().resource_mut::<sim_core::TileMap>().set(river_pos, Tile::SwiftRiver);
    let swimmer = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x - 1, ppos.y), false).unwrap();
    knockback_entity(sim.world_mut(), attacker, swimmer, 8, false);
    assert_eq!(sim.world().get::<GridPos>(swimmer).copied(), Some(GridPos::new(ppos.x - 1, ppos.y)));
    assert!(sim.world().resource::<SurfaceMap>().0.contains_key(&river_pos));

    // 3. AlcoholSpill ignition.
    let alcohol_pos = GridPos::new(ppos.x, ppos.y + 2);
    place_surface(sim.world_mut(), alcohol_pos, SurfaceKind::AlcoholSpill, Some(6));
    let drinker = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x, ppos.y + 1), false).unwrap();
    knockback_entity(sim.world_mut(), attacker, drinker, 8, false);
    assert_eq!(
        sim.world().resource::<SurfaceMap>().0.get(&alcohol_pos).map(|c| c.kind),
        Some(SurfaceKind::Fire)
    );
}

#[test]
fn chaos_systems_and_spirit_gourd_roundtrip() {
    let mut sim = open_sim(1705, 22, 18);
    let player = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();

    // 1. Sentient pill catch.
    let pill = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x + 1, ppos.y), false).unwrap();
    sim.world_mut().entity_mut(pill).insert(SentientPill {
        item_id: "captured_sentient_pill".to_string(),
        turns_left: 10,
    });
    catch_sentient_pill(sim.world_mut(), player, pill).unwrap();
    assert_eq!(sim.world().resource::<ChaosState>().pills_caught, 1);

    // 2. Jealous Sword Spirit + appease buff.
    bind_sword_spirit(sim.world_mut(), 777);
    notify_weapon_swapped(sim.world_mut(), player, 888);
    notify_weapon_swapped(sim.world_mut(), player, 999);
    notify_weapon_swapped(sim.world_mut(), player, 1001);
    assert!(sim.world().resource::<ChaosState>().sword_spirit.rebellious);
    give_item(&mut sim, player, "spirit_stone");
    give_item(&mut sim, player, "spirit_stone");
    appease_sword_spirit(sim.world_mut(), player).unwrap();
    assert!(!sim.world().resource::<ChaosState>().sword_spirit.rebellious);
    assert_eq!(sim.world().resource::<ChaosState>().sword_spirit.harmony_buff_turns, 40);

    // 3. Lightning rod tribulation redirect.
    give_item(&mut sim, player, "lightning_rod_flag");
    let enemy = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x + 2, ppos.y), false).unwrap();
    sim.world_mut().entity_mut(enemy).insert(HostileAi);
    let ehp_before = sim.world().get::<Health>(enemy).unwrap().current;
    deploy_lightning_rod(sim.world_mut(), player, ppos).unwrap();
    let rmsg = redirect_tribulation_bolt(sim.world_mut(), player, 50).unwrap();
    assert!(rmsg.contains("thunder damage"), "{rmsg}");
    assert!(sim.world().get::<Health>(enemy).unwrap().current < ehp_before);

    // 4. Disguised old monster friendly + hostile unveil.
    let m1 = spawn_disguised_old_monster(&mut sim, GridPos::new(ppos.x - 2, ppos.y)).unwrap();
    unveil_old_monster(sim.world_mut(), player, m1, true).unwrap();
    let m2 = spawn_disguised_old_monster(&mut sim, GridPos::new(ppos.x - 3, ppos.y)).unwrap();
    unveil_old_monster(sim.world_mut(), player, m2, false).unwrap();
    assert!(sim.world().get::<HostileAi>(m2).is_some());

    // 5. Spirit Gourd pocket realm enter/exit preserves outer map & Save/Load.
    let outer_zone = sim.zone_name().to_string();
    let _gourd = give_item(&mut sim, player, "spirit_gourd_item");
    sim.toggle_spirit_gourd().unwrap();
    assert!(sim.world().resource::<ChaosState>().in_spirit_gourd);
    assert_eq!(sim.zone_name(), "Jade Spirit-Gourd Realm");
    assert_eq!(sim.tile_map().width(), 24);
    assert_eq!(sim.tile_map().height(), 18);

    let json = sim.save().to_json();
    let restored = SaveGame::from_json(&json).expect("deserialize");
    let mut loaded = Simulation::load(content(), &restored).expect("load");
    assert!(loaded.world().resource::<ChaosState>().in_spirit_gourd);
    loaded.toggle_spirit_gourd().unwrap();
    assert!(!loaded.world().resource::<ChaosState>().in_spirit_gourd);
    assert_eq!(loaded.zone_name(), outer_zone);

    let _ = WorldConfig::default();
}

#[test]
fn harvestables_never_block_and_disappear_when_exhausted() {
    use sim_core::{Action, Direction};
    // 1. Surface map: harvestable does not hold BlocksMovement, player walks right over it,
    //    and exhausted node disappears from entity_views() while keeping 3-day regrowth.
    let mut sim = open_sim(1720, 28, 22);
    let ppos = sim.player_pos().unwrap();
    let node_pos = GridPos::new(ppos.x + 1, ppos.y);
    let herb = spawn_harvest_node(sim.world_mut(), "herb_patch", "lingzhi", "lingzhi", 1, node_pos);
    assert!(
        sim.world().get::<sim_core::components::BlocksMovement>(herb).is_none(),
        "harvestables must not carry BlocksMovement"
    );
    sim.submit(Action::Move(Direction::E));
    sim.advance_until_input();
    assert_eq!(sim.player_pos(), Some(node_pos), "player must walk straight onto a harvestable tile");

    sim.harvest_node(herb).expect("harvest surface herb");
    assert_eq!(sim.world().get::<HarvestableNode>(herb).unwrap().remaining, 0);
    assert!(
        !sim.entity_views().iter().any(|v| v.pos == node_pos && v.sprite.as_deref() == Some("node_herb_patch")),
        "exhausted harvestable must disappear from entity_views()"
    );
    sim.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY * 3;
    tick_harvest_node_regrowth(sim.world_mut());
    assert!(sim.world().get::<HarvestableNode>(herb).unwrap().remaining >= 1);
    assert!(
        sim.world().get::<sim_core::components::BlocksMovement>(herb).is_none(),
        "regrown harvestable must never re-add BlocksMovement"
    );

    // 2. Secret Realm map: exhausting a harvestable permanently despawns it.
    let realm_id = sim
        .content()
        .biomes
        .values()
        .find(|b| b.kind == sim_core::content::BiomeKind::Realm)
        .expect("realm biome exists")
        .id
        .clone();
    let mut rmap = TileMap::new(24, 18, Tile::Floor);
    for x in 0..24 {
        rmap.set(GridPos::new(x, 0), Tile::Wall);
        rmap.set(GridPos::new(x, 17), Tile::Wall);
    }
    for y in 0..18 {
        rmap.set(GridPos::new(0, y), Tile::Wall);
        rmap.set(GridPos::new(23, y), Tile::Wall);
    }
    let mut rsim = Simulation::with_map(content(), 1721, &realm_id, rmap).unwrap();
    rsim.spawn_creature("wanderer", GridPos::new(6, 6), true).unwrap();
    rsim.advance_until_input();
    let rp = rsim.player_pos().unwrap();
    let rnode = spawn_harvest_node(
        rsim.world_mut(),
        "ore_vein",
        "spirit_iron",
        "spirit_iron_ore",
        1,
        GridPos::new(rp.x + 1, rp.y),
    );
    rsim.harvest_node(rnode).expect("harvest realm ore vein");
    assert!(
        rsim.world().get_entity(rnode).is_err(),
        "exhausted Secret Realm harvestable must despawn completely"
    );
}

#[test]
fn secret_realm_obstacles_are_destructible_by_bump_action_and_techniques() {
    use sim_core::{Action, Direction};
    let reg = content();
    let realm_id = reg
        .biomes
        .values()
        .find(|b| b.kind == sim_core::content::BiomeKind::Realm)
        .expect("realm biome exists")
        .id
        .clone();
    let furn_id = reg
        .furniture
        .values()
        .find(|f| f.blocks_movement && f.category == sim_core::content::FurnitureCategory::Storage)
        .or_else(|| reg.furniture.values().find(|f| f.blocks_movement && !f.id.starts_with("auction_") && !f.id.starts_with("palace_") && f.category != sim_core::content::FurnitureCategory::Trapdoor))
        .expect("blocking destructible furniture exists")
        .id
        .clone();

    let mut rmap = TileMap::new(24, 18, Tile::Floor);
    for x in 0..24 {
        rmap.set(GridPos::new(x, 0), Tile::Wall);
        rmap.set(GridPos::new(x, 17), Tile::Wall);
    }
    for y in 0..18 {
        rmap.set(GridPos::new(0, y), Tile::Wall);
        rmap.set(GridPos::new(23, y), Tile::Wall);
    }
    let mut sim = Simulation::with_map(reg, 1722, &realm_id, rmap).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(6, 6), true).unwrap();
    sim.advance_until_input();
    let ppos = sim.player_pos().unwrap();

    // 1. Bump-to-smash a blocking storage prop in a Secret Realm and spill its loot.
    let prop_pos = GridPos::new(ppos.x + 1, ppos.y);
    let prop = spawn_furniture(sim.world_mut(), &furn_id, Some("wood"), prop_pos, None, false, None).unwrap();
    let loot = sim.spawn_item("spirit_stone", GridPos::new(2, 2)).unwrap();
    sim.world_mut().entity_mut(loot).remove::<GridPos>();
    sim.world_mut().entity_mut(prop).insert(Inventory { items: vec![loot], capacity: 20.0 });
    if let Some(mut pf) = sim.world_mut().get_mut::<PlacedFurniture>(prop) {
        pf.max_hp = 20;
        pf.hp = 20;
    }
    sim.submit(Action::Move(Direction::E));
    sim.advance_until_input();
    assert!(sim.world().get_entity(prop).is_err(), "bumping a blocking prop in a Secret Realm must smash it");
    assert_eq!(sim.world().get::<GridPos>(loot).copied(), Some(prop_pos), "loot must spill onto destroyed tile");
    sim.submit(Action::Move(Direction::E));
    sim.advance_until_input();
    assert_eq!(sim.player_pos(), Some(prop_pos), "player must walk straight through the cleared tile");

    // 2. Right-click FurnitureAction::SmashProp destroys an adjacent obstacle.
    let prop2_pos = GridPos::new(prop_pos.x + 1, prop_pos.y);
    let prop2 = spawn_furniture(sim.world_mut(), &furn_id, Some("wood"), prop2_pos, None, false, None).unwrap();
    let sid2 = sim.world().get::<StableId>(prop2).unwrap().0;
    if let Some(mut pf) = sim.world_mut().get_mut::<PlacedFurniture>(prop2) {
        pf.max_hp = 20;
        pf.hp = 20;
    }
    sim.furniture_action(sid2, sim_core::furniture::FurnitureAction::SmashProp).expect("SmashProp succeeds");
    assert!(sim.world().get_entity(prop2).is_err(), "SmashProp must destroy prop");

    // 3. Direct technique strike destroys a blocking prop.
    let prop3_pos = GridPos::new(prop_pos.x, prop_pos.y + 1);
    let prop3 = spawn_furniture(sim.world_mut(), &furn_id, Some("wood"), prop3_pos, None, false, None).unwrap();
    if let Some(mut pf) = sim.world_mut().get_mut::<PlacedFurniture>(prop3) {
        pf.max_hp = 20;
        pf.hp = 20;
    }
    let tech_id = sim
        .content()
        .techniques
        .get("iron_palm")
        .map(|t| t.id.clone())
        .or_else(|| {
            sim.content()
                .techniques
                .values()
                .find(|t| {
                    t.min_realm.is_none()
                        && t.meridian.is_none()
                        && matches!(t.effect, sim_core::content::TechniqueEffect::Strike | sim_core::content::TechniqueEffect::Bolt)
                })
                .map(|t| t.id.clone())
        })
        .expect("usable strike/bolt tech");
    sim.world_mut().entity_mut(player).insert(sim_core::components::Techniques(vec![tech_id]));
    if let Some(mut q) = sim.world_mut().get_mut::<sim_core::components::Qi>(player) {
        q.max = q.max.max(40);
        q.current = 40;
    }
    sim_core::cultivation::technique_usable(sim.world_mut(), player, 0, prop3_pos).expect("technique usable on prop3");
    sim_core::cultivation::handle_technique(sim.world_mut(), player, 0, prop3_pos);
    assert!(sim.world().get_entity(prop3).is_err(), "Strike/Bolt technique must destroy blocking prop");

    // 4. Protected fixture refuses destruction cleanly.
    let prot_pos = GridPos::new(prop_pos.x - 1, prop_pos.y + 1);
    let protected = sim
        .world_mut()
        .spawn((
            StableId(99_999_991),
            prot_pos,
            sim_core::components::DisplayName("Jade-Gavel Podium".into()),
            PlacedFurniture {
                def_id: "auction_gavel_podium".into(),
                material: "jade".into(),
                hp: 100,
                max_hp: 100,
                owner_faction: None,
                fee_copper: 0,
                closed: false,
                locked: false,
                concealed: false,
                trap: None,
                trap_armed: false,
                basement_id: None,
                facing: 0,
            },
        ))
        .id();
    assert!(!sim_core::furniture::is_destructible_furniture(sim.world(), protected));
    assert!(sim_core::furniture::damage_destructible_furniture(sim.world_mut(), player, protected, 999).is_err());
    assert!(sim.world().get_entity(protected).is_ok());
}
