//! Batch 3 (`v0.5.30`): Progressive UI Disclosure ("Guided Discovery HUD") milestone tests.

use sim_core::components::*;
use sim_core::grid::{GridPos, Tile, TileMap};
use sim_core::sim::{CharacterSpec, Simulation, WorldConfig};
use sim_core::load_mods_dir;
use std::path::PathBuf;

fn core_content() -> sim_core::content::ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    load_mods_dir(&dir).expect("load mods")
}

#[test]
fn batch3_turn1_mortal_village_starts_with_clean_guided_hud() {
    let mut sim = Simulation::new(
        core_content(),
        WorldConfig {
            seed: 30301,
            biome: Some("river_village".into()),
            ..Default::default()
        },
    )
    .expect("new village run");
    let u = sim.hud_studio_unlocks();
    assert!(!u.party, "party should start locked on Turn 1 mortal village");
    assert!(!u.sect, "sect should start locked on Turn 1 mortal village");
    assert!(!u.jianghu, "jianghu should start locked on Turn 1 mortal village");
    assert!(!u.world, "world should start locked on Turn 1 mortal village");
    assert!(!u.heaven, "heaven should start locked on Turn 1 mortal village");
    assert!(!u.species_highlight, "human start should not highlight species tab");
    assert!(!u.body_active, "fresh mortal should show body tab as dormant");
    assert!(!u.soul_active, "fresh mortal should show soul tab as Foundation+");
}

#[test]
fn batch3_milestones_unlock_party_sect_jianghu_world_heaven_and_species() {
    let mut map = TileMap::new(14, 10, Tile::Floor);
    for x in 0..14 {
        map.set(GridPos::new(x, 0), Tile::Wall);
        map.set(GridPos::new(x, 9), Tile::Wall);
    }
    let mut sim = Simulation::with_map(core_content(), 30302, "river_village", map).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(4, 4), true).unwrap();
    let psid = sim.world().get::<StableId>(player).unwrap().0;

    // 1. Recruiting a companion unlocks Party.
    let ally = sim.spawn_creature("villager", GridPos::new(5, 4), false).unwrap();
    sim.world_mut().entity_mut(ally).insert(Companion { leader: psid });
    assert!(sim.hud_studio_unlocks().party, "living companion should unlock party");

    // 2. Enrolling/founding a sect unlocks Sect.
    sim.world_mut().resource_mut::<sim_core::sect::SectState>().founded = true;
    assert!(sim.hud_studio_unlocks().sect, "founded sect should unlock sect");

    // 3. Reaching Qi Condensation unlocks Jianghu (order >= 2).
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
        c.realm = "qi_condensation".to_string();
    }
    let u_qi = sim.hud_studio_unlocks();
    assert!(u_qi.jianghu, "qi_condensation should unlock jianghu");
    assert!(!u_qi.world, "qi_condensation should not yet unlock world");

    // 4. Reaching Foundation Establishment unlocks World & activates Soul tab hint.
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
        c.realm = "foundation_establishment".to_string();
    }
    let u_fd = sim.hud_studio_unlocks();
    assert!(u_fd.world, "foundation_establishment should unlock world");
    assert!(u_fd.soul_active, "foundation_establishment should activate soul tab");

    // 5. Reaching Tribulation Transcendence unlocks Heaven & Diyu.
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
        c.realm = "tribulation_transcendence".to_string();
    }
    assert!(sim.hud_studio_unlocks().heaven, "tribulation_transcendence should unlock heaven");

    // 6. Sect mode starts with sect unlocked, and non-human species highlights Species & Kin tab.
    let mut sect_sim = Simulation::new(
        core_content(),
        WorldConfig {
            seed: 30303,
            biome: Some("river_village".into()),
            sect_mode: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(sect_sim.hud_studio_unlocks().sect, "sect_mode should unlock sect immediately");

    let mut nh_sim = Simulation::new(
        core_content(),
        WorldConfig {
            seed: 30304,
            biome: Some("river_village".into()),
            character: Some(CharacterSpec {
                species: Some(sim_core::species::PlayableSpecies::SpiritBeast),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(nh_sim.hud_studio_unlocks().species_highlight, "non-human species should highlight Species & Kin tab");
}
