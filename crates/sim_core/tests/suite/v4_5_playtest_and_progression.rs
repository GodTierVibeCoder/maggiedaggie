//! V4.5 Full Playtest & Progression Audit Suite:
//! 1. Generated settlement Feng Shui audit + closed unlocked door AutoExplore & NeutralAi + floor transition/combat.
//! 2. Cultivation progression pacing comparison (baseline wanderer vs optimized cultivator + rootless Ti Xiu)
//!    + Baleful Feng Shui unattended meditation interrupt & non-skipped meridian harm verification.

use sim_core::ascension_paths::AscensionPathAction;
use sim_core::components::{
    Body, Cultivation, Dead, FengShuiExposure, Health, Meditating, NpcSchedule, PartCondition, PlacedFurniture,
};
use sim_core::dongfu::{FengShuiGrade, evaluate_feng_shui, tick_feng_shui_exposure};
use sim_core::furniture::spawn_furniture;
use sim_core::{
    Action, AdvanceOutcome, CharacterSpec, ContentRegistry, Direction, GridPos, SaveGame, Simulation, Tile, TileMap,
    WorldConfig,
};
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
#[ignore = "95s full-settlement soak audit; run in CI via --include-ignored"]
fn playtest_exploration_settlement_doors_and_feng_shui() {
    let reg = content();

    // 1. Audit Feng Shui across generated settlements (market_town across multiple seeds) after exploring.
    for seed in [404u64, 777u64] {
        let mut sim = Simulation::new(
            reg.clone(),
            WorldConfig {
                seed,
                biome: Some("market_town".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
        for _ in 0..6 {
            if act(&mut sim, Action::Explore) != AdvanceOutcome::AwaitingInput {
                break;
            }
            let rooms = sim.inspect_feng_shui_rooms();
            if rooms.len() >= 4 {
                break;
            }
        }
        let rooms = sim.inspect_feng_shui_rooms();
        println!("[Playtest] market_town seed={seed}: {} explored indoor room(s) inspected", rooms.len());
        assert!(!rooms.is_empty(), "market_town seed {seed} should generate explorable indoor rooms");
        for r in &rooms {
            println!(
                "  room role={:?} grade={:?} score={} clash={} center=({},{}) notes={:?}",
                r.report.room_role, r.report.grade, r.report.score, r.report.element_clash, r.center.x, r.center.y, r.report.notes
            );
            assert!(
                !r.report.element_clash,
                "seed={seed} room {:?} had unexpected Five-Element clash: {:?}",
                r.report.room_role, r.report.notes
            );
            assert_ne!(
                r.report.grade,
                FengShuiGrade::BalefulYinLair,
                "seed={seed} room {:?} spawned in BalefulYinLair Feng Shui (score={}): {:?}",
                r.report.room_role,
                r.report.score,
                r.report.notes
            );
        }
    }

    // 2. Closed unlocked door AutoExplore + locked door block + NeutralAi schedule through closed unlocked door.
    let door_map = TileMap::from_ascii(&[
        "####################",
        "#......#......#....#",
        "#..................#",
        "#......#......#....#",
        "####################",
    ]);
    let mut sim = Simulation::with_map(reg.clone(), 4501, "market_town", door_map).unwrap();
    let _player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    let unlocked_door = spawn_furniture(sim.world_mut(), "wooden_door", None, GridPos::new(7, 2), None, true, None).unwrap();
    let locked_door = spawn_furniture(sim.world_mut(), "wooden_door", None, GridPos::new(14, 2), None, true, None).unwrap();
    sim.world_mut().get_mut::<PlacedFurniture>(locked_door).unwrap().locked = true;

    let reachable_herb = sim.spawn_item("lingzhi", GridPos::new(10, 2)).unwrap();
    let locked_herb = sim.spawn_item("lingzhi", GridPos::new(17, 2)).unwrap();
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);

    // Run AutoExplore from outside left room: must push open unlocked door, explore center chamber, pick up reachable_herb,
    // and stop cleanly without entering or unlocking the bolted room.
    act(&mut sim, Action::Explore);
    let door_state = sim.world().get::<PlacedFurniture>(unlocked_door).unwrap().closed;
    assert!(!door_state, "AutoExplore must bump open unlocked closed doors instead of stopping outside");
    assert!(sim.is_explored(GridPos::new(11, 2)), "interior behind unlocked door must be explored");
    assert!(
        sim.world().get::<PlacedFurniture>(locked_door).unwrap().closed,
        "locked doors must remain bolted shut during AutoExplore"
    );
    assert!(!sim.is_explored(GridPos::new(17, 2)), "locked chamber must remain unexplored");
    let player_e = sim.player().unwrap();
    let carried: Vec<_> = sim.inventory(player_e).unwrap().carried.into_iter().map(|i| i.entity).collect();
    assert!(carried.contains(&reachable_herb), "player should collect herb behind unlocked door");
    assert!(!carried.contains(&locked_herb), "player cannot loot herb behind locked door");

    // Verify NeutralAi also paths through a closed unlocked door cleanly.
    let npc_map = TileMap::from_ascii(&[
        "################",
        "#......#.......#",
        "#..............#",
        "#......#.......#",
        "################",
    ]);
    let mut npc_sim = Simulation::with_map(reg.clone(), 4502, "market_town", npc_map).unwrap();
    let _p = npc_sim.spawn_creature("wanderer", GridPos::new(2, 1), true).unwrap();
    let npc_door = spawn_furniture(npc_sim.world_mut(), "wooden_door", None, GridPos::new(7, 2), None, true, None).unwrap();
    let villager = npc_sim.spawn_creature("villager", GridPos::new(2, 2), false).unwrap();
    npc_sim.world_mut().entity_mut(villager).insert(NpcSchedule {
        work_pos: GridPos::new(11, 2),
        leisure_pos: GridPos::new(11, 2),
        bed_pos: GridPos::new(11, 2),
        night_watch: false,
    });
    assert_eq!(npc_sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    for _ in 0..15 {
        act(&mut npc_sim, Action::Wait);
    }
    assert!(
        !npc_sim.world().get::<PlacedFurniture>(npc_door).unwrap().closed,
        "NeutralAi NPC with interior schedule should open/walk through closed unlocked doors"
    );

    // 3. Descend floor stairs into dungeon & engage combat deterministically.
    let mut run = Simulation::new(reg.clone(), WorldConfig { seed: 4503, ..Default::default() }).unwrap();
    assert_eq!(run.advance_until_input(), AdvanceOutcome::AwaitingInput);
    let stairs = run.tile_map().find(Tile::StairsDown).expect("starting village should have stairs down");
    let p_ent = run.player().unwrap();
    *run.world_mut().get_mut::<GridPos>(p_ent).unwrap() = stairs;
    assert_eq!(act(&mut run, Action::Descend), AdvanceOutcome::AwaitingInput);
    assert!(run.current_floor() >= 1, "should descend onto floor 1+");

    // Walk/find or spawn adjacent hostile on floor 1 and test melee bump combat + replay parity.
    let p_pos = run.player_pos().unwrap();
    let adj = Direction::ALL
        .into_iter()
        .map(|d| (d, p_pos.step(d)))
        .find(|(_, p)| run.tile_map().is_walkable(*p) && run.entity_views().into_iter().all(|v| v.pos != *p))
        .expect("adjacent walkable cell");
    let foe = run.spawn_creature("lantern_moth", adj.1, false).unwrap();
    for _ in 0..20 {
        if run.world().get_entity(foe).is_err()
            || run.world().get::<Dead>(foe).is_some()
            || run.world().get::<GridPos>(foe).is_none()
        {
            break;
        }
        let p_cur = run.player_pos().unwrap();
        let f_cur = *run.world().get::<GridPos>(foe).unwrap();
        if p_cur.chebyshev(f_cur) <= 1 {
            act(&mut run, Action::Attack(foe));
        } else if let Some(dir) = Direction::toward(p_cur, f_cur) {
            act(&mut run, Action::Move(dir));
        }
    }
    assert!(
        run.world().get_entity(foe).is_err() || run.world().get::<Dead>(foe).is_some(),
        "player should defeat floor-1 foe cleanly"
    );
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&run.save().to_json()).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), run.state_hash());

    // Pure recorded run replay determinism check across town exploration.
    let mut pure_sim = Simulation::new(
        content(),
        WorldConfig {
            seed: 4504,
            biome: Some("market_town".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(pure_sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    for _ in 0..3 {
        act(&mut pure_sim, Action::Explore);
    }
    let mut replayed = Simulation::replay(content(), pure_sim.replay_log().unwrap()).unwrap();
    assert_eq!(replayed.state_hash(), pure_sim.state_hash());
}

#[test]
fn playtest_cultivation_progression_pacing_and_baleful_interrupt() {
    let reg = content();
    let safe_hall = TileMap::from_ascii(&[
        "############",
        "#..........#",
        "#..........#",
        "############",
    ]);

    // Helper: measure meditation turns to Mortal bottleneck & break through to Body Tempering (retry if RNG deviates).
    let measure_mortal_to_body_tempering = |seed: u64, root: &str, method_id: &str, auspicious: bool| -> (u32, u32, String) {
        let mut sim = Simulation::with_map(reg.clone(), seed, "weeping_jade_caverns", safe_hall.clone()).unwrap();
        let p = sim.spawn_creature("wanderer", GridPos::new(5, 1), true).unwrap();
        sim.world_mut().get_mut::<sim_core::components::SpiritRoot>(p).unwrap().0 = root.to_string();
        sim.world_mut().get_mut::<Cultivation>(p).unwrap().method = Some(method_id.to_string());
        if auspicious {
            // Give the chamber harmonious Wood/Earth furnishings so Feng Shui is Auspicious (+bonus).
            spawn_furniture(sim.world_mut(), "jade_meditation_bed", Some("spirit_jade"), GridPos::new(5, 1), None, false, None);
            spawn_furniture(sim.world_mut(), "spirit_bonsai", None, GridPos::new(4, 1), None, false, None);
            spawn_furniture(sim.world_mut(), "stone_guardian_lion", Some("spirit_jade"), GridPos::new(6, 1), None, false, None);
            spawn_furniture(sim.world_mut(), "tea_table", Some("bamboo"), GridPos::new(5, 2), None, false, None);
            sim.world_mut().entity_mut(p).insert(sim_core::components::BathhouseBuff { ticks_left: 240 });
        }
        sim_core::cultivation::recompute_stats(sim.world_mut(), p);
        assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);

        let meditate_to_cap = |s: &mut Simulation| -> u32 {
            let mut out = s.start_interactive_action(Action::Meditate);
            let mut steps = 0u32;
            while out == AdvanceOutcome::AutoStepping && steps < 400 {
                out = s.step_auto_once();
                steps += 1;
            }
            steps
        };

        let start_tick = sim.time().ticks;
        let first_bottleneck_ticks = {
            meditate_to_cap(&mut sim);
            (sim.time().ticks - start_tick) as u32
        };
        let mut attempts = 0u32;
        while sim.world().get::<Cultivation>(p).unwrap().realm == "mortal" && attempts < 6 {
            attempts += 1;
            assert_eq!(act(&mut sim, Action::Breakthrough), AdvanceOutcome::AwaitingInput);
            if sim.world().get::<Cultivation>(p).unwrap().realm == "mortal" {
                meditate_to_cap(&mut sim);
            }
        }
        let realm_after = sim.world().get::<Cultivation>(p).unwrap().realm.clone();
        println!(
            "[Progression] root={root} method={method_id} auspicious+bath={auspicious} -> first_bottleneck_ticks={first_bottleneck_ticks} attempts={attempts} realm_after={realm_after}"
        );
        (first_bottleneck_ticks, attempts, realm_after)
    };

    let (base_ticks, _base_att, base_realm) = measure_mortal_to_body_tempering(4601, "pseudo_root", "rustic_breathing", false);
    let (mid_ticks, _mid_att, mid_realm) = measure_mortal_to_body_tempering(4602, "triple_root", "weeping_jade_sutra", false);
    let (opt_ticks, _opt_att, opt_realm) = measure_mortal_to_body_tempering(4603, "azure_heavenly_root", "azure_cloud_sutra", true);
    assert_eq!(base_realm, "body_tempering", "baseline wanderer should break through to body_tempering");
    assert_eq!(mid_realm, "body_tempering");
    assert_eq!(opt_realm, "body_tempering");
    assert!(
        opt_ticks < mid_ticks && mid_ticks < base_ticks,
        "expected faster cultivation progression with better root/method/FengShui/bath (opt={opt_ticks}, mid={mid_ticks}, base={base_ticks})"
    );

    // 2. Rootless Body Tempering scenario progresses independently of Qi cultivation.
    let mut tixiu = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 4604,
            character: Some(CharacterSpec {
                scenario: Some("rootless_body_temperer".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(tixiu.advance_until_input(), AdvanceOutcome::AwaitingInput);
    let before_tier = tixiu.ascension_paths().tixiu.realm;
    let before_xp = tixiu.ascension_paths().tixiu.crucible_progress;
    tixiu.ascension_path_action(AscensionPathAction::FeastBeastMeat).unwrap();
    tixiu.ascension_path_action(AscensionPathAction::BoilingYaoBloodBath).unwrap();
    let after_tier = tixiu.ascension_paths().tixiu.realm;
    let after_xp = tixiu.ascension_paths().tixiu.crucible_progress;
    assert!(after_tier > before_tier || after_xp > before_xp);

    // 3. Baleful Feng Shui auto-meditation interrupt + non-skipped meridian injury check.
    let bad_room_map = TileMap::from_ascii(&[
        "#########",
        "#.......#",
        "#.......#",
        "#.......#",
        "#########",
    ]);
    let mut bad_sim = Simulation::with_map(reg, 4605, "weeping_jade_caverns", bad_room_map).unwrap();
    let p = bad_sim.spawn_creature("wanderer", GridPos::new(4, 2), true).unwrap();
    // Place multiple clashing Water + Fire + Metal pieces within distance 4 to drive score < -25 (Baleful).
    spawn_furniture(bad_sim.world_mut(), "smelting_furnace", Some("basalt"), GridPos::new(2, 1), None, false, None);
    spawn_furniture(bad_sim.world_mut(), "medicinal_bath_tub", Some("wood"), GridPos::new(3, 1), None, false, None);
    spawn_furniture(bad_sim.world_mut(), "cooking_hearth", Some("sandstone"), GridPos::new(5, 1), None, false, None);
    spawn_furniture(bad_sim.world_mut(), "wine_brewing_vat", Some("stone"), GridPos::new(6, 1), None, false, None);
    spawn_furniture(bad_sim.world_mut(), "iron_brazier", Some("iron"), GridPos::new(2, 3), None, false, None);
    spawn_furniture(bad_sim.world_mut(), "prisoner_iron_cage", Some("iron"), GridPos::new(6, 3), None, false, None);
    let fs = evaluate_feng_shui(bad_sim.world(), GridPos::new(4, 2));
    assert_eq!(fs.grade, FengShuiGrade::BalefulYinLair, "expected Baleful chamber, got {:?} ({})", fs.grade, fs.score);
    assert_eq!(bad_sim.advance_until_input(), AdvanceOutcome::AwaitingInput);

    // Unattended meditation in a Baleful chamber must break off automatically once baleful harm triggers.
    let mut out = bad_sim.start_interactive_action(Action::Meditate);
    let mut med_steps = 0u32;
    while out == AdvanceOutcome::AutoStepping && med_steps < 20 {
        out = bad_sim.step_auto_once();
        med_steps += 1;
    }
    assert!(
        bad_sim.world().get::<Meditating>(p).is_none(),
        "Baleful Feng Shui must interrupt unattended meditation"
    );
    assert!(
        bad_sim.world().get::<Cultivation>(p).unwrap().heart_demon >= 4,
        "Baleful exposure should inflict heart_demon at threshold >= 25"
    );
    assert!(bad_sim.world().get::<Dead>(p).is_none(), "player should survive the initial interrupt alive");
    assert!(log_text(&bad_sim).contains("break off meditation"), "{}", log_text(&bad_sim));

    // Continuing exposure (including crossing 55-tick boundary directly without exact modulo landing)
    // must injure a meridian and deduct HP reliably.
    let hp_before_55 = bad_sim.world().get::<Health>(p).unwrap().current;
    for _ in 0..8 {
        tick_feng_shui_exposure(bad_sim.world_mut(), p, true);
    }
    let exp = bad_sim.world().get::<FengShuiExposure>(p).unwrap().baleful_ticks;
    let hp_after_55 = bad_sim.world().get::<Health>(p).unwrap().current;
    let has_injured_meridian = bad_sim
        .world()
        .get::<Body>(p)
        .unwrap()
        .parts
        .iter()
        .any(|part| part.kind == "meridian" && part.condition != PartCondition::Healthy);
    println!("[Baleful] final baleful_ticks={exp}, hp={hp_before_55}->{hp_after_55}, injured_meridian={has_injured_meridian}");
    assert!(exp >= 55);
    assert!(has_injured_meridian, "crossing baleful threshold 55 must injure a meridian without skipping");
    assert!(hp_after_55 < hp_before_55, "crossing baleful threshold 55 must reduce HP");
}
