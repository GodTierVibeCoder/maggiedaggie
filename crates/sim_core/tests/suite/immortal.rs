//! M8 Ascension & the Immortal Realm:
//! - Mortal culmination -> Ascension Tribulation -> True Immortal -> Immortal Monarch
//! - Multiple worlds (`[[world]]`) with dense immortal qi & differential time ratios vs Mortal Jianghu
//! - Heavenly Court ministries/offices (`[[office]]`), examinations, merit, patronage, factions, edicts, purges, and wars
//! - Ascended ancestors & descendants across worlds + save/replay completeness

use sim_core::components::{Cultivation, Health, Qi};
use sim_core::content::Tier;
use sim_core::family::ClanState;
use sim_core::{Action, AdvanceOutcome, ContentRegistry, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn worlds_offices_and_immortal_content_load_cleanly() {
    let reg = content();
    assert!(reg.worlds.contains_key("mortal_jianghu"));
    assert!(reg.worlds.contains_key("jade_cloud_heaven"));
    assert!(reg.worlds.contains_key("empyrean_court_capital"));
    assert!(reg.offices.contains_key("thunder_patrol_envoy"));
    assert!(reg.offices.contains_key("empyrean_grand_regent"));
    assert!(reg.methods.get("empyrean_monarch_canon").is_some_and(|m| m.max_realm == "immortal_monarch"));
}

#[test]
fn ascension_tribulation_enters_immortal_realm_and_accelerates_cultivation() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 42, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let player = sim.controlled_creature().unwrap();

    // Bring hero to Peak Tribulation Transcendence (last mortal realm & stage).
    let tt_stage = content().realms["tribulation_transcendence"].last_stage();
    let tt_req = content().realms["tribulation_transcendence"].progress_per_stage;
    {
        let mut cult = sim.world_mut().get_mut::<Cultivation>(player).unwrap();
        cult.realm = "tribulation_transcendence".to_string();
        cult.stage = tt_stage;
        cult.progress = tt_req;
        cult.method = Some("azure_cloud_sutra".to_string());
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    let max_hp = sim.world().get::<Health>(player).unwrap().max;
    let max_qi = sim.world().get::<Qi>(player).unwrap().max;
    sim.world_mut().get_mut::<Health>(player).unwrap().current = max_hp;
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = max_qi;

    // Summon Nine-Heavens Ascension Tribulation!
    sim.ascend_to_immortal_realm().unwrap();
    sim.advance_until_input();

    assert!(sim.immortal_state().ascended);
    assert_eq!(sim.immortal_state().current_world, "jade_cloud_heaven");
    assert_eq!(sim.world().get::<Cultivation>(player).unwrap().realm, "true_immortal");
    assert_eq!(sim.world().get::<Cultivation>(player).unwrap().method.as_deref(), Some("empyrean_monarch_canon"));
    assert_eq!(sim.world().resource::<ClanState>().ancestors.len(), 1);
    assert_eq!(content().realms["immortal_monarch"].tier, Tier::Immortal);

    // Meditation in Immortal World benefits from 250% qi density.
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 0;
    sim.submit(Action::Meditate);
    sim.advance_until_input();
    assert!(sim.world().get::<Qi>(player).unwrap().current > 100);
}

#[test]
fn multi_world_time_flow_kinship_ascension_and_heavenly_court_politics_work_and_replay() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 88, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let player = sim.controlled_creature().unwrap();

    // Prepare Hero at Peak Tribulation Transcendence cleanly without poking ImmortalState directly
    // except initial mortal readiness (then test all replayable immortal commands!).
    let tt_stage = content().realms["tribulation_transcendence"].last_stage();
    let tt_req = content().realms["tribulation_transcendence"].progress_per_stage;
    {
        let mut cult = sim.world_mut().get_mut::<Cultivation>(player).unwrap();
        cult.realm = "tribulation_transcendence".to_string();
        cult.stage = tt_stage;
        cult.progress = tt_req;
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    let max_hp = sim.world().get::<Health>(player).unwrap().max;
    let max_qi = sim.world().get::<Qi>(player).unwrap().max;
    sim.world_mut().get_mut::<Health>(player).unwrap().current = max_hp;
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = max_qi;

    sim.ascend_to_immortal_realm().unwrap();
    sim.take_celestial_exam().unwrap();
    assert!(sim.immortal_state().merit >= 50);

    sim.claim_court_office("jade_ledger_scribe").unwrap();
    sim.pledge_court_faction("orthodox_court").unwrap();

    // Travel up to Empyrean Jade Capital (36x mortal time ratio!).
    sim.travel_world("empyrean_court_capital").unwrap();
    assert_eq!(sim.immortal_state().current_world, "empyrean_court_capital");

    // Enter 1 year of Immortal Seclusion at Empyrean Jade Capital (36x mortal time ratio) ->
    // 36 mortal years elapse below, nurturing breakthroughs & mortal kinship ascensions!
    sim.submit(Action::Seclude(1));
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    assert!(sim.immortal_state().mortal_years_elapsed >= 36);
    assert!(!sim.immortal_state().ascended_kin.is_empty(), "mortal descendants/cultivators ascended across time");

    // Claim Rank 4 General using legal exam + patronage + ascension merit, then declare Crusade Edict!
    sim.claim_court_office("astral_banner_captain").unwrap();
    sim.issue_heavenly_edict(1).unwrap();
    assert!(sim.immortal_state().celestial_war_active);

    // Save / load preserves full ImmortalState + stored planes + ascended kin identically!
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());
}
