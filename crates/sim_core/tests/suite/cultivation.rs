//! Cultivation: qi, meditation, breakthroughs, deviations, techniques, manuals. Fixed seeds.

use sim_core::components::{Body, Cultivation, Health, Mutations, Qi};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Entity, GridPos, Simulation, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn room() -> TileMap {
    TileMap::from_ascii(&["############", "#..........#", "#..........#", "#..........#", "############"])
}

fn scenario_with(content: ContentRegistry, seed: u64) -> (Simulation, Entity) {
    let mut sim = Simulation::with_map(content, seed, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);
    (sim, player)
}

fn scenario(seed: u64) -> (Simulation, Entity) {
    scenario_with(content(), seed)
}

fn act(sim: &mut Simulation, action: Action) -> AdvanceOutcome {
    sim.submit(action);
    sim.advance()
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

fn cult(sim: &Simulation, who: Entity) -> Cultivation {
    sim.world().get::<Cultivation>(who).unwrap().clone()
}

fn qi(sim: &Simulation, who: Entity) -> Qi {
    *sim.world().get::<Qi>(who).unwrap()
}

fn set_progress_and_fill(sim: &mut Simulation, who: Entity, progress: u32, aid: i32) {
    let world = sim.world_mut();
    let mut c = world.get_mut::<Cultivation>(who).unwrap();
    c.progress = progress;
    c.breakthrough_aid = aid;
    let mut q = world.get_mut::<Qi>(who).unwrap();
    q.current = q.max;
    let mut h = world.get_mut::<Health>(who).unwrap();
    h.current = h.max;
}

fn learn(sim: &mut Simulation, item_id: &str) {
    let item = sim.spawn_item(item_id, GridPos::new(2, 2)).unwrap();
    act(sim, Action::PickUp(item));
    act(sim, Action::Use(item));
}

#[test]
fn wanderer_starts_as_a_mortal_with_a_bad_manual() {
    let (mut sim, player) = scenario(1);
    let view = sim.cultivation(player).unwrap();
    assert_eq!(view.realm, "Mortal");
    assert_eq!(view.next_realm.as_deref(), Some("Body Tempering"));
    assert_eq!(view.method.as_deref(), Some("Rustic Breathing Method"));
    assert_eq!((view.qi, view.max_qi), (10, 10));
    assert_eq!(view.techniques.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), vec!["Iron Palm"]);
    assert!(view.breakthrough_blocked.is_some(), "not ready at the start");
}

#[test]
fn meditation_fills_qi_then_progress_and_stops_at_the_bottleneck() {
    let (mut sim, player) = scenario(2);
    sim.world_mut().get_mut::<sim_core::components::SpiritRoot>(player).unwrap().0 = "triple_root".to_string();
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 0;

    assert_eq!(act(&mut sim, Action::Meditate), AdvanceOutcome::AwaitingInput);
    let q = qi(&sim, player);
    assert_eq!(q.current, q.max, "qi refilled");
    assert_eq!(cult(&sim, player).progress, 80, "progress filled to the requirement");
    // 10 turns of qi (1/turn) + 27 turns of progress (4 x 80% = 3/turn, rounded).
    assert_eq!(sim.time().ticks, 37);
    let log = log_text(&sim);
    assert!(log.contains("begin to circulate your qi"), "{log}");
    assert!(log.contains("bottleneck of Mortal"), "{log}");
    assert!(sim.cultivation(player).unwrap().breakthrough_chance.is_some());
}

#[test]
fn meditation_is_refused_with_enemies_in_view() {
    let (mut sim, _player) = scenario(3);
    sim.spawn_creature("lantern_moth", GridPos::new(8, 2), false).unwrap();
    sim.refresh_vision();
    act(&mut sim, Action::Meditate);
    assert!(log_text(&sim).contains("can't meditate with the lantern moth nearby"), "{}", log_text(&sim));
    assert_eq!(sim.time().ticks, 0);
}

#[test]
fn breakthrough_raises_the_realm_and_recomputes_stats() {
    let (mut sim, player) = scenario(4);
    for _ in 0..20 {
        set_progress_and_fill(&mut sim, player, 80, 100);
        act(&mut sim, Action::Breakthrough);
        if cult(&sim, player).realm == "body_tempering" {
            break;
        }
    }
    assert_eq!(cult(&sim, player).realm, "body_tempering");
    assert_eq!(cult(&sim, player).progress, 0);
    let hp = *sim.world().get::<Health>(player).unwrap();
    assert_eq!((hp.current, hp.max), (40, 40), "24 base + 16 realm bonus, healed");
    assert_eq!(qi(&sim, player), Qi { current: 25, max: 25 });
    assert!(log_text(&sim).contains("broken through to Body Tempering"));
}

