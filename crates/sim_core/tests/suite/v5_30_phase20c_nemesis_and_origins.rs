//! Phase 20C (`v0.5.30`): Diverse multi-faction Nemeses, social feud minting,
//! Day-1 hunter fix, 16 Upbringing Origins, and 32 Enclave-routed Scenarios.

use sim_core::nemesis::mint_social_nemesis;
use sim_core::skills::{SkillId, skill_level};
use sim_core::social::Reputation;
use sim_core::species::PlayableSpecies;
use sim_core::{
    CharacterSpec, ContentRegistry, CustomFamilyMemberSpec, CustomFamilyRelation,
    FamilyMemberTier, FamilyStartPlacement, Simulation, WorldConfig, character_backgrounds,
};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn seeded_nemesis_board_spans_multiple_factions_and_non_humans() {
    let sim = Simulation::new(content(), WorldConfig { seed: 20301, ..Default::default() }).expect("sim");
    let board = sim.nemesis_board();
    assert!(board.records.len() >= 7, "expected >=7 diverse rivals, got {}", board.records.len());
    let factions: BTreeSet<&str> = board.records.iter().map(|r| r.faction.as_str()).collect();
    assert!(factions.len() >= 5, "expected >=5 distinct factions, got {factions:?}");
    assert!(board.records.iter().any(|r| r.faction == "enclave_yao_court"));
    assert!(board.records.iter().any(|r| r.faction == "enclave_ghost_town"));
    assert!(board.records.iter().any(|r| r.faction == "enclave_mohist_vault"));
    assert!(board.records.iter().all(|r| !r.knows_player && r.revealed == 0 && r.grudge == 0));
}

#[test]
fn social_feuds_and_custom_rival_mint_real_nemeses() {
    let mut sim = Simulation::new(
        content(),
        WorldConfig {
            seed: 20302,
            character: Some(CharacterSpec {
                custom_family: vec![CustomFamilyMemberSpec {
                    name: "Lin Rival".into(),
                    relation: CustomFamilyRelation::Rival,
                    sex: sim_core::components::Sex::Male,
                    age: 20,
                    tier: FamilyMemberTier::Mortal,
                    placement: FamilyStartPlacement::DistantSect,
                    spirit_root: None,
                    portrait_seed: None,
                    portrait_override: None,
                    obsessive: false,
                }],
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .expect("sim");
    assert!(
        sim.nemesis_board().records.iter().any(|r| r.name == "Lin Rival" && r.knows_player),
        "custom family Rival must join NemesisBoard immediately"
    );

    let nid = mint_social_nemesis(
        sim.world_mut(),
        "Broken Fiancée",
        "sect_disciple",
        "azure_cloud_sect",
        55,
        "broken engagement duel pact",
    )
    .expect("minted");
    assert_eq!(sim.nemesis_board().get(nid).unwrap().grudge, 55);
    // Re-minting same name escalates grudge rather than duplicating.
    let nid2 = mint_social_nemesis(sim.world_mut(), "Broken Fiancée", "sect_disciple", "azure_cloud_sect", 25, "second slight").unwrap();
    assert_eq!(nid, nid2);
    assert_eq!(sim.nemesis_board().get(nid).unwrap().grudge, 80);
}

#[test]
fn hunted_scenario_spawns_real_jackal_bandit_pursuer() {
    let sim = Simulation::new(
        content(),
        WorldConfig {
            seed: 20303,
            character: Some(CharacterSpec {
                scenario: Some("hunted_blood_defector".into()),
                unbound_sandbox: true,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .expect("sim");
    let has_marked = sim
        .world()
        .iter_entities()
        .any(|e| e.contains::<sim_core::nemesis::NemesisMark>());
    assert!(has_marked, "hunted_blood_defector should spawn a physical NemesisMark pursuer (jackal_bandit)");
}

#[test]
fn sixteen_upbringing_origins_apply_skills_copper_and_enclave_rep() {
    let bgs = character_backgrounds();
    assert_eq!(bgs.len(), 16, "expected 16 upbringing origins");
    for bg in bgs {
        assert!(!bg.role_tag.is_empty(), "{} missing role_tag", bg.id);
    }
    let mut sim = Simulation::new(
        content(),
        WorldConfig {
            seed: 20304,
            character: Some(CharacterSpec {
                background: Some("yao_valley_orphan".into()),
                unbound_sandbox: true,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .expect("sim");
    let p = sim.player().unwrap();
    assert!(skill_level(sim.world(), p, SkillId::BeastWhispering) >= 3);
    assert!(sim.world().resource::<Reputation>().get("enclave_yao_court") >= 12);
}

#[test]
fn thirty_two_scenarios_route_non_humans_to_enclaves_and_new_scenarios_work() {
    let reg = content();
    assert_eq!(reg.scenarios.len(), 32, "expected 32 scenarios total");

    let yao_sim = Simulation::new(
        content(),
        WorldConfig {
            seed: 20305,
            character: Some(CharacterSpec {
                scenario: Some("feral_mountain_yao".into()),
                unbound_sandbox: true,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .expect("yao sim");
    assert_eq!(yao_sim.player_species(), PlayableSpecies::SpiritBeast);
    let cur_fac = yao_sim.world_state().sites[yao_sim.world_state().current_site as usize].faction.clone();
    assert_eq!(cur_fac, "enclave_yao_court", "Spirit Beast scenario should route into Yao Court enclave");

    let prince_sim = Simulation::new(
        content(),
        WorldConfig {
            seed: 20306,
            character: Some(CharacterSpec {
                scenario: Some("fallen_imperial_prince".into()),
                unbound_sandbox: true,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .expect("prince sim");
    assert!(
        prince_sim
            .nemesis_board()
            .records
            .iter()
            .any(|r| r.name.contains("Censor Imperialis Yan")),
        "Exiled Prince should mint Censor Nemesis"
    );
}
