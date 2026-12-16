//! M2.3 traits, spirit roots, asking, insults, recruiting and companions. Fixed seeds.

use bevy_ecs::prelude::With;
use sim_core::components::{
    Companion, Cultivation, HostileAi, NeutralAi, PersonalityTraits, Qi, SpiritRoot, StableId,
};
use sim_core::{Action, ContentRegistry, Entity, GridPos, Simulation, Tile, TileMap, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn act(sim: &mut Simulation, action: Action) {
    sim.submit(action);
    sim.advance_until_input();
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

fn id(sim: &Simulation, e: Entity) -> StableId {
    *sim.world().get::<StableId>(e).unwrap()
}

/// Player at (2,2), a villager at (3,2) with the given traits.
fn scene(seed: u64, traits: &[&str]) -> (Simulation, Entity, Entity) {
    let map = TileMap::from_ascii(&["############", "#..........#", "#..........#", "#..........#", "############"]);
    let mut sim = Simulation::with_map(content(), seed, "river_village", map).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    let villager = sim.spawn_creature("villager", GridPos::new(3, 2), false).unwrap();
    sim.world_mut().get_mut::<PersonalityTraits>(villager).unwrap().0 = traits.iter().map(|t| t.to_string()).collect();
    sim.advance_until_input();
    *sim.world_mut().get_mut::<GridPos>(villager).unwrap() = GridPos::new(3, 2);
    (sim, player, villager)
}

#[test]
fn people_have_two_compatible_traits_and_a_spirit_root() {
    let c = content();
    for seed in 1..=20 {
        let mut sim = Simulation::with_map(c.clone(), seed, "river_village", TileMap::from_ascii(&["#####", "#...#", "#####"])).unwrap();
        let p = sim.spawn_creature("wanderer", GridPos::new(1, 1), true).unwrap();
        let traits = sim.world().get::<PersonalityTraits>(p).unwrap().0.clone();
        assert_eq!(traits.len(), 2, "seed {seed}");
        let (a, b) = (&c.traits[&traits[0]], &c.traits[&traits[1]]);
        assert!(!a.excludes.contains(&b.id) && !b.excludes.contains(&a.id), "seed {seed}: {traits:?} conflict");
        let root = &sim.world().get::<SpiritRoot>(p).unwrap().0;
        assert!(c.spirit_roots[root].progress_percent > 0, "the protagonist can always cultivate (seed {seed})");
    }
}

#[test]
fn spirit_roots_scale_cultivation_speed() {
    let meditate_progress = |root: &str| {
        let (mut sim, player, _) = scene(7, &[]);
        sim.world_mut().get_mut::<SpiritRoot>(player).unwrap().0 = root.to_string();
        let mut qi = sim.world_mut().get_mut::<Qi>(player).unwrap();
        qi.current = qi.max;
        // Meditation runs until the bottleneck; a better root gets there sooner.
        act(&mut sim, Action::Meditate);
        assert_eq!(sim.world().get::<Cultivation>(player).unwrap().progress, 80);
        sim.time().ticks
    };
    let slow = meditate_progress("pseudo_root");
    let fast = meditate_progress("heavenly_root");
    assert!(fast * 2 < slow, "heavenly took {fast} turns vs pseudo {slow}");
}

#[test]
fn traits_change_how_gifts_land() {
    let gift = |traits: &[&str]| {
        let (mut sim, player, villager) = scene(8, traits);
        let bun = sim.spawn_item("meat_bun", GridPos::new(2, 2)).unwrap();
        act(&mut sim, Action::PickUp(bun));
        act(&mut sim, Action::Give(bun, villager));
        sim.opinion_of(id(&sim, villager), id(&sim, player))
    };
    assert!(gift(&["gluttonous"]) > gift(&[]), "gluttons love food");
}

#[test]
fn asking_about_the_realm_gives_hints() {
    let (mut sim, _player, villager) = scene(9, &[]);
    act(&mut sim, Action::AskAbout(villager));
    assert!(log_text(&sim).contains(": \""), "{}", log_text(&sim));
}

#[test]
fn insults_sting_and_the_hot_tempered_fight_back() {
    let (mut sim, player, villager) = scene(10, &["hot_tempered", "proud"]);
    for _ in 0..3 {
        if sim.world().get::<HostileAi>(villager).is_some() {
            break;
        }
        act(&mut sim, Action::Insult(villager));
    }
    assert!(sim.opinion_of(id(&sim, villager), id(&sim, player)) < -20);
    assert!(sim.world().get::<HostileAi>(villager).is_some(), "{}", log_text(&sim));
    assert!(log_text(&sim).contains("in a rage"));
}

#[test]
fn recruiting_needs_goodwill_then_they_follow_you_down() {
    let (mut sim, player, villager) = scene(11, &["adventurous", "kind"]);
    act(&mut sim, Action::Recruit(villager));
    assert!(sim.world().get::<Companion>(villager).is_none(), "strangers say no");

    // Win them over (adventurous + kind: needs 10 opinion).
    sim.remember(id(&sim, villager), id(&sim, player), "saved my goat", 15, false);
    act(&mut sim, Action::Recruit(villager));
    assert!(sim.world().get::<Companion>(villager).is_some(), "{}", log_text(&sim));
    assert!(sim.world().get::<NeutralAi>(villager).is_none());
    assert!(log_text(&sim).contains("joins you"));
}

#[test]
fn companions_travel_between_floors_with_you() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 12, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let player = sim.player().unwrap();
    // Recruit the first villager we find by fiat.
    let villager = {
        let world = sim.world_mut();
        world.query_filtered::<Entity, With<NeutralAi>>().iter(world).next().unwrap()
    };
    let leader = id(&sim, player).0;
    sim.world_mut().entity_mut(villager).remove::<NeutralAi>().insert(Companion { leader });
    let vid = id(&sim, villager);

    let stairs = sim.tile_map().find(Tile::StairsDown).unwrap();
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = stairs;
    act(&mut sim, Action::Descend);
    assert_eq!(sim.current_floor(), 1);
    let follower = sim.entity_by_id(vid).expect("the companion came along");
    let ppos = *sim.world().get::<GridPos>(player).unwrap();
    let fpos = *sim.world().get::<GridPos>(follower).unwrap();
    assert!(ppos.chebyshev(fpos) <= 3, "companion lands near you: {ppos:?} vs {fpos:?}");
}
