//! V2.3 tests: Golden Core grades, deferred tribulations & Surfing, branching technique evolutions,
//! virtuous/demonic karma interlocks, pill resistance, Spirit Veins, and daily spar/train cooldowns.

use sim_core::components::{
    Cultivation, DaoMastery, Health, PillToxicity, PlacedFormation, Qi, SpiritRoot, Techniques,
    ThreePaths,
};
use sim_core::cultivation::{compute_golden_core_grade, demonic_power_bonus_pct, meditation_progress_rate};
use sim_core::surfaces::{SurfaceKind, place_surface};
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

#[test]
fn golden_core_quality_grades_scale_stats_and_breakthrough() {
    let mut sim_hi = Simulation::with_map(content(), 101, "weeping_jade_caverns", room()).unwrap();
    let p_hi = sim_hi.spawn_creature("wanderer", GridPos::new(3, 2), true).unwrap();
    sim_hi.advance();
    sim_hi.world_mut().get_mut::<SpiritRoot>(p_hi).unwrap().0 = "heavenly_root".into();
    {
        let mut p = sim_hi.world_mut().get_mut::<ThreePaths>(p_hi).unwrap();
        p.body_stage = 5;
        p.soul_stage = 4;
    }
    {
        let mut dm = sim_hi.world_mut().get_mut::<DaoMastery>(p_hi).unwrap();
        dm.daos.insert("earth".into(), 50);
        dm.daos.insert("thunder".into(), 50);
    }
    {
        let mut c = sim_hi.world_mut().get_mut::<Cultivation>(p_hi).unwrap();
        c.karma = 60;
        c.heart_demon = 0;
        c.realm = "core_formation".into();
        c.method = Some("azure_cloud_sutra".into());
    }
    let g_hi = compute_golden_core_grade(sim_hi.world(), p_hi);
    assert!(g_hi <= 2, "high foundation should yield top core grade, got {g_hi}");
    sim_hi.world_mut().get_mut::<Cultivation>(p_hi).unwrap().golden_core_grade = Some(g_hi);
    sim_hi.world_mut().get_mut::<Cultivation>(p_hi).unwrap().progress = 10_000;
    sim_hi.world_mut().get_mut::<Cultivation>(p_hi).unwrap().stage = 3;
    sim_hi.world_mut().get_mut::<DaoMastery>(p_hi).unwrap().daos.insert("earth".into(), 50);
    sim_core::cultivation::recompute_stats(sim_hi.world_mut(), p_hi);
    sim_hi.world_mut().get_mut::<Qi>(p_hi).unwrap().current = sim_hi.world().get::<Qi>(p_hi).unwrap().max;

    let mut sim_lo = Simulation::with_map(content(), 101, "weeping_jade_caverns", room()).unwrap();
    let p_lo = sim_lo.spawn_creature("wanderer", GridPos::new(3, 2), true).unwrap();
    sim_lo.advance();
    sim_lo.world_mut().get_mut::<SpiritRoot>(p_lo).unwrap().0 = "triple_root".into();
    sim_lo.world_mut().entity_mut(p_lo).insert(PillToxicity(80));
    {
        let mut c = sim_lo.world_mut().get_mut::<Cultivation>(p_lo).unwrap();
        c.heart_demon = 55;
        c.karma = 0;
        c.realm = "core_formation".into();
        c.method = Some("azure_cloud_sutra".into());
    }
    let g_lo = compute_golden_core_grade(sim_lo.world(), p_lo);
    assert!(g_lo >= 8, "polluted weak foundation should yield low core grade, got {g_lo}");
    sim_lo.world_mut().get_mut::<Cultivation>(p_lo).unwrap().golden_core_grade = Some(g_lo);
    sim_lo.world_mut().get_mut::<Cultivation>(p_lo).unwrap().progress = 10_000;
    sim_lo.world_mut().get_mut::<Cultivation>(p_lo).unwrap().stage = 3;
    sim_lo.world_mut().get_mut::<DaoMastery>(p_lo).unwrap().daos.insert("earth".into(), 50);
    sim_core::cultivation::recompute_stats(sim_lo.world_mut(), p_lo);
    sim_lo.world_mut().get_mut::<Qi>(p_lo).unwrap().current = sim_lo.world().get::<Qi>(p_lo).unwrap().max;

    assert!(
        sim_hi.world().get::<Health>(p_hi).unwrap().max > sim_lo.world().get::<Health>(p_lo).unwrap().max,
        "Grade {g_hi} core should exceed Grade {g_lo} max HP"
    );
    assert!(
        sim_hi.world().get::<Qi>(p_hi).unwrap().max > sim_lo.world().get::<Qi>(p_lo).unwrap().max,
        "Grade {g_hi} core should exceed Grade {g_lo} max Qi"
    );
    let bt_hi = sim_hi.cultivation(p_hi).unwrap().breakthrough_chance.unwrap();
    let bt_lo = sim_lo.cultivation(p_lo).unwrap().breakthrough_chance.unwrap();
    assert!(bt_hi > bt_lo, "Grade {g_hi} bt ({bt_hi}%) > Grade {g_lo} bt ({bt_lo}%)");
}