#[test]
fn failed_breakthroughs_cause_qi_deviations() {
    let mut c = content();
    let mortal = c.realms.get_mut("mortal").unwrap();
    mortal.deviation_chance = 100;
    mortal.deviation_mutations = vec!["extra_arm".into()];
    let (mut sim, player) = scenario_with(c, 5);
    let mut failed = false;
    for _ in 0..20 {
        set_progress_and_fill(&mut sim, player, 80, -100);
        act(&mut sim, Action::Breakthrough);
        if cult(&sim, player).realm == "mortal" {
            failed = true;
            break;
        }
    }
    assert!(failed, "a 5% breakthrough should fail at least once");
    assert_eq!(qi(&sim, player).current, 0);
    assert_eq!(cult(&sim, player).progress, 40, "progress halved");
    let hp = *sim.world().get::<Health>(player).unwrap();
    assert_eq!(hp.current, hp.max - hp.max / 4);
    assert_eq!(sim.world().get::<Mutations>(player).unwrap().0, vec!["extra_arm".to_string()]);
    let body = sim.world().get::<Body>(player).unwrap();
    assert!(body.parts.iter().any(|p| p.name == "third hand" && p.kind == "hand"), "deviation grows a new slot");
    let log = log_text(&sim);
    assert!(log.contains("qi deviation"), "{log}");
    assert!(log.contains("[Third Arm]"), "badge fallback is shown: {log}");
}

#[test]
fn a_bad_manual_caps_progress() {
    let (mut sim, player) = scenario(6);
    {
        let mut c = sim.world_mut().get_mut::<Cultivation>(player).unwrap();
        c.realm = "body_tempering".into();
        c.stage = 8; // 9th Layer, the last stage
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    set_progress_and_fill(&mut sim, player, 36, 0);
    act(&mut sim, Action::Breakthrough);
    assert!(log_text(&sim).contains("cannot take you to Qi Condensation"), "{}", log_text(&sim));
    assert_eq!(sim.time().ticks, 0);
}

#[test]
fn stages_advance_automatically_and_grant_bonuses() {
    let (mut sim, player) = scenario(14);
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "body_tempering".into();
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    set_progress_and_fill(&mut sim, player, 0, 0);
    assert_eq!(sim.cultivation(player).unwrap().stage_label, "Body Tempering (1st Layer)");

    // Rustic Breathing caps at Body Tempering, so meditation climbs to the 9th Layer and stops.
    act(&mut sim, Action::Meditate);
    let view = sim.cultivation(player).unwrap();
    assert_eq!(view.stage_label, "Body Tempering (9th Layer)");
    assert_eq!((view.stage, view.stage_count), (8, 9));
    let hp = *sim.world().get::<Health>(player).unwrap();
    assert_eq!(hp.max, 24 + 16 + 16, "realm bonus 16 + 2 HP per stage above the first");
    let log = log_text(&sim);
    assert!(log.contains("Your cultivation advances: Body Tempering (2nd Layer)."), "{log}");
    assert!(log.contains("can take you no further than Body Tempering"), "{log}");
}

#[test]
fn the_ladder_runs_from_mortal_to_immortal() {
    let c = content();
    let ladder = c.realm_ladder();
    let names: Vec<&str> = ladder.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names.first(), Some(&"Mortal"));
    assert!(names.contains(&"Nascent Soul") && names.contains(&"Mahayana"));
    let tt = names.iter().position(|n| *n == "Tribulation Transcendence").unwrap();
    assert_eq!(names[tt + 1], "True Immortal", "ascension leads into the immortal tier");
    assert_eq!(ladder[tt + 1].tier, sim_core::content::Tier::Immortal);
    assert_eq!(ladder[tt].tier, sim_core::content::Tier::Mortal);
}

#[test]
fn manuals_change_method_and_scrolls_teach_techniques() {
    let (mut sim, player) = scenario(7);
    learn(&mut sim, "weeping_jade_sutra");
    assert_eq!(cult(&sim, player).method.as_deref(), Some("weeping_jade_sutra"));
    learn(&mut sim, "sword_qi_scroll");
    let names: Vec<String> = sim.cultivation(player).unwrap().techniques.into_iter().map(|t| t.name).collect();
    assert_eq!(names, vec!["Iron Palm", "Sword Qi"]);

    let scroll = sim.spawn_item("sword_qi_scroll", GridPos::new(2, 2)).unwrap();
    act(&mut sim, Action::PickUp(scroll));
    act(&mut sim, Action::Use(scroll));
    assert!(log_text(&sim).contains("already know"));
}

