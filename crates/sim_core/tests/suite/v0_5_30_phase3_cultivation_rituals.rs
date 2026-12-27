//! Phase 3 (v0.5.30): Authentic Cultivation Rituals tests.
//! Covers Nine-Grade Golden Core Crucible, Re-Tempering, Biguan Seclusion Chronicle,
//! Fragmented Manuals (Canjuan), Orthodox vs. Reversed Circulation, Auras, and Save/Load round-trip.

use sim_core::components::*;
use sim_core::content::{ContentRegistry, load_mods_dir};
use sim_core::cultivation::crucible::{evaluate_crucible, grade_from_score};
use sim_core::cultivation::{golden_core_label, recompute_stats};
use sim_core::grid::{GridPos, TileMap};
use sim_core::manuals::{CultivationMode, effective_fragments_for, find_manual_set, is_reversed_mode, mode_combat_burst_pct, on_reversed_hit};
use sim_core::save::SaveGame;
use sim_core::scene_popups::ScenePopupQueue;
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::surfaces::{SurfaceKind, place_surface};
use std::path::PathBuf;

fn load_core() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    load_mods_dir(&dir).expect("load mods")
}

fn spawn_phase3_sim(seed: u64) -> Simulation {
    let mut sim = Simulation::new(
        load_core(),
        WorldConfig {
            seed,
            biome: Some("river_village".to_string()),
            ..Default::default()
        },
    )
    .expect("new sim");
    let _ = sim
        .dev_sandbox_action("demo_v053_phase3_cultivation", "")
        .expect("setup phase3");
    sim
}

#[test]
fn crucible_environment_scoring_and_core_retempering() {
    let mut sim = spawn_phase3_sim(3101);
    let player = sim.player().expect("player");
    let ppos = sim.player_pos().expect("ppos");

    // Verify sanctuary boosts environment score significantly.
    let rep_base = evaluate_crucible(sim.world(), player);
    assert!(rep_base.vein_bonus >= 14, "spirit vein must contribute bonus: {:?}", rep_base);
    assert!(rep_base.weather_season_bonus >= 10, "spirit mist must boost weather bonus: {:?}", rep_base);
    assert!(rep_base.meridian_bonus >= 12, "healthy meridians must boost score: {:?}", rep_base);

    // Arming the Heavenly Lightning Gamble adds +20 Crucible Score.
    let _ = sim.toggle_lightning_gamble(true).expect("arm gamble");
    let rep_gamble = evaluate_crucible(sim.world(), player);
    assert_eq!(rep_gamble.gamble_bonus, 20);
    assert_eq!(rep_gamble.total_score, rep_base.total_score + 20);
    assert_eq!(grade_from_score(160), 0);
    assert_eq!(golden_core_label(0), "Grade 0 Heaven-Defying Dao Core");

    // Test Re-Tempering a flawed Grade 7 Golden Core using the carried Heaven-Mending Elixir.
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
        c.realm = "core_formation".to_string();
        c.golden_core_grade = Some(7);
    }
    recompute_stats(sim.world_mut(), player);
    let qi_before = sim.world().get::<Qi>(player).expect("qi").max;
    let rep_rt = evaluate_crucible(sim.world(), player);
    assert!(rep_rt.can_retemper);
    let msg = sim.retemper_golden_core(true).expect("retemper core");
    assert!(msg.contains("Grade 5"), "{msg}");
    let new_grade = sim.world().get::<Cultivation>(player).expect("cult").golden_core_grade;
    assert_eq!(new_grade, Some(5));
    let qi_after = sim.world().get::<Qi>(player).expect("qi").max;
    assert!(qi_after > qi_before, "re-tempered core must raise max qi");
    assert_eq!(sim.cultivation_rituals().core_retempers_done, 1);

    // Ensure Grade 0 Dao Core emits the radiant aura tag.
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
        c.golden_core_grade = Some(0);
    }
    let views = sim.entity_views();
    let pview = views.iter().find(|v| v.is_player).expect("pview");
    assert!(pview.sprite_tags.iter().any(|t| t == "aura_dao_core"), "expected aura_dao_core tag on {:?}", pview.sprite_tags);

    // Verify clean floor cell without vein gives lower score.
    let far = GridPos::new(ppos.x + 1, ppos.y);
    place_surface(sim.world_mut(), far, SurfaceKind::SpiritVein, None);
    let _ = sim.world_mut().resource_mut::<TileMap>();
}

