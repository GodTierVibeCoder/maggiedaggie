use sim_core::components::{
    Body, Combat, EnemyIntentKind, Health, HostileAi, Inventory, ItemInstance, Qi, StableId,
    TacticalState,
};
use sim_core::content::{IntRange, load_mods_dir};
use sim_core::grid::{Direction, GridPos, Tile, TileMap};
use sim_core::martial_arts::{
    MartialChoreography, MartialStance, WeaponIntentKind, active_stance, gain_weapon_intent,
    has_orbiting_flying_sword, still_draw_charges, try_swift_or_orbit_counter_bolt,
    try_yielding_counter_rush, weapon_intent_tier,
};
use sim_core::save::SaveGame;
use sim_core::scene_popups::{ScenePopupQueue, VfxEvent};
use sim_core::skills::{LearnedSkills, SkillId};
use sim_core::{Action, Simulation};
use std::path::PathBuf;

fn core_content() -> sim_core::ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    load_mods_dir(&dir).expect("load mods")
}

fn room_map(w: i32, h: i32) -> TileMap {
    let mut map = TileMap::new(w, h, Tile::Floor);
    for x in 0..w {
        map.set(GridPos::new(x, 0), Tile::Wall);
        map.set(GridPos::new(x, h - 1), Tile::Wall);
    }
    for y in 0..h {
        map.set(GridPos::new(0, y), Tile::Wall);
        map.set(GridPos::new(w - 1, y), Tile::Wall);
    }
    map
}