#[test]
fn iron_palm_strikes_an_adjacent_enemy_for_qi() {
    let (mut sim, player) = scenario(8);
    let bandit = sim.spawn_creature("jackal_bandit", GridPos::new(3, 2), false).unwrap();
    sim.refresh_vision();
    act(&mut sim, Action::UseTechnique(0, GridPos::new(3, 2)));
    assert_eq!(qi(&sim, player).current, 6, "Iron Palm costs 4 qi");
    let log = log_text(&sim);
    assert!(log.contains("You use Iron Palm."), "{log}");
    assert!(log.contains("Iron Palm hits ") || log.contains("Iron Palm misses") || log.contains("glances off"), "{log}");
    let _ = bandit;
}

#[test]
fn techniques_check_realm_and_qi() {
    let (mut sim, player) = scenario(9);
    learn(&mut sim, "sword_qi_scroll");
    let ticks = sim.time().ticks;
    act(&mut sim, Action::UseTechnique(1, GridPos::new(6, 2)));
    assert!(log_text(&sim).contains("Sword Qi requires Body Tempering"), "{}", log_text(&sim));
    assert_eq!(sim.time().ticks, ticks);

    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 1;
    act(&mut sim, Action::UseTechnique(0, GridPos::new(3, 2)));
    assert!(log_text(&sim).contains("Not enough qi"), "{}", log_text(&sim));
}

#[test]
fn healing_and_leaping_techniques() {
    let (mut sim, player) = scenario(10);
    learn(&mut sim, "renewal_scroll");
    learn(&mut sim, "cloud_step_scroll");
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 10;
    act(&mut sim, Action::UseTechnique(1, GridPos::new(2, 2)));
    assert_eq!(sim.world().get::<Health>(player).unwrap().current, 18, "Breath of Renewal heals 8");
    assert_eq!(qi(&sim, player).current, 4);

    // Cloud Step needs Body Tempering.
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "body_tempering".into();
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 25;
    act(&mut sim, Action::UseTechnique(2, GridPos::new(6, 2)));
    let pos = sim.entity_views().into_iter().find(|v| v.is_player).unwrap().pos;
    assert_eq!(pos, GridPos::new(6, 2), "leapt four cells");
}

#[test]
fn kills_grant_insight() {
    let (mut sim, player) = scenario(11);
    let moth = sim.spawn_creature("lantern_moth", GridPos::new(3, 2), false).unwrap();
    sim.world_mut().get_mut::<Health>(moth).unwrap().current = 1;
    for _ in 0..20 {
        if sim.entity_views().iter().all(|v| v.entity != moth) {
            break;
        }
        act(&mut sim, Action::Attack(moth));
    }
    assert!(sim.entity_views().iter().all(|v| v.entity != moth));
    assert_eq!(cult(&sim, player).progress, 2, "lantern moths are worth 2 insight");
}

#[test]
fn pills_restore_qi_and_aid_breakthroughs() {
    let (mut sim, player) = scenario(12);
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 0;
    learn(&mut sim, "qi_gathering_pill");
    assert_eq!(qi(&sim, player).current, 10, "capped at max");

    set_progress_and_fill(&mut sim, player, 80, 0);
    let before = sim.cultivation(player).unwrap().breakthrough_chance.unwrap();
    learn(&mut sim, "heaven_opening_pill");
    let after = sim.cultivation(player).unwrap().breakthrough_chance.unwrap();
    assert_eq!(after, (before + 20).min(95));
}

#[test]
fn cultivation_is_deterministic() {
    let run = || {
        let (mut sim, player) = scenario(13);
        sim.world_mut().get_mut::<Qi>(player).unwrap().current = 0;
        act(&mut sim, Action::Meditate);
        act(&mut sim, Action::Breakthrough);
        act(&mut sim, Action::Meditate);
        (sim.state_hash(), log_text(&sim))
    };
    assert_eq!(run(), run());
}

