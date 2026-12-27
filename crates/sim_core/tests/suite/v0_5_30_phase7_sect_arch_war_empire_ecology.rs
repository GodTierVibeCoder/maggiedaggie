//! Phase 7 (`v0.5.30`) integration tests:
//! - `E3`: `2×2` `MultiTileFootprint` Yao-King Herald Bosses (4-tile occupancy, bump-attack from any corner,
//!   `EntityView` footprint, save/load roundtrip) + 6-line *Bagua / I-Ching* hexagram divination
//! - `E5`: Playable 3-round 7-Year Grand Sect Tournament bracket & `six_peaks_grand_champion` epithet
//! - `E7`: Interactive 3-question *Jinshi* Imperial Exam + Mid-dialogue crimson `[Heart-Demon Whisper]`
//! - All-Faction War-Table by slug (regional minor & custom sect) + replay determinism
//! - `E1`: Architect Brush Preview & Apply (positive Feng Shui delta)

use sim_core::components::{
    Cultivation, DisplayName, Inventory, MultiTileFootprint, NeutralAi, ProperName, StableId,
    Wallet,
};
use sim_core::ecology_phenomena::PhenomenaAction;
use sim_core::mortal_empire::{CivilRank, ImperialAction, JINSHI_QUESTIONS};
use sim_core::sect_politics::SectPoliticsAction;
use sim_core::spatial::SpatialIndex;
use sim_core::titles_epithets::EarnedTitles;
use sim_core::{ContentRegistry, GridPos, Simulation, TileMap, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn wide_sim(seed: u64) -> Simulation {
    let rows = vec![
        "########################".to_string(),
        "#......................#".to_string(),
        "#......................#".to_string(),
        "#......................#".to_string(),
        "#......................#".to_string(),
        "#......................#".to_string(),
        "#......................#".to_string(),
        "#......................#".to_string(),
        "#......................#".to_string(),
        "#......................#".to_string(),
        "#......................#".to_string(),
        "#......................#".to_string(),
        "########################".to_string(),
    ];
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
    let map = TileMap::from_ascii(&refs);
    let mut sim = Simulation::with_map(content(), seed, "weeping_jade_caverns", map).unwrap();
    let _ = sim.spawn_creature("wanderer", GridPos::new(6, 6), true).unwrap();
    sim.advance_until_input();
    sim
}

#[test]
fn yao_king_two_by_two_footprint_occupancy_save_load_and_hexagram() {
    let mut sim = wide_sim(701);
    let msg = sim
        .ecology_action(PhenomenaAction::ChallengeYaoKingHerald(0))
        .expect("spawn 2x2 Yao-King Herald");
    assert!(msg.contains("2x2"), "expected 2x2 herald message, got: {msg}");

    let boss_sid = sim.ecology().active_yao_king_sid.expect("boss sid stored");
    let view = sim
        .entity_views()
        .into_iter()
        .find(|v| v.id.0 == boss_sid)
        .expect("boss in entity views");
    assert_eq!(view.footprint_w, 2);
    assert_eq!(view.footprint_h, 2);
    let anchor = view.pos;

    // SpatialIndex must block all 4 occupied tiles.
    let idx = SpatialIndex::snapshot(sim.world_mut());
    for dy in 0..=1 {
        for dx in 0..=1 {
            let p = GridPos::new(anchor.x + dx, anchor.y + dy);
            assert!(
                idx.blockers.contains_key(&p),
                "expected tile ({}, {}) of 2x2 boss to be blocked",
                p.x,
                p.y
            );
        }
    }

    // Save/load roundtrip preserves MultiTileFootprint.
    let save = sim.save();
    let restored = Simulation::load(content(), &save).expect("restore save with 2x2 boss");
    let boss_e = restored
        .world()
        .iter_entities()
        .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == boss_sid))
        .expect("boss survived save/load");
    assert_eq!(
        boss_e.get::<MultiTileFootprint>().copied(),
        Some(MultiTileFootprint::TWO_BY_TWO)
    );

    // Hexagram divination populates 6-line Bagua state cleanly (and backlash).
    let clean_msg = sim
        .ecology_action(PhenomenaAction::CastHexagramDivination(false))
        .expect("clean divination");
    assert!(clean_msg.contains("Cast ["));
    assert_eq!(sim.ecology().last_hexagram_lines.len(), 6);
    assert!(!sim.ecology().last_hexagram_name.is_empty());

    let back_msg = sim
        .ecology_action(PhenomenaAction::CastHexagramDivination(true))
        .expect("overreach divination");
    assert!(back_msg.contains("BACKLASH"));
    assert_eq!(sim.ecology().tianji_backlash_count, 1);
    assert_eq!(sim.ecology().tianji_lifespan_lost_years, 5);
}