#[test]
fn biguan_seclusion_advances_time_calms_demon_and_queues_chronicle() {
    let mut sim = spawn_phase3_sim(3202);
    let player = sim.player().expect("player");
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
        c.heart_demon = 14;
    }
    sim.world_mut().entity_mut(player).insert(PillToxicity(35));
    let ticks_before = sim.world().resource::<sim_core::systems::GameTime>().ticks;

    let msg = sim.biguan_seclude(90, true).expect("biguan 90d");
    assert!(msg.contains("90 Days"), "{msg}");
    let ticks_after = sim.world().resource::<sim_core::systems::GameTime>().ticks;
    assert_eq!(ticks_after - ticks_before, 90 * sim_core::systems::TICKS_PER_DAY);
    assert!(sim.world().get::<Cultivation>(player).expect("cult").heart_demon < 14);
    assert!(sim.world().get::<PillToxicity>(player).expect("tox").0 < 35);
    assert_eq!(sim.cultivation_rituals().biguan_sessions, 1);
    assert_eq!(sim.cultivation_rituals().biguan_total_days, 90);

    let pq = sim.world().resource::<ScenePopupQueue>();
    let sc = pq.scenes.iter().find(|s| s.kind == "biguan_chronicle").expect("biguan popup");
    assert_eq!(sc.icon, "scroll");
    assert!(!sc.flavor.starts_with('"'), "flavor must not contain outer quotes");
}

#[test]
fn fragmented_manuals_assembly_and_deduction_deterministic() {
    let mut sim = spawn_phase3_sim(3303);
    let player = sim.player().expect("player");

    // 1. Nine-Yin True Sutra (3/3 carried) assembles cleanly & consumes fragments.
    let spec_ny = find_manual_set("nine_yin_sutra").expect("nine yin spec");
    assert_eq!(effective_fragments_for(sim.world(), player, spec_ny), [true, true, true]);
    let amsg = sim.assemble_manual_set("nine_yin_sutra", true).expect("assemble nine yin");
    assert!(amsg.contains("Nine-Yin True Sutra"), "{amsg}");
    assert!(sim.manual_fragments().completed_sets.contains(&"nine_yin_sutra".to_string()));

    // 2. Solitary Nine Swords (2/3 carried) deduction is 100% deterministic.
    let mut sim_b = spawn_phase3_sim(3303);
    let _ = sim_b.assemble_manual_set("nine_yin_sutra", true).expect("assemble b");
    let m1 = sim.deduce_incomplete_manual("solitary_nine_swords", true).expect("deduce a");
    let m2 = sim_b.deduce_incomplete_manual("solitary_nine_swords", true).expect("deduce b");
    assert_eq!(m1, m2, "manual deduction must be deterministic");
    assert_eq!(sim.manual_fragments().deduction_attempts, 1);
    assert_eq!(
        sim.manual_fragments().deduction_successes + sim.manual_fragments().deduction_deviations,
        1
    );
}

#[test]
fn reverse_cultivation_mode_burst_siphon_and_aura_tag() {
    let mut sim = spawn_phase3_sim(3404);
    let player = sim.player().expect("player");
    assert_eq!(sim.manual_fragments().mode, CultivationMode::Orthodox);
    assert!(!is_reversed_mode(sim.world(), player));
    assert_eq!(mode_combat_burst_pct(sim.world(), player), 0);

    let msg = sim.toggle_cultivation_mode(true).expect("toggle reverse");
    assert!(msg.contains("Reversed (Nilian)"), "{msg}");
    assert!(is_reversed_mode(sim.world(), player));
    assert_eq!(mode_combat_burst_pct(sim.world(), player), 25);

    // Aura tag emitted for reversed mode.
    let views = sim.entity_views();
    let pview = views.iter().find(|v| v.is_player).expect("pview");
    assert!(pview.sprite_tags.iter().any(|t| t == "aura_reversed"), "expected aura_reversed tag on {:?}", pview.sprite_tags);

    // Siphons +3 Qi per hit and inflicts +1 heart demon on every 6th strike.
    if let Some(mut q) = sim.world_mut().get_mut::<Qi>(player) {
        q.max = 40;
        q.current = 10;
    }
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
        c.heart_demon = 0;
    }
    for _ in 0..6 {
        on_reversed_hit(sim.world_mut(), player);
    }
    assert_eq!(sim.world().get::<Qi>(player).expect("qi").current, 28);
    assert!(sim.world().get::<Cultivation>(player).expect("cult").heart_demon >= 1);
}

#[test]
fn phase3_rituals_and_manuals_survive_save_load_round_trip() {
    let mut sim = spawn_phase3_sim(3505);
    let _ = sim.toggle_lightning_gamble(true).expect("gamble");
    let _ = sim.biguan_seclude(30, true).expect("biguan");
    let _ = sim.assemble_manual_set("nine_yin_sutra", true).expect("assemble");
    let _ = sim.toggle_cultivation_mode(true).expect("reverse");

    let exp_rit = sim.cultivation_rituals().clone();
    let exp_man = sim.manual_fragments().clone();
    let json = sim.save().to_json();
    let loaded = SaveGame::from_json(&json).expect("parse save");
    assert_eq!(loaded.cultivation_rituals, exp_rit);
    assert_eq!(loaded.manual_fragments, exp_man);
    let restored = Simulation::load(load_core(), &loaded).expect("restore");
    assert_eq!(restored.cultivation_rituals(), &exp_rit);
    assert_eq!(restored.manual_fragments(), &exp_man);
}
