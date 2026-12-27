//! Phase 20B (`v0.5.30`): Deep Evolution Loops & Lineages for all 6 non-human races.

use sim_core::components::{
    Combat, Corpse, Cultivation, CurrencyKind, Dead, Health, HostileAi, Inventory, Qi, StableId,
    Techniques, Wallet,
};
use sim_core::save::SaveGame;
use sim_core::species::{
    AutomatonModule, JiangshiRank, NonHumanState, PlantRingRank, PlayableSpecies, YaoLineage,
    racial_skill_id,
};
use sim_core::world_depth::tick_world_depth_day;
use sim_core::{ContentRegistry, GridPos, Simulation, Tile, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn race_sim(seed: u64, sp: PlayableSpecies) -> Simulation {
    let mut map = TileMap::new(24, 18, Tile::Floor);
    for x in 0..24 {
        map.set(GridPos::new(x, 0), Tile::Wall);
        map.set(GridPos::new(x, 17), Tile::Wall);
    }
    for y in 0..18 {
        map.set(GridPos::new(0, y), Tile::Wall);
        map.set(GridPos::new(23, y), Tile::Wall);
    }
    let mut sim = Simulation::with_map(content(), seed, "market_town", map).expect("sim");
    let p = sim.spawn_creature("wanderer", GridPos::new(10, 9), true).expect("player");
    {
        let w = sim.world_mut();
        w.entity_mut(p).insert(NonHumanState::new(sp));
        w.get_mut::<Cultivation>(p).unwrap().realm = "core_formation".into();
        w.get_mut::<Health>(p).unwrap().max = 100;
        w.get_mut::<Health>(p).unwrap().current = 100;
        w.get_mut::<Qi>(p).unwrap().max = 80;
        w.get_mut::<Qi>(p).unwrap().current = 80;
        w.get_mut::<Wallet>(p).unwrap().add(CurrencyKind::SpiritStone, 10);
    }
    sim.refresh_vision();
    sim
}

#[test]
fn yao_lineage_huaxing_tribulation_and_beast_parley() {
    let mut sim = race_sim(20201, PlayableSpecies::SpiritBeast);
    sim.select_yao_lineage(YaoLineage::FloodDragon).expect("lineage");
    assert_eq!(sim.non_human_state().unwrap().yao_lineage, YaoLineage::FloodDragon);
    sim.attempt_huaxing_tribulation().expect("huaxing tribulation");
    assert!(sim.non_human_state().unwrap().huaxing_tribulation_cleared);
    assert!(sim.non_human_state().unwrap().human_form);
    sim.bind_racial_hotbar_skill().expect("bind yao skill");
    let p = sim.player().unwrap();
    assert!(sim.world().get::<Techniques>(p).unwrap().0.contains(&racial_skill_id(PlayableSpecies::SpiritBeast).unwrap().to_string()));

    let beast = sim.spawn_creature("lantern_moth", GridPos::new(12, 9), false).expect("beast");
    sim.world_mut().entity_mut(beast).insert((sim_core::components::Faction("beasts".into()), HostileAi));
    sim.parley_wild_beasts().expect("parley");
    assert!(sim.world().get::<HostileAi>(beast).is_none());
}

#[test]
fn plant_spirit_shrine_incense_rings_vines_spores_and_seed_clone() {
    let mut sim = race_sim(20202, PlayableSpecies::PlantSpirit);
    sim.claim_plant_shrine().expect("claim shrine");
    assert!(sim.non_human_state().unwrap().shrine_claimed);
    // Daily incense harvest respects 1-day cooldown (+4/day passive tick).
    let next_day = |sim: &mut Simulation| {
        sim.world_mut().resource_mut::<sim_core::systems::GameTime>().ticks += sim_core::systems::TICKS_PER_DAY;
    };
    tick_world_depth_day(sim.world_mut(), 2);
    next_day(&mut sim);
    sim.claim_plant_shrine().expect("bonus incense");
    next_day(&mut sim);
    sim.claim_plant_shrine().expect("bonus incense 2");
    next_day(&mut sim);
    sim.claim_plant_shrine().expect("bonus incense 3");
    assert!(sim.non_human_state().unwrap().shrine_incense >= 25);
    sim.ascend_plant_ring().expect("century ring");
    assert_eq!(sim.non_human_state().unwrap().plant_ring, PlantRingRank::CenturySpirit);

    next_day(&mut sim);
    sim.claim_plant_shrine().expect("inc");
    next_day(&mut sim);
    sim.claim_plant_shrine().expect("inc");
    next_day(&mut sim);
    sim.claim_plant_shrine().expect("inc");
    sim.plant_seed_clone().expect("plant seed");
    assert!(sim.non_human_state().unwrap().seed_clone_pos.is_some());
    let p = sim.player().unwrap();
    sim.world_mut().get_mut::<Health>(p).unwrap().current = 10;
    sim.trigger_seed_clone_revive().expect("seed revive");
    assert!(sim.world().get::<Health>(p).unwrap().current >= 50);

    let foe = sim.spawn_creature("moss_jiangshi", GridPos::new(12, 9), false).expect("foe");
    sim.world_mut().entity_mut(foe).insert(HostileAi);
    sim.cast_plant_vine_snare().expect("vine snare");
    sim.cast_plant_spore_cloud().expect("spore cloud");
}

#[test]
fn jiangshi_blood_qi_evolution_ranks_and_corpse_thralls() {
    let mut sim = race_sim(20203, PlayableSpecies::YinGhost);
    for (idx, dx) in [1, -1].iter().enumerate() {
        sim.world_mut().spawn((
            StableId(980_000 + idx as u64),
            GridPos::new(10 + dx, 9),
            Dead,
            Corpse { decay_ticks: 0, harvested: 0 },
        ));
    }
    sim.feed_blood_qi().expect("feed 1");
    sim.feed_blood_qi().expect("feed 2");
    assert!(sim.non_human_state().unwrap().blood_qi >= 50);
    sim.evolve_jiangshi_rank().expect("black hair");
    assert_eq!(sim.non_human_state().unwrap().jiangshi_rank, JiangshiRank::BlackHair);

    sim.world_mut().spawn((
        StableId(980_009),
        GridPos::new(10, 10),
        Dead,
        Corpse { decay_ticks: 0, harvested: 0 },
    ));
    sim.raise_corpse_thrall().expect("raise thrall");
    assert_eq!(sim.non_human_state().unwrap().corpse_thrall_sids.len(), 1);
}

#[test]
fn automaton_modules_overclock_cannon_and_ore_repair() {
    let mut sim = race_sim(20204, PlayableSpecies::BronzeAutomaton);
    let p = sim.player().unwrap();
    let spd_base = sim.world().get::<sim_core::components::Energy>(p).unwrap().speed;
    sim.install_automaton_module(AutomatonModule::SteamOverclock).expect("steam");
    sim.install_automaton_module(AutomatonModule::ChestSpiritCannon).expect("cannon");
    sim.install_automaton_module(AutomatonModule::RunePlating).expect("plating");
    sim.stoke_chest_furnace_from_pouch().expect("stoke");
    sim.activate_steam_overclock().expect("overclock");
    assert!(sim.non_human_state().unwrap().overclock_turns > 0);
    assert!(sim.world().get::<sim_core::components::Energy>(p).unwrap().speed > spd_base);

    let foe = sim.spawn_creature("moss_jiangshi", GridPos::new(13, 9), false).expect("foe");
    sim.world_mut().entity_mut(foe).insert(HostileAi);
    let hp_before = sim.world().get::<Health>(foe).unwrap().current;
    sim.fire_chest_cannon().expect("fire cannon");
    assert!(sim.world().get::<Health>(foe).unwrap().current < hp_before);

    let ore = sim.spawn_item("spirit_iron_ore", GridPos::new(10, 9)).expect("ore");
    sim.world_mut().entity_mut(ore).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(p).unwrap().items.push(ore);
    sim.world_mut().get_mut::<Health>(p).unwrap().current = 20;
    sim.repair_chassis_ore().expect("repair");
    assert!(sim.world().get::<Health>(p).unwrap().current > 20);
}

#[test]
fn sword_spirit_self_quench_inscriptions_and_clones() {
    let mut sim = race_sim(20205, PlayableSpecies::SwordSpirit);
    let p = sim.player().unwrap();
    sim.world_mut().get_mut::<NonHumanState>(p).unwrap().metal_absorbed = 45;
    let dmg_before = sim.world().get::<Combat>(p).unwrap().damage.min;
    sim.self_quench_blade().expect("quench");
    assert_eq!(sim.non_human_state().unwrap().blade_tier, 2);
    sim.carve_self_inscription("thunder_edge").expect("etch");
    assert!(sim.world().get::<Combat>(p).unwrap().damage.min >= dmg_before);

    let foe = sim.spawn_creature("moss_jiangshi", GridPos::new(12, 9), false).expect("foe");
    sim.world_mut().entity_mut(foe).insert(HostileAi);
    let hp_before = sim.world().get::<Health>(foe).unwrap().current;
    sim.project_thousand_sword_clones().expect("clones");
    assert!(sim.world().get::<Health>(foe).unwrap().current < hp_before);
}

#[test]
fn heart_demon_live_host_whisper_and_evolution_save_roundtrip() {
    let mut sim = race_sim(20206, PlayableSpecies::HeartDemon);
    sim.anchor_live_host().expect("anchor host");
    sim.tempt_live_host().expect("tempt host");
    assert_eq!(sim.non_human_state().unwrap().host_temptations_done, 1);
    let foe = sim.spawn_creature("moss_jiangshi", GridPos::new(12, 9), false).expect("foe");
    sim.world_mut().entity_mut(foe).insert(HostileAi);
    sim.cast_mass_whisper_aura().expect("mass whisper");
    sim.bind_racial_hotbar_skill().expect("bind xinmo skill");

    let json = sim.save().to_json();
    let restored = SaveGame::from_json(&json).expect("deser");
    let loaded = Simulation::load(content(), &restored).expect("load");
    assert_eq!(loaded.non_human_state().unwrap().host_temptations_done, 1);
    assert!(loaded.non_human_state().unwrap().live_host_sid.is_some());
}