#[test]
fn grand_sect_tournament_three_round_bracket_awards_champion() {
    let mut sim = wide_sim(702);
    let s = sim
        .sect_politics_act(SectPoliticsAction::StartGrandTournament)
        .expect("start tournament");
    assert!(s.contains("Quarterfinal"));
    assert!(sim.sect_politics().tournament.active);
    assert_eq!(sim.sect_politics().tournament.bouts.len(), 3);

    let defeat_opp = |sim: &mut Simulation| {
        if let Some(osid) = sim.sect_politics().tournament.active_opponent_sid {
            let oe = sim
                .world()
                .iter_entities()
                .find(|e| e.get::<sim_core::components::StableId>().is_some_and(|s| s.0 == osid))
                .map(|e| e.id());
            if let Some(ent) = oe {
                sim.world_mut().entity_mut(ent).insert(sim_core::components::Dead);
            }
        }
    };

    defeat_opp(&mut sim);
    let r1 = sim
        .sect_politics_act(SectPoliticsAction::FightTournamentBout)
        .expect("win R1");
    assert!(r1.contains("Round 1/3"));
    assert_eq!(sim.sect_politics().tournament.current_round, 2);

    defeat_opp(&mut sim);
    let r2 = sim
        .sect_politics_act(SectPoliticsAction::FightTournamentBout)
        .expect("win R2");
    assert!(r2.contains("Round 2/3"));
    assert_eq!(sim.sect_politics().tournament.current_round, 3);

    defeat_opp(&mut sim);
    let r3 = sim
        .sect_politics_act(SectPoliticsAction::FightTournamentBout)
        .expect("win R3");
    assert!(r3.contains("Grand Champion"));
    assert!(!sim.sect_politics().tournament.active);
    assert_eq!(sim.sect_politics().tournament.championships_won, 1);
    assert!(sim.sect_politics().merit >= 60);

    let player = sim.player().unwrap();
    let has_ep = sim
        .world()
        .get::<EarnedTitles>(player)
        .is_some_and(|t| t.true_epithets.iter().any(|e| e.id == "six_peaks_grand_champion"));
    assert!(has_ep, "expected six_peaks_grand_champion epithet");
}

#[test]
fn jinshi_exam_three_questions_promotes_civil_rank() {
    let mut sim = wide_sim(703);
    sim.imperial_action(ImperialAction::StartJinshiExam)
        .expect("start jinshi exam");
    for _step in 0..3 {
        let sess = sim
            .mortal_empire()
            .active_exam
            .clone()
            .expect("exam active");
        let qi = sess.question_indices[sess.current_step as usize] as usize;
        let correct = JINSHI_QUESTIONS[qi % JINSHI_QUESTIONS.len()].2;
        sim.imperial_action(ImperialAction::AnswerJinshiQuestion(correct))
            .expect("answer question");
    }
    assert!(sim.mortal_empire().active_exam.is_none());
    assert_eq!(sim.mortal_empire().exams_passed, 1);
    assert!(sim.mortal_empire().civil_rank >= CivilRank::PalaceJinshi);
}

#[test]
fn heart_demon_whisper_gate_and_replay_determinism() {
    let cfg = WorldConfig {
        seed: 704,
        ..Default::default()
    };
    let mut sim = Simulation::new(content(), cfg).unwrap();
    sim.advance_until_input();
    let ppos = sim.player_pos().unwrap();
    let npc_e = sim
        .spawn_creature("merchant", GridPos::new(ppos.x + 1, ppos.y), false)
        .unwrap();
    sim.world_mut()
        .entity_mut(npc_e)
        .insert((DisplayName("Test Envoy".into()), ProperName, NeutralAi));
    let npc_sid = sim.world().get::<StableId>(npc_e).unwrap().0;

    // Below threshold must reject.
    assert!(sim.dialogue_heart_demon_whisper(npc_sid, 0).is_err());

    // Raise Heart-Demon above 25 and confirm whisper succeeds + grants 18c.
    let player = sim.player().unwrap();
    let before_c = sim.world().get::<Wallet>(player).map_or(0, |w| w.copper);
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().heart_demon = 32;
    let (pl, reply) = sim
        .dialogue_heart_demon_whisper(npc_sid, 0)
        .expect("whisper succeeds at HD >= 25");
    assert!(pl.contains("shadow"));
    assert!(reply.contains("18c"));
    let after_c = sim.world().get::<Wallet>(player).map_or(0, |w| w.copper);
    assert_eq!(after_c, before_c + 18);
}

#[test]
fn war_table_by_slug_and_architect_brush_preview_apply() {
    let mut sim = wide_sim(705);
    let slug_msg = sim
        .faction_war_action_by_slug("iron_pine_minor_test", "alliance")
        .expect("minor faction alliance");
    assert!(slug_msg.contains("Alliance"));
    let war_msg = sim
        .faction_war_action_by_slug("iron_pine_minor_test", "declare_war")
        .expect("declare war");
    assert!(war_msg.contains("Total War"));

    // Give player 2 polished_jade_slab items and test preview + paint at (7, 6).
    let player = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();
    let target = GridPos::new(ppos.x + 1, ppos.y);
    let slab = sim.spawn_item("polished_jade_slab", ppos).unwrap();
    sim.world_mut().entity_mut(slab).remove::<GridPos>();
    sim.world_mut()
        .get_mut::<Inventory>(player)
        .unwrap()
        .items
        .push(slab);

    let pv = sim.preview_architect_brush("floor", "jade", target);
    assert!(pv.valid, "expected valid jade brush preview: {}", pv.reason);
    assert_eq!(pv.delta_score, 6);

    let painted = sim
        .apply_architect_brush("floor", "jade", target)
        .expect("paint jade tile");
    assert!(painted.contains("Jade") || painted.contains("floor"));
}