#[test]
fn mutations_qi_deviation_purge_refine_toxicity_and_save_roundtrip() {
    use sim_core::components::{Combat, CurrencyKind, Inventory, PillToxicity, QiMishap, Wallet};
    use sim_core::save::SaveGame;
    let (mut sim, player) = scenario(44);
    for mid in [
        "asura_demon_horns",
        "jade_crystal_arms",
        "celestial_qi_halo",
        "thunder_vein_meridians",
        "crimson_qi_fever",
    ] {
        assert!(sim.content().mutations.contains_key(mid), "missing mutation {mid}");
    }
    assert!(sim.content().items.contains_key("jade_marrow_cleansing_pill"));
    assert!(sim.content().recipes.contains_key("brew_jade_detox_pill"));

    // Promote to Body Tempering so max_qi is sizeable and RefineMutation is unlocked.
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
        c.realm = "body_tempering".to_string();
        c.stage = 0;
        c.heart_demon = 20;
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    let base_max_qi = qi(&sim, player).max;

    // qi_leak lowers max_qi via qi_pct_bonus and does NOT emit mut_qi_halo.
    sim_core::cultivation::apply_mutation(sim.world_mut(), player, "qi_leak");
    assert!(qi(&sim, player).max < base_max_qi, "qi_leak should reduce max_qi");
    let leak_tags = sim
        .entity_views()
        .into_iter()
        .find(|v| v.entity == player)
        .unwrap()
        .sprite_tags;
    assert!(!leak_tags.iter().any(|t| t == "mut_qi_halo"), "qi_leak must not emit mut_qi_halo: {leak_tags:?}");

    // StabilizeMishap clears active QiMishap and lowers heart_demon.
    sim.world_mut().entity_mut(player).insert(QiMishap { reversed_turns: 6, leaky_sword_turns: 4 });
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 20;
    let hd_before = cult(&sim, player).heart_demon;
    sim.mutation_action(sim_core::cultivation::MutationAction::StabilizeMishap, "").unwrap();
    assert!(sim.world().get::<QiMishap>(player).is_none());
    assert!(cult(&sim, player).heart_demon < hd_before);

    // Give spirit stones for refinement.
    sim.world_mut().get_mut::<Wallet>(player).unwrap().add(CurrencyKind::SpiritStone, 8);
    let base_atk = sim.world().get::<Combat>(player).unwrap().damage.max;
    let base_arm = sim.world().get::<Combat>(player).unwrap().armor;

    // crimson_qi_fever -> asura_demon_horns (emits mut_demon_horns, boosts ATK).
    sim_core::cultivation::apply_mutation(sim.world_mut(), player, "crimson_qi_fever");
    sim.mutation_action(sim_core::cultivation::MutationAction::RefineMutation, "crimson_qi_fever").unwrap();
    assert!(sim.world().get::<Mutations>(player).unwrap().0.iter().any(|m| m == "asura_demon_horns"));
    assert!(sim.world().get::<Combat>(player).unwrap().damage.max > base_atk);
    let p_tags1 = sim.entity_views().into_iter().find(|v| v.entity == player).unwrap().sprite_tags;
    assert!(p_tags1.iter().any(|t| t == "mut_demon_horns"), "expected mut_demon_horns: {p_tags1:?}");

    // bronze_skin -> jade_crystal_arms (emits mut_crystal_arms, boosts DEF).
    sim_core::cultivation::apply_mutation(sim.world_mut(), player, "bronze_skin");
    sim.mutation_action(sim_core::cultivation::MutationAction::RefineMutation, "bronze_skin").unwrap();
    assert!(sim.world().get::<Mutations>(player).unwrap().0.iter().any(|m| m == "jade_crystal_arms"));
    assert!(sim.world().get::<Combat>(player).unwrap().armor > base_arm);
    let p_tags2 = sim.entity_views().into_iter().find(|v| v.entity == player).unwrap().sprite_tags;
    assert!(p_tags2.iter().any(|t| t == "mut_crystal_arms"), "expected mut_crystal_arms: {p_tags2:?}");

    // jade_marrow_cleansing_pill (cure_deviation) purges harmful qi_leak, clears QiMishap, and lowers PillToxicity.
    sim.world_mut().entity_mut(player).insert(QiMishap { reversed_turns: 4, leaky_sword_turns: 0 });
    sim.world_mut().entity_mut(player).insert(PillToxicity(40));
    learn(&mut sim, "jade_marrow_cleansing_pill");
    assert!(!sim.world().get::<Mutations>(player).unwrap().0.iter().any(|m| m == "qi_leak"));
    assert!(sim.world().get::<QiMishap>(player).is_none());
    assert!(sim.world().get::<PillToxicity>(player).unwrap().0 < 40);

    // remove_mutation on extra_arm safely returns equipped item in third_hand to Inventory.
    sim_core::cultivation::apply_mutation(sim.world_mut(), player, "extra_arm");
    let sword = sim.spawn_item("spirit_iron_jian", GridPos::new(1, 1)).unwrap();
    sim.world_mut().entity_mut(sword).remove::<GridPos>();
    if let Some(mut body) = sim.world_mut().get_mut::<Body>(player) {
        let th = body.parts.iter_mut().find(|p| p.id == "third_hand").expect("third_hand exists");
        th.equipped = Some(sword);
    }
    assert!(sim_core::cultivation::remove_mutation(sim.world_mut(), player, "extra_arm"));
    assert!(sim.world().get::<Body>(player).unwrap().parts.iter().all(|p| p.id != "third_hand"));
    assert!(sim.world().get::<Inventory>(player).unwrap().items.contains(&sword), "equipped item must return to inventory");

    // Save/load roundtrip preserves refined mutations cleanly.
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    let lp = loaded.player().unwrap();
    let lmuts = loaded.world().get::<Mutations>(lp).unwrap().0.clone();
    assert!(lmuts.contains(&"asura_demon_horns".to_string()));
    assert!(lmuts.contains(&"jade_crystal_arms".to_string()));
}