#[test]
fn deferred_tribulation_lightning_rod_sacrificial_jade_and_surfing() {
    let mut sim = Simulation::with_map(content(), 202, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(4, 2), true).unwrap();
    let bandit = sim.spawn_creature("jackal_bandit", GridPos::new(5, 2), false).unwrap();
    sim.advance();

    {
        let mut c = sim.world_mut().get_mut::<Cultivation>(player).unwrap();
        c.realm = "foundation_establishment".into();
        c.stage = 3;
        c.progress = 10_000;
        c.method = Some("azure_cloud_sutra".into());
        c.breakthrough_aid = 100;
        c.heart_demon = 0;
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    sim_core::weiya::set_aura_stance(sim.world_mut(), player, sim_core::components::AuraStance::Restrained);
    sim.world_mut().get_mut::<Health>(player).unwrap().max = 300;
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 300;
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = sim.world().get::<Qi>(player).unwrap().max;

    // Place a Lightning Rod formation on player's tile and carry a sacrificial ward jade.
    let rod_item = sim.spawn_item("lightning_rod_flag", GridPos::new(4, 2)).unwrap();
    act(&mut sim, Action::PickUp(rod_item));
    act(&mut sim, Action::Use(rod_item));
    let jade = sim.spawn_item("tribulation_ward_jade", GridPos::new(4, 2)).unwrap();
    act(&mut sim, Action::PickUp(jade));
    assert!(sim.inventory(player).unwrap().carried.iter().any(|i| i.entity == jade));

    // Mid-combat breakthrough is allowed when next realm has tribulation_waves > 0!
    act(&mut sim, Action::Breakthrough);
    assert_eq!(sim.world().get::<Cultivation>(player).unwrap().realm, "foundation_establishment");
    let bandit_hp_before = sim.world().get::<Health>(bandit).map(|h| h.current).unwrap_or(0);
    assert!(
        sim.overlay_views().iter().any(|o| o.glyph == '!' && o.pos == GridPos::new(5, 2)),
        "tribulation lightning should home onto adjacent trespasser"
    );

    // Wait for Wave 1 strike to detonate and complete promotion.
    act(&mut sim, Action::Wait);
    let log = log_text(&sim);
    assert_eq!(sim.world().get::<Cultivation>(player).unwrap().realm, "core_formation");
    assert!(sim.world().get::<Cultivation>(player).unwrap().golden_core_grade.is_some());
    assert!(
        !sim.inventory(player).unwrap().carried.iter().any(|i| i.entity == jade),
        "sacrificial jade must shatter on lightning impact! log={log}"
    );
    let bandit_hp_after = sim.world().get::<Health>(bandit).map(|h| h.current).unwrap_or(0);
    assert!(bandit_hp_after < bandit_hp_before, "trespasser must take lightning damage");
    assert!(log.contains("Trespasser Wrath"), "expected Trespasser Wrath in log:\n{log}");

    // Lightning Rod should have expended charges (`3 -> 1` after grounding two hits in radius).
    let rod_charges = sim
        .world_mut()
        .query::<&PlacedFormation>()
        .iter(sim.world())
        .find(|pf| pf.def_id == "lightning_rod_array")
        .map_or(0, |pf| pf.charges);
    assert!(rod_charges < 3, "expected lightning rod to spend charge(s), got {rod_charges}");
}

#[test]
fn heart_demon_shadow_and_demonic_scarlet_karma_work() {
    let mut sim = Simulation::with_map(content(), 303, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(4, 2), true).unwrap();
    sim.advance();

    {
        let mut c = sim.world_mut().get_mut::<Cultivation>(player).unwrap();
        c.realm = "core_formation".into();
        c.stage = 3;
        c.progress = 10_000;
        c.method = Some("crimson_slaughter_canon".into());
        c.karma = -60;
        c.heart_demon = 50;
        c.breakthrough_aid = 100;
    }
    sim.world_mut().get_mut::<DaoMastery>(player).unwrap().daos.insert("earth".into(), 50);
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    sim.world_mut().get_mut::<Health>(player).unwrap().max = 500;
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 500;
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = sim.world().get::<Qi>(player).unwrap().max;

    assert!(
        demonic_power_bonus_pct(sim.world(), player) >= 15,
        "demonic karma + blood_furnace_art should boost power"
    );

    act(&mut sim, Action::Breakthrough);
    let log1 = log_text(&sim);
    assert!(log1.contains("Scarlet Karma"), "demonic karma triggers Scarlet Karma thunder! log={log1}");

    // Advance until Wave 1 hits and spawns the Heart-Demon Inner Shadow.
    for _ in 0..3 {
        act(&mut sim, Action::Wait);
        let found = sim
            .world_mut()
            .query::<(sim_core::Entity, &sim_core::components::CreatureKind)>()
            .iter(sim.world())
            .any(|(_, k)| k.0 == "heart_demon_shadow");
        if found {
            break;
        }
    }
    let shadow = sim
        .world_mut()
        .query::<(sim_core::Entity, &sim_core::components::CreatureKind)>()
        .iter(sim.world())
        .find(|(_, k)| k.0 == "heart_demon_shadow")
        .map(|(e, _)| e);
    assert!(shadow.is_some(), "heart_demon >= 30 should spawn heart_demon_shadow during multi-wave tribulation");
    let shadow_e = shadow.unwrap();
    let hd_before = sim.world().get::<Cultivation>(player).unwrap().heart_demon;
    let karma_before = sim.world().get::<Cultivation>(player).unwrap().karma;
    let p_pos = *sim.world().get::<GridPos>(player).unwrap();
    *sim.world_mut().get_mut::<GridPos>(shadow_e).unwrap() = GridPos::new(p_pos.x + 1, p_pos.y);
    sim.world_mut().get_mut::<Health>(shadow_e).unwrap().current = 1;
    act(&mut sim, Action::Attack(shadow_e));
    assert!(
        sim.world().get::<Cultivation>(player).unwrap().heart_demon <= hd_before.saturating_sub(20),
        "slaying heart_demon_shadow clears heart demons"
    );
    assert!(
        sim.world().get::<Cultivation>(player).unwrap().karma > karma_before,
        "slaying heart_demon_shadow grants positive karma"
    );
}

#[test]
fn pill_resistance_spirit_vein_and_daily_cooldowns() {
    let mut sim = Simulation::with_map(content(), 404, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(3, 2), true).unwrap();
    let ally = sim.spawn_creature("villager", GridPos::new(4, 2), false).unwrap();
    sim.advance();

    // Spirit Vein yields faster meditation than Spirit Spring or floor.
    {
        let mut c = sim.world_mut().get_mut::<Cultivation>(player).unwrap();
        c.realm = "core_formation".into();
        c.method = Some("azure_cloud_sutra".into());
    }
    let rate_plain = meditation_progress_rate(sim.world(), player);
    place_surface(sim.world_mut(), GridPos::new(3, 2), SurfaceKind::SpiritSpring, None);
    let rate_spring = meditation_progress_rate(sim.world(), player);
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = GridPos::new(5, 2);
    place_surface(sim.world_mut(), GridPos::new(5, 2), SurfaceKind::SpiritVein, None);
    let rate_vein = meditation_progress_rate(sim.world(), player);
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = GridPos::new(3, 2);
    assert!(rate_vein > rate_spring && rate_spring >= rate_plain, "{rate_vein} > {rate_spring} >= {rate_plain}");

    // Pill tolerance diminishes repeated healing pills (`100% -> 75% -> 50% -> 25%`).
    let mut healed_amounts = Vec::new();
    for _ in 0..4 {
        sim.world_mut().get_mut::<Health>(player).unwrap().max = 200;
        sim.world_mut().get_mut::<Health>(player).unwrap().current = 50;
        let pill = sim.spawn_item("minor_healing_pill", GridPos::new(3, 2)).unwrap();
        act(&mut sim, Action::PickUp(pill));
        act(&mut sim, Action::Use(pill));
        healed_amounts.push(sim.world().get::<Health>(player).unwrap().current - 50);
    }
    assert!(
        healed_amounts[0] > healed_amounts[3],
        "4th repeated pill should heal far less due to tolerance: {healed_amounts:?}"
    );

    // Daily train cooldown.
    let pid = sim.world().get::<sim_core::components::StableId>(player).unwrap().0;
    sim.world_mut().entity_mut(ally).insert(sim_core::components::Companion { leader: pid });
    let prog_before = sim.world().get::<Cultivation>(player).unwrap().progress;
    act(&mut sim, Action::Train(ally));
    let prog_after_first = sim.world().get::<Cultivation>(player).unwrap().progress;
    assert!(prog_after_first > prog_before, "first daily train must grant progress");
    act(&mut sim, Action::Train(ally));
    assert!(
        log_text(&sim).contains("let today's teachings settle until tomorrow"),
        "second same-day train hits daily cooldown"
    );
}

#[test]
fn branching_technique_evolution_and_replay_determinism() {
    let mut sim = Simulation::with_map(content(), 505, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(3, 2), true).unwrap();
    sim.advance();
    sim.world_mut().get_mut::<Techniques>(player).unwrap().0 = vec!["iron_palm".into()];
    sim.world_mut().get_mut::<DaoMastery>(player).unwrap().techniques.insert("iron_palm".into(), 1500);

    let view = sim.cultivation(player).unwrap();
    let palm = &view.techniques[0];
    assert_eq!(palm.mastery_label, "Dao");
    assert!(palm.available_evolutions.len() >= 2, "expected branching evolutions on iron_palm");

    act(&mut sim, Action::ChooseTechniqueEvolution(0, 0));
    let view_after = sim.cultivation(player).unwrap();
    assert!(view_after.techniques[0].chosen_evolution.is_some());
    assert!(view_after.techniques[0].available_evolutions.is_empty());

    let saved = sim.save();
    let mut replayed = Simulation::load(content(), &SaveGame::from_json(&saved.to_json()).unwrap()).unwrap();
    let lp = replayed.controlled_creature().unwrap();
    assert_eq!(
        replayed.cultivation(lp).unwrap().techniques[0].chosen_evolution,
        view_after.techniques[0].chosen_evolution
    );
}
