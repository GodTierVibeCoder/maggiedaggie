use sim_core::ascension_paths::{
    AscensionPathAction, BodyTemperingRealm, CrucibleHazard, apply_xinmo_counter_exposure,
    tixiu_incinerates_poison_and_possession,
};
use sim_core::components::{Cultivation, Health, PartCondition, PillToxicity, SpiritRoot, StableId};
use sim_core::species::{PlayableSpecies, is_socially_disguised};
use sim_core::{CharacterSpec, ContentRegistry, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn v3_6_rootless_body_tempering_all_9_realms_shackles_incineration_and_thunder_punch() {
    let reg = content();
    let mut sim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 306,
            character: Some(CharacterSpec {
                scenario: Some("rootless_body_temperer".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    sim.advance_until_input();

    let p = sim.player().unwrap();
    // Scenario grants `no_root` (0% Spirit Root) AND verify Shattered Dantian still permits Ti Xiu ascension!
    assert_eq!(sim.world().get::<SpiritRoot>(p).unwrap().0, "no_root");
    let _ = sim_core::meridians::injure_dantian(sim.world_mut(), p);
    if let Some(mut body) = sim.world_mut().get_mut::<sim_core::components::Body>(p) {
        for part in &mut body.parts {
            if part.kind == "dantian" {
                part.condition = PartCondition::Severed;
            }
        }
    }

    // 500 kg Black-Iron Shackles burden speed while worn and trigger kinetic burst when unlatched.
    sim.ascension_path_action(AscensionPathAction::ToggleWeightedShackles).unwrap();
    assert!(sim.ascension_paths().tixiu.shackles_worn);
    sim.ascension_path_action(AscensionPathAction::ToggleWeightedShackles).unwrap();
    assert!(!sim.ascension_paths().tixiu.shackles_worn);
    assert!(sim.ascension_paths().tixiu.unlatched_burst_turns > 0);

    // V0.5.12: Raw Feast / Blood Bath without catalysts must be rejected!
    if let Some(mut inv) = sim.world_mut().get_mut::<sim_core::components::Inventory>(p) {
        inv.items.clear();
    }
    assert!(sim.ascension_path_action(AscensionPathAction::FeastBeastMeat).is_err());
    assert!(sim.ascension_path_action(AscensionPathAction::BoilingYaoBloodBath).is_err());

    // Climb Realms 1 -> 8 via real catalysts, rest/cooldowns, and Marrow-Fire trials.
    assert!(!tixiu_incinerates_poison_and_possession(sim.world(), p));
    let give_item = |s: &mut Simulation, id: &str| {
        let pos = s.player_pos().unwrap();
        let e = s.spawn_item(id, pos).unwrap();
        s.world_mut().entity_mut(e).remove::<sim_core::grid::GridPos>();
        s.world_mut().get_mut::<sim_core::components::Inventory>(p).unwrap().items.push(e);
    };
    for step in 0..8 {
        let haz = match step % 3 {
            0 => CrucibleHazard::LavaCrucible,
            1 => CrucibleHazard::GlacierAbyss,
            _ => CrucibleHazard::TitanGravity,
        };
        let mut guard = 0;
        while sim.ascension_paths().tixiu.crucible_progress
            < sim.ascension_paths().tixiu.realm.required_crucible()
        {
            guard += 1;
            assert!(guard < 250, "too many tempering cycles at step {step}");
            // Heal between intense crucible sessions & let cooldown elapse.
            if let Some(mut h) = sim.world_mut().get_mut::<Health>(p) {
                h.current = h.max;
            }
            sim.world_mut().resource_mut::<sim_core::systems::GameTime>().ticks += 100;
            give_item(&mut sim, "beast_core");
            sim.ascension_path_action(AscensionPathAction::FeastBeastMeat).unwrap();
            give_item(&mut sim, "yao_blood_tub_essence");
            sim.ascension_path_action(AscensionPathAction::BoilingYaoBloodBath).unwrap();
            if let Some(mut h) = sim.world_mut().get_mut::<Health>(p) {
                h.current = h.max;
            }
            sim.ascension_path_action(AscensionPathAction::TemperInHazard(haz)).unwrap();
        }
        if let Some(mut h) = sim.world_mut().get_mut::<Health>(p) {
            h.current = h.max;
        }
        if sim.ascension_paths().tixiu.realm.tier() >= 3 {
            give_item(&mut sim, "beast_core");
        }
        sim.ascension_path_action(AscensionPathAction::BreakthroughBodyRealm).unwrap();
    }
    assert_eq!(sim.ascension_paths().tixiu.realm, BodyTemperingRealm::UndyingMartialSaint);
    // Blood-Furnace+ incinerates pill toxicity & resists hostile possession!
    assert!(tixiu_incinerates_poison_and_possession(sim.world(), p));
    assert!(sim.world().get::<Health>(p).unwrap().max > 100);

    // Using toxic pills now adds 0 PillToxicity!
    let tox_before = sim.world().get::<PillToxicity>(p).map_or(0, |t| t.0);
    let pos = sim.player_pos().unwrap();
    let pill = sim.spawn_item("qi_gathering_pill", pos).unwrap();
    sim.world_mut().entity_mut(pill).remove::<sim_core::grid::GridPos>();
    sim.world_mut().get_mut::<sim_core::components::Inventory>(p).unwrap().items.push(pill);
    sim.submit(sim_core::Action::Use(pill));
    sim.advance();
    assert_eq!(sim.world().get::<PillToxicity>(p).map_or(0, |t| t.0), tox_before);

    // Punch Ascension Sky-Thunder barehanded into Shatter-Void Body God & Immortal Ascension!
    sim.ascension_path_action(AscensionPathAction::PunchAscensionThunder).unwrap();
    assert_eq!(sim.ascension_paths().tixiu.realm, BodyTemperingRealm::ShatterVoidBodyGod);
    assert!(sim.world().resource::<sim_core::immortal::ImmortalState>().ascended);
}

#[test]
fn v3_6_pure_soul_sovereign_and_playable_xinmo_mind_sea_and_replay_determinism() {
    let reg = content();
    let mut sim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 604,
            character: Some(CharacterSpec {
                scenario: Some("parasitic_heart_demon".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    sim.advance_until_input();

    let p = sim.player().unwrap();
    assert_eq!(sim.player_species(), PlayableSpecies::HeartDemon);
    assert!(!sim.ascension_paths().xinmo.seized_body);

    // 1. Pure Soul Sovereign: refine soul sense (requires EXP + cooldown), astral project secrets, Illusion Domain, Telekinetic Blades.
    let give_soul_item = |s: &mut Simulation, who: bevy_ecs::prelude::Entity| {
        let pos = s.player_pos().unwrap();
        let e = s.spawn_item("spirit_stone", pos).unwrap();
        s.world_mut().entity_mut(e).remove::<sim_core::grid::GridPos>();
        s.world_mut().get_mut::<sim_core::components::Inventory>(who).unwrap().items.push(e);
    };
    give_soul_item(&mut sim, p);
    sim.ascension_path_action(AscensionPathAction::RefineSoulSense).unwrap();
    assert_eq!(sim.ascension_paths().soul.soul_tier, 0, "Single refine should build soul_exp before tier promotion");
    // Cooldown prevents instant double-refine spam!
    assert!(sim.ascension_path_action(AscensionPathAction::RefineSoulSense).is_err());
    sim.world_mut().resource_mut::<sim_core::systems::GameTime>().ticks += 150;
    give_soul_item(&mut sim, p);
    sim.ascension_path_action(AscensionPathAction::RefineSoulSense).unwrap();
    sim.ascension_path_action(AscensionPathAction::AstralNightProjection).unwrap();
    sim.ascension_path_action(AscensionPathAction::CastIllusionDomain).unwrap();
    sim.ascension_path_action(AscensionPathAction::FormTelekineticBladeArray).unwrap();
    assert_eq!(sim.ascension_paths().soul.soul_tier, 1);
    assert!(sim.ascension_paths().soul.telekinetic_blades >= 2);

    // 2. Whisper into host flaws -> enter playable Mind-Sea Arena -> conquer Natal Soul Avatar -> seize vessel!
    sim.ascension_path_action(AscensionPathAction::WhisperHostFlaw).unwrap();
    sim.ascension_path_action(AscensionPathAction::WhisperHostFlaw).unwrap();
    sim.ascension_path_action(AscensionPathAction::WhisperHostFlaw).unwrap();
    assert!(sim.ascension_paths().xinmo.erosion >= 85);

    sim.ascension_path_action(AscensionPathAction::EnterMindSea).unwrap();
    assert!(sim.ascension_paths().xinmo.in_mind_sea);
    assert_eq!(sim.world().resource::<sim_core::sim::ActiveBiome>().0, "mind_sea_arena");

    // Conquer Mind-Sea, returning cleanly to river_village with host vessel & Foundation realm!
    sim.ascension_path_action(AscensionPathAction::ConquerOrExitMindSea).unwrap();
    assert!(!sim.ascension_paths().xinmo.in_mind_sea);
    assert!(sim.ascension_paths().xinmo.seized_body);
    assert_eq!(sim.world().get::<Cultivation>(p).unwrap().realm, "foundation_establishment");
    assert!(is_socially_disguised(sim.world(), p));

    // Thunder / Body-Furnace counter degrades Xinmo masquerade, recoverable via MaintainMasquerade.
    apply_xinmo_counter_exposure(sim.world_mut(), p, true);
    apply_xinmo_counter_exposure(sim.world_mut(), p, true);
    apply_xinmo_counter_exposure(sim.world_mut(), p, true);
    assert!(!is_socially_disguised(sim.world(), p));
    sim.ascension_path_action(AscensionPathAction::MaintainMasquerade).unwrap();
    sim.ascension_path_action(AscensionPathAction::MaintainMasquerade).unwrap();
    assert!(is_socially_disguised(sim.world(), p));

    // Demon-Seed body-hopping!
    sim.ascension_path_action(AscensionPathAction::PlantDemonSeed).unwrap();
    sim.ascension_path_action(AscensionPathAction::BodyHopDemonSeed).unwrap();
    assert_eq!(sim.ascension_paths().xinmo.demon_seeds, 0);

    // Verify normal cultivator can enter Mind-Sea, slay shadow, purge heart_demon, or switch to ContinueAsHeartDemon.
    let mut norm = Simulation::new(reg.clone(), WorldConfig { seed: 605, ..Default::default() }).unwrap();
    norm.advance_until_input();
    let np = norm.player().unwrap();
    norm.world_mut().get_mut::<Cultivation>(np).unwrap().heart_demon = 45;
    norm.ascension_path_action(AscensionPathAction::EnterMindSea).unwrap();
    // Slay any shadow entities in arena & exit purified.
    let shadows: Vec<_> = norm
        .world()
        .iter_entities()
        .filter(|e| e.get::<sim_core::components::CreatureKind>().is_some_and(|k| k.0 == "heart_demon_shadow"))
        .map(|e| (e.id(), e.get::<StableId>().map_or(0, |s| s.0)))
        .collect();
    for (se, _) in shadows {
        if let Some(mut hp) = norm.world_mut().get_mut::<Health>(se) {
            hp.current = 0;
        }
        norm.world_mut().entity_mut(se).insert(sim_core::components::Dead);
    }
    norm.ascension_path_action(AscensionPathAction::ConquerOrExitMindSea).unwrap();
    assert_eq!(norm.world().get::<Cultivation>(np).unwrap().heart_demon, 10);

    // Optional continuation on Tribulation soul-loss as Heart Demon.
    norm.ascension_path_action(AscensionPathAction::ContinueAsHeartDemon).unwrap();
    assert_eq!(norm.player_species(), PlayableSpecies::HeartDemon);

    // Full recorded-action Replay & Save/Load determinism check.
    let mut rec = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 606,
            character: Some(CharacterSpec {
                scenario: Some("parasitic_heart_demon".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    rec.advance_until_input();
    rec.ascension_path_action(AscensionPathAction::RefineSoulSense).unwrap();
    rec.ascension_path_action(AscensionPathAction::WhisperHostFlaw).unwrap();
    rec.ascension_path_action(AscensionPathAction::WhisperHostFlaw).unwrap();
    rec.ascension_path_action(AscensionPathAction::WhisperHostFlaw).unwrap();
    rec.ascension_path_action(AscensionPathAction::EnterMindSea).unwrap();
    rec.ascension_path_action(AscensionPathAction::ConquerOrExitMindSea).unwrap();
    rec.ascension_path_action(AscensionPathAction::PlantDemonSeed).unwrap();
    rec.ascension_path_action(AscensionPathAction::BodyHopDemonSeed).unwrap();

    let h = rec.state_hash();
    let save = rec.save();
    let loaded = SaveGame::from_json(&save.to_json()).unwrap();
    assert_eq!(Simulation::load(reg.clone(), &loaded).unwrap().state_hash(), h);
    let rlog = rec.replay_log().expect("replay").clone();
    assert_eq!(Simulation::replay(reg, &rlog).unwrap().state_hash(), h);
}
