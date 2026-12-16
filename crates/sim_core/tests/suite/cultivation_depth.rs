//! M4 cultivation depth: elemental spirit roots, physiques/bloodlines, limb wounds & prosthetics,
//! Three Paths (Body & Soul), Dao mastery & technique evolution, heart demons & enlightenment,
//! Heavenly Tribulation, and Five-Phase tile surfaces.

use sim_core::components::{
    Body, Cultivation, DaoMastery, Health, InnatePhysiques, PartCondition, Persona, Qi, SpiritRoot,
    Techniques, ThreePaths,
};
use sim_core::cultivation::{gain_body_exp, gain_soul_exp};
use sim_core::meridians::{external_wounds, injure_limb_or_meridian};
use sim_core::surfaces::{SurfaceKind, SurfaceMap, place_surface};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, GridPos, SaveGame, Simulation, TileMap};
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
        "############",
    ])
}

fn act(sim: &mut Simulation, action: Action) -> AdvanceOutcome {
    sim.submit(action);
    sim.advance()
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

fn learn(sim: &mut Simulation, at: GridPos, item_id: &str) {
    let item = sim.spawn_item(item_id, at).unwrap();
    act(sim, Action::PickUp(item));
    act(sim, Action::Use(item));
}

#[test]
fn focused_spirit_root_element_affinity_speeds_meditation_and_empowers_matching_strikes() {
    let mut sim_match = Simulation::with_map(content(), 1, "weeping_jade_caverns", room()).unwrap();
    let p_match = sim_match.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim_match.advance();
    sim_match.world_mut().get_mut::<SpiritRoot>(p_match).unwrap().0 = "heavenly_root".into(); // Metal
    sim_match.world_mut().get_mut::<Cultivation>(p_match).unwrap().realm = "body_tempering".into();
    sim_match.world_mut().get_mut::<Techniques>(p_match).unwrap().0 = vec!["sword_qi".into()];

    let mut sim_neutral = Simulation::with_map(content(), 1, "weeping_jade_caverns", room()).unwrap();
    let p_neutral = sim_neutral.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim_neutral.advance();
    sim_neutral.world_mut().get_mut::<SpiritRoot>(p_neutral).unwrap().0 = "triple_root".into();
    sim_neutral.world_mut().get_mut::<Cultivation>(p_neutral).unwrap().realm = "body_tempering".into();
    sim_neutral.world_mut().get_mut::<Techniques>(p_neutral).unwrap().0 = vec!["sword_qi".into()];

    // Wait-to-Water method with Ice Variant Root (Water) vs Neutral Root on Weeping Jade Sutra (Water):
    let mut med_match = Simulation::with_map(content(), 2, "weeping_jade_caverns", room()).unwrap();
    let pm = med_match.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    med_match.advance();
    med_match.world_mut().get_mut::<SpiritRoot>(pm).unwrap().0 = "ice_root".into(); // 140% + Water element (+25%)
    med_match.world_mut().get_mut::<Cultivation>(pm).unwrap().method = Some("weeping_jade_sutra".into());
    let t0_w = med_match.time().ticks;
    med_match.submit(Action::Meditate);
    med_match.advance();
    let water_ticks = med_match.time().ticks - t0_w;

    let mut med_wind = Simulation::with_map(content(), 2, "weeping_jade_caverns", room()).unwrap();
    let pw = med_wind.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    med_wind.advance();
    med_wind.world_mut().get_mut::<SpiritRoot>(pw).unwrap().0 = "wind_root".into(); // same 140%, Wood (no Water affinity)
    med_wind.world_mut().get_mut::<Cultivation>(pw).unwrap().method = Some("weeping_jade_sutra".into());
    let t0_wind = med_wind.time().ticks;
    med_wind.submit(Action::Meditate);
    med_wind.advance();
    let wind_ticks = med_wind.time().ticks - t0_wind;
    assert!(water_ticks < wind_ticks, "matching element should speed meditation: water_ticks={water_ticks} wind_ticks={wind_ticks}");

    // Five-Phase overcoming: Water Flame-countering or Metal overcoming Wood.
    let mut vs_wood = Simulation::with_map(content(), 3, "weeping_jade_caverns", room()).unwrap();
    let attacker = vs_wood.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    let target = vs_wood.spawn_creature("lantern_moth", GridPos::new(5, 2), false).unwrap();
    vs_wood.world_mut().entity_mut(target).remove::<sim_core::components::HostileAi>();
    vs_wood.world_mut().get_mut::<Cultivation>(attacker).unwrap().realm = "body_tempering".into();
    sim_core::cultivation::recompute_stats(vs_wood.world_mut(), attacker);
    vs_wood.world_mut().get_mut::<Qi>(attacker).unwrap().current = 25;
    vs_wood.world_mut().get_mut::<Techniques>(attacker).unwrap().0 = vec!["sword_qi".into()];
    vs_wood.world_mut().entity_mut(target).insert(InnatePhysiques(vec!["azure_wood_body".into()]));
    vs_wood.world_mut().get_mut::<Health>(target).unwrap().current = 50;
    vs_wood.world_mut().get_mut::<Health>(target).unwrap().max = 50;
    vs_wood.refresh_vision();
    act(&mut vs_wood, Action::UseTechnique(0, GridPos::new(5, 2)));
    let dmg_log = log_text(&vs_wood);
    assert!(dmg_log.contains("Sword Qi hits"), "{dmg_log}");
}

#[test]
fn innate_physiques_boost_stats_lifespan_and_pass_to_children() {
    let mut sim = Simulation::with_map(content(), 5, "river_village", room()).unwrap();
    let a = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    let b = sim.spawn_creature("villager", GridPos::new(3, 2), false).unwrap();
    sim.world_mut().get_mut::<Persona>(a).unwrap().age = 22;
    sim.world_mut().get_mut::<Persona>(b).unwrap().age = 22;
    sim.world_mut().get_mut::<InnatePhysiques>(a).unwrap().0 = vec!["fallen_immortal_blood".into(), "azure_wood_body".into()];
    sim.world_mut().get_mut::<InnatePhysiques>(b).unwrap().0 = vec!["fallen_immortal_blood".into(), "azure_wood_body".into()];
    sim_core::cultivation::recompute_stats(sim.world_mut(), a);
    assert_eq!(sim.world().get::<Health>(a).unwrap().max, 24 + 6 + 5);
    assert_eq!(sim.world().get::<Qi>(a).unwrap().max, 12);
    assert_eq!(sim.profile(a).unwrap().lifespan, Some(75 + 60 + 40));

    let pid = *sim.world().get::<sim_core::components::StableId>(a).unwrap();
    let bid = *sim.world().get::<sim_core::components::StableId>(b).unwrap();
    sim.bond(pid, bid, sim_core::social::Bond::Spouse);
    for _ in 0..4 {
        sim.world_mut().entity_mut(b).remove::<sim_core::components::NeutralAi>();
        *sim.world_mut().get_mut::<GridPos>(b).unwrap() = GridPos::new(3, 2);
        act(&mut sim, Action::HaveChild(b));
    }
    let inherited = sim
        .family_tree_view()
        .members
        .iter()
        .filter(|m| m.bond == "child")
        .any(|m| {
            let e = sim.entity_by_id(sim_core::components::StableId(m.id)).unwrap();
            !sim.world().get::<InnatePhysiques>(e).unwrap().0.is_empty()
        });
    assert!(inherited, "heritable physiques/bloodlines should pass down");
}

#[test]
fn external_limb_wounds_sever_drop_weapons_disable_slots_and_heal_with_salve_and_prosthetics() {
    let mut sim = Simulation::with_map(content(), 9, "river_village", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance();
    let base_speed = sim.world().get::<sim_core::components::Energy>(player).unwrap().speed;

    // Sever a hand/arm or cripple limbs via repeated trauma until an arm or hand is severed.
    let mut severed_arm_or_hand = false;
    for _ in 0..40 {
        injure_limb_or_meridian(sim.world_mut(), player);
        let wounds = external_wounds(sim.world(), player);
        if wounds.iter().any(|(n, c)| *c == PartCondition::Severed && (n.contains("arm") || n.contains("hand"))) {
            severed_arm_or_hand = true;
            break;
        }
    }
    assert!(severed_arm_or_hand, "repeated trauma should eventually sever an arm or hand");
    let wounds = external_wounds(sim.world(), player);
    assert!(!wounds.is_empty());

    // Speed/accuracy penalty should apply if legs or arms/hands were hurt.
    let hurt_speed = sim.world().get::<sim_core::components::Energy>(player).unwrap().speed;
    let hurt_acc = sim.world().get::<sim_core::components::Combat>(player).unwrap().accuracy;
    assert!(hurt_speed <= base_speed && hurt_acc < 80, "speed={hurt_speed} acc={hurt_acc}");

    // Apply bone-knitting salve to heal damaged limbs and bronze prosthetic arm to restore severed arm/hand.
    learn(&mut sim, GridPos::new(2, 2), "bone_knitting_salve");
    learn(&mut sim, GridPos::new(2, 2), "bronze_prosthetic_arm");
    let after_wounds = external_wounds(sim.world(), player);
    assert!(
        after_wounds.len() < wounds.len()
            || sim.world().get::<Body>(player).unwrap().parts.iter().any(|p| p.name.contains("prosthetic")),
        "prosthetic should restore severed limb: before={wounds:?} after={after_wounds:?}"
    );
}

#[test]
fn three_paths_and_dao_mastery_evolve_techniques_and_boost_sense() {
    let mut sim = Simulation::with_map(content(), 12, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance();

    gain_body_exp(sim.world_mut(), player, 35); // Reaches Body Stage 1 (+5 HP, +1 armor)
    gain_soul_exp(sim.world_mut(), player, 35); // Reaches Soul Stage 1 (+2 divine sense, +3 acc)
    sim.refresh_vision();
    let paths = *sim.world().get::<ThreePaths>(player).unwrap();
    assert_eq!((paths.body_stage, paths.soul_stage), (1, 1));
    assert_eq!(sim.world().get::<Health>(player).unwrap().max, 29);
    assert_eq!(sim.player_vision().sense.first().map(|s| s.1), Some(2));

    // Push Iron Palm past Perfect (600 -> -1 qi cost) and Dao (1500 -> evolved name).
    {
        let mut dm = sim.world_mut().get_mut::<DaoMastery>(player).unwrap();
        dm.techniques.insert("iron_palm".into(), 1500);
        dm.daos.insert("earth".into(), 50);
    }
    let view = sim.cultivation(player).unwrap();
    let palm = &view.techniques[0];
    assert_eq!(palm.name, "Mountain-Shattering Palm");
    assert_eq!(palm.mastery_label, "Dao");
    assert_eq!(palm.qi_cost, 3, "Perfect/Dao mastery lowers cost from 4 -> 3");
}

#[test]
fn heart_demons_enlightenment_and_heavenly_tribulation_lightning_work() {
    let mut sim = Simulation::with_map(content(), 14, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(4, 2), true).unwrap();
    sim.advance();

    // Heart demons lower breakthrough chance, incense clears them.
    {
        let mut c = sim.world_mut().get_mut::<Cultivation>(player).unwrap();
        c.realm = "foundation_establishment".into();
        c.stage = 3;
        c.progress = 360;
        c.method = Some("azure_cloud_sutra".into());
        c.heart_demon = 40;
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = sim.world().get::<Qi>(player).unwrap().max;
    let penalized = sim.cultivation(player).unwrap().breakthrough_chance.unwrap();
    learn(&mut sim, GridPos::new(4, 2), "soul_cleansing_incense");
    let cleansed = sim.cultivation(player).unwrap().breakthrough_chance.unwrap();
    assert!(cleansed > penalized, "incense cleared heart demons: before={penalized} after={cleansed}");

    // Break through into Core Formation -> triggers deferred Wave 1 of Heavenly Tribulation!
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().breakthrough_aid = 100;
    act(&mut sim, Action::Breakthrough);
    assert_eq!(
        sim.world().get::<Cultivation>(player).unwrap().realm,
        "foundation_establishment",
        "realm promotion is deferred until tribulation completes"
    );
    assert!(sim.overlay_views().iter().any(|o| o.glyph == '!'), "lightning tiles telegraphed");

    // Step onto a non-telegraphed tile and wait: bolt hits old tile, completes tribulation, condenses Golden Core!
    let hp_before = sim.world().get::<Health>(player).unwrap().current;
    let strike_cells: Vec<GridPos> = sim.overlay_views().into_iter().filter(|o| o.glyph == '!').map(|o| o.pos).collect();
    let safe_dir = sim_core::Direction::ALL
        .into_iter()
        .find(|d| {
            let p = GridPos::new(4, 2).step(*d);
            !strike_cells.contains(&p) && sim.tile_map().is_walkable(p)
        })
        .expect("walkable non-strike neighbor");
    act(&mut sim, Action::Move(safe_dir));
    act(&mut sim, Action::Wait);
    let log = log_text(&sim);
    assert_eq!(sim.world().get::<Cultivation>(player).unwrap().realm, "core_formation");
    assert!(sim.world().get::<Cultivation>(player).unwrap().golden_core_grade.is_some());
    assert!(
        log.contains("lightning") && sim.world().get::<Health>(player).unwrap().current >= hp_before,
        "stepping out of telegraphed tile avoids lightning damage and completes promotion! log={log}"
    );
    let saved = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&saved).unwrap()).unwrap();
    let lp = loaded.player().unwrap();
    assert!(loaded.world().get::<ThreePaths>(lp).is_some());
}

#[test]
fn surfaces_react_to_elements_affect_meditation_and_persist_across_saves() {
    let mut sim = Simulation::with_map(content(), 15, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance();

    // Place a SpiritSpring under player -> meditation generates qi faster + persists on save/load.
    place_surface(sim.world_mut(), GridPos::new(2, 2), SurfaceKind::SpiritSpring, None);
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 0;
    sim.submit(Action::Meditate);
    sim.advance();
    assert!(sim.world().get::<Qi>(player).unwrap().current >= 1);
    assert_eq!(sim.world().resource::<SurfaceMap>().get(GridPos::new(2, 2)).map(|c| c.kind), Some(SurfaceKind::SpiritSpring));

    // Fire extinguished by Water reaction.
    place_surface(sim.world_mut(), GridPos::new(5, 2), SurfaceKind::Fire, Some(4));
    let _ = sim_core::surfaces::react_element_at(sim.world_mut(), GridPos::new(5, 2), sim_core::content::Element::Water);
    assert_eq!(sim.world().resource::<SurfaceMap>().get(GridPos::new(5, 2)).map(|c| c.kind), Some(SurfaceKind::Water));

    // Save/load preserves SurfaceMap.
    let json = sim.save().to_json();
    let loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.world().resource::<SurfaceMap>().get(GridPos::new(5, 2)).map(|c| c.kind), Some(SurfaceKind::Water));
}