#[test]
fn phase1_stance_toggle_is_zero_turn_and_roundtrips_save_and_replay() {
    let mut sim = Simulation::new(
        core_content(),
        sim_core::WorldConfig { seed: 202601, ..Default::default() },
    )
    .unwrap();
    let p = sim.player().unwrap();
    let t0 = sim.time().ticks;

    assert_eq!(active_stance(sim.world(), p), MartialStance::Still);
    sim.set_player_martial_stance(MartialStance::Fierce).unwrap();
    assert_eq!(active_stance(sim.world(), p), MartialStance::Fierce);
    assert_eq!(sim.time().ticks, t0, "stance toggle must cost zero turns");

    let cycled = sim.cycle_player_martial_stance().unwrap();
    assert_eq!(cycled, MartialStance::Yielding);
    assert_eq!(active_stance(sim.world(), p), MartialStance::Yielding);

    let json = sim.save().to_json();
    let mut loaded =
        Simulation::load(core_content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    let lp = loaded.player().unwrap();
    assert_eq!(active_stance(loaded.world(), lp), MartialStance::Yielding);

    let mut replayed = Simulation::replay(core_content(), sim.replay_log().unwrap()).unwrap();
    let rp = replayed.player().unwrap();
    assert_eq!(active_stance(replayed.world(), rp), MartialStance::Yielding);
}

#[test]
fn phase1_fierce_breaks_brace_and_still_charges_one_stroke_draw() {
    let mut sim =
        Simulation::with_map(core_content(), 202602, "river_village", room_map(20, 14)).unwrap();
    let p = sim.spawn_creature("wanderer", GridPos::new(6, 6), true).unwrap();
    let foe = sim.spawn_creature("jackal_bandit", GridPos::new(7, 6), false).unwrap();
    sim.world_mut().entity_mut(p).insert(Combat {
        damage: IntRange { min: 10, max: 12 },
        accuracy: 100,
        armor: 0,
    });
    sim.world_mut().entity_mut(foe).insert(Health { current: 80, max: 80 });
    sim.world_mut().entity_mut(foe).insert(TacticalState {
        intent: Some(EnemyIntentKind::Brace),
        braced_turns: 2,
        ..Default::default()
    });

    sim.set_player_martial_stance(MartialStance::Fierce).unwrap();
    sim.submit(Action::Attack(foe));
    let _ = sim.advance_until_input();
    let vfx = sim.world_mut().resource_mut::<ScenePopupQueue>().drain_vfx();
    assert!(
        sim.world().get::<TacticalState>(foe).is_none_or(|t| t.braced_turns == 0),
        "Fierce stance must shatter Brace"
    );
    assert!(
        vfx.iter()
            .any(|e| matches!(e, VfxEvent::InkSlashSeal { seal_text, .. } if seal_text == "BREAK")),
        "Breaking Brace must emit BREAK ink seal VFX"
    );

    // Switch to Still and wait 3 turns near hostile foe to charge One-Stroke Draw.
    sim.set_player_martial_stance(MartialStance::Still).unwrap();
    for _ in 0..3 {
        sim.submit(Action::Wait);
        let _ = sim.advance_until_input();
    }
    assert_eq!(still_draw_charges(sim.world(), p), 3);
    let ppos = sim.player_pos().unwrap();
    if let Some(mut gp) = sim.world_mut().get_mut::<GridPos>(foe) {
        *gp = GridPos::new(ppos.x + 1, ppos.y);
    }
    let _ = sim.world_mut().resource_mut::<ScenePopupQueue>().drain_vfx();
    sim.submit(Action::Attack(foe));
    let _ = sim.advance_until_input();
    let vfx2 = sim.world_mut().resource_mut::<ScenePopupQueue>().drain_vfx();
    assert!(
        vfx2.iter()
            .any(|e| matches!(e, VfxEvent::InkSlashSeal { seal_text, .. } if seal_text == "SEVER")),
        "3-charge Still strike must emit SEVER ink seal VFX"
    );
    // Consumed all 3 charges on the strike (may already be at 1 if the surviving bandit swung back right after).
    assert!(still_draw_charges(sim.world(), p) <= 1);
}

#[test]
fn phase1_yielding_throws_rush_and_swift_sidesteps_aim() {
    let mut sim =
        Simulation::with_map(core_content(), 202603, "river_village", room_map(20, 14)).unwrap();
    let p = sim.spawn_creature("wanderer", GridPos::new(8, 7), true).unwrap();
    let rusher = sim.spawn_creature("jackal_bandit", GridPos::new(7, 7), false).unwrap();
    sim.world_mut().entity_mut(rusher).insert(HostileAi);
    sim.world_mut().entity_mut(rusher).insert(Health { current: 50, max: 50 });

    sim.set_player_martial_stance(MartialStance::Yielding).unwrap();
    let threw = try_yielding_counter_rush(sim.world_mut(), p, rusher, Direction::E);
    assert!(threw, "Yielding stance must throw incoming Rush");
    assert_eq!(sim.world().get::<GridPos>(rusher).copied(), Some(GridPos::new(10, 7)));
    let vfx = sim.world_mut().resource_mut::<ScenePopupQueue>().drain_vfx();
    assert!(
        vfx.iter()
            .any(|e| matches!(e, VfxEvent::InkSlashSeal { seal_text, .. } if seal_text == "REDIRECT"))
    );

    // Swift sidesteps aimed bolt and grants momentum.
    sim.set_player_martial_stance(MartialStance::Swift).unwrap();
    let sidestepped = try_swift_or_orbit_counter_bolt(
        sim.world_mut(),
        p,
        rusher,
        GridPos::new(12, 7),
        GridPos::new(8, 7),
    );
    assert!(sidestepped, "Swift stance must sidestep aimed bolt");
    assert_ne!(sim.player_pos(), Some(GridPos::new(8, 7)));
    assert!(sim.world().get::<MartialChoreography>(p).is_some_and(|m| m.swift_momentum_turns > 0));
}

#[test]
fn phase1_cloud_vault_and_water_stride_qinggong() {
    let mut map = room_map(20, 14);
    map.set(GridPos::new(7, 6), Tile::TimberFence);
    map.set(GridPos::new(9, 6), Tile::LotusPond);
    let mut sim = Simulation::with_map(core_content(), 202604, "river_village", map).unwrap();
    let p = sim.spawn_creature("wanderer", GridPos::new(6, 6), true).unwrap();
    sim.world_mut().entity_mut(p).insert(Qi { current: 20, max: 20 });
    let mut sk = LearnedSkills::default();
    sk.core.entry(SkillId::QinggongLightness).or_default().level = 4;
    sim.world_mut().entity_mut(p).insert(sk);

    sim.submit(Action::Move(Direction::E));
    let _ = sim.advance_until_input();
    assert_eq!(sim.player_pos(), Some(GridPos::new(8, 6)), "should vault over fence to (8, 6)");
    assert!(sim.world().get::<Qi>(p).unwrap().current <= 18);
    let vfx1 = sim.world_mut().resource_mut::<ScenePopupQueue>().drain_vfx();
    assert!(vfx1.iter().any(|e| matches!(e, VfxEvent::Afterimage { .. })));

    sim.submit(Action::Move(Direction::E));
    let _ = sim.advance_until_input();
    assert_eq!(sim.player_pos(), Some(GridPos::new(9, 6)));
    let vfx2 = sim.world_mut().resource_mut::<ScenePopupQueue>().drain_vfx();
    assert!(
        vfx2.iter()
            .any(|e| matches!(e, VfxEvent::CellBurst { motif, .. } if motif == "water_splash"))
    );
}

#[test]
fn phase1_orbiting_flying_sword_projects_and_intercepts_bolt() {
    let mut sim =
        Simulation::with_map(core_content(), 202605, "river_village", room_map(20, 14)).unwrap();
    let p = sim.spawn_creature("wanderer", GridPos::new(8, 7), true).unwrap();
    let foe = sim.spawn_creature("jackal_bandit", GridPos::new(12, 7), false).unwrap();
    let psid = sim.world().get::<StableId>(p).unwrap().0;

    let jian = sim.spawn_item("azure_cloud_jian", GridPos::new(8, 7)).unwrap();
    sim.world_mut().entity_mut(jian).remove::<GridPos>();
    sim.world_mut().get_mut::<ItemInstance>(jian).unwrap().bound_to = Some(psid);
    let arm_idx = sim
        .world()
        .get::<Body>(p)
        .unwrap()
        .parts
        .iter()
        .position(|pt| !pt.internal && matches!(pt.kind.as_str(), "hand" | "arm"))
        .unwrap();
    sim.world_mut().get_mut::<Inventory>(p).unwrap().items.push(jian);
    sim_core::items::handle_equipped(sim.world_mut(), p, jian, arm_idx);

    gain_weapon_intent(sim.world_mut(), p, WeaponIntentKind::Sword, 100, "test awakening");
    assert_eq!(weapon_intent_tier(sim.world(), p, WeaponIntentKind::Sword), 2);
    assert_eq!(has_orbiting_flying_sword(sim.world(), p), Some("orbit_sword_azure"));

    let pv = sim.entity_views().into_iter().find(|v| v.entity == p).unwrap();
    assert!(pv.sprite_tags.iter().any(|t| t == "orbit_sword_azure"));

    let blocked = try_swift_or_orbit_counter_bolt(
        sim.world_mut(),
        p,
        foe,
        GridPos::new(12, 7),
        GridPos::new(8, 7),
    );
    assert!(blocked, "orbiting sword must intercept first bolt");
    assert_eq!(sim.world().get::<MartialChoreography>(p).unwrap().orbit_intercept_cd, 3);
    assert!(
        !try_swift_or_orbit_counter_bolt(
            sim.world_mut(),
            p,
            foe,
            GridPos::new(12, 7),
            GridPos::new(8, 7)
        ),
        "orbiting sword must respect cooldown on Still stance"
    );
}
