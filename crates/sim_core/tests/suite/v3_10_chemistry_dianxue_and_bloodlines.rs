use sim_core::components::{Cultivation, InnatePhysiques, Wallet};
use sim_core::martial_medicine::{AcupointKind, AoeShape, MartialMedicineAction};
use sim_core::surfaces::{FivePhaseReaction, SurfaceKind, SurfaceMap};
use sim_core::{ContentRegistry, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn v3_10_five_phase_chemistry_dianxue_leash_physician_and_bloodline_entombment_work() {
    let reg = content();
    let mut sim = Simulation::new(reg.clone(), WorldConfig { seed: 310, ..Default::default() }).unwrap();
    sim.advance_until_input();

    let p = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();

    // 1. Five-Phase Tile Chemistry: conductive lightning, steam fog/ice, ignited alcohol, shattered pillar, midnight corpses.
    sim.martial_medicine_action(MartialMedicineAction::TriggerTileChemistry(FivePhaseReaction::LightningOverWater)).unwrap();
    assert_eq!(sim.world().resource::<SurfaceMap>().get(ppos).map(|c| c.kind), Some(SurfaceKind::Water));
    sim.martial_medicine_action(MartialMedicineAction::TriggerTileChemistry(FivePhaseReaction::FreezeOrSteam)).unwrap();
    assert_eq!(sim.world().resource::<SurfaceMap>().get(ppos).map(|c| c.kind), Some(SurfaceKind::IceSheet));
    sim.martial_medicine_action(MartialMedicineAction::TriggerTileChemistry(FivePhaseReaction::FreezeOrSteam)).unwrap();
    assert_eq!(sim.world().resource::<SurfaceMap>().get(ppos).map(|c| c.kind), Some(SurfaceKind::SteamFog));
    sim.martial_medicine_action(MartialMedicineAction::TriggerTileChemistry(FivePhaseReaction::IgniteAlcoholGourd)).unwrap();
    assert_eq!(sim.world().resource::<SurfaceMap>().get(ppos).map(|c| c.kind), Some(SurfaceKind::Fire));
    sim.martial_medicine_action(MartialMedicineAction::TriggerTileChemistry(FivePhaseReaction::ShatterCavePillar)).unwrap();
    sim.martial_medicine_action(MartialMedicineAction::TriggerTileChemistry(FivePhaseReaction::RaiseMidnightJiangshi)).unwrap();

    // 2. Dianxue Acupoints + Delayed Rupture + 30-Day Three-Corpse Brain Pill leash + Physician Acupuncture.
    sim.martial_medicine_action(MartialMedicineAction::DianxueStrike(AcupointKind::MuteMeridian)).unwrap();
    sim.martial_medicine_action(MartialMedicineAction::DianxueStrike(AcupointKind::RootLegs)).unwrap();
    sim.martial_medicine_action(MartialMedicineAction::DianxueStrike(AcupointKind::DelayedInternalRupture)).unwrap();
    sim.martial_medicine_action(MartialMedicineAction::DianxueStrike(AcupointKind::DelayedInternalRupture)).unwrap();
    assert_eq!(sim.martial_medicine().delayed_rupture_detonations, 1);

    sim.martial_medicine_action(MartialMedicineAction::AdministerThreeCorpseLeash).unwrap();
    assert_eq!(sim.martial_medicine().leashed_servants[0].days_remaining, 30);

    let cop0 = sim.world().get::<Wallet>(p).unwrap().copper;
    sim.martial_medicine_action(MartialMedicineAction::PhysicianAcupuncture(false)).unwrap();
    assert!(sim.world().get::<Wallet>(p).unwrap().copper > cop0);
    sim.martial_medicine_action(MartialMedicineAction::PhysicianAcupuncture(true)).unwrap();
    assert_eq!(sim.martial_medicine().covert_flaws_planted, 1);

    // 3. Combo Chains, Bloodline-Locked Secret Arts, Bloodline Purity 100% Atavism & Dual Physique, Spirit-Ice Entombment.
    assert!(sim.martial_medicine_action(MartialMedicineAction::CastBloodlineSecretArt).is_err());
    sim.martial_medicine_action(MartialMedicineAction::ExecuteComboStrike(AoeShape::Line)).unwrap();
    sim.martial_medicine_action(MartialMedicineAction::ExecuteComboStrike(AoeShape::Cone)).unwrap();
    sim.martial_medicine_action(MartialMedicineAction::ExecuteComboStrike(AoeShape::Ring)).unwrap();
    assert_eq!(sim.martial_medicine().combo_chain, 3);

    let prog0 = sim.world().get::<Cultivation>(p).unwrap().progress;
    assert!(prog0 > 0);
    sim.martial_medicine_action(MartialMedicineAction::TemperAndBreedBloodline).unwrap();
    sim.martial_medicine_action(MartialMedicineAction::TemperAndBreedBloodline).unwrap();
    sim.martial_medicine_action(MartialMedicineAction::TemperAndBreedBloodline).unwrap();
    assert_eq!(sim.martial_medicine().bloodline_purity_pct, 100);
    assert!(sim.martial_medicine().atavism_awakened);
    assert!(sim.martial_medicine().dual_physique_bred);
    assert!(!sim.world().get::<InnatePhysiques>(p).unwrap().0.is_empty());

    sim.martial_medicine_action(MartialMedicineAction::CastBloodlineSecretArt).unwrap();
    sim.martial_medicine_action(MartialMedicineAction::EntombInSpiritIce(40)).unwrap();
    assert_eq!(sim.martial_medicine().entombed_years_total, 40);

    // 4. Save/Load & Replay determinism.
    let mut rec = Simulation::new(reg.clone(), WorldConfig { seed: 1004, ..Default::default() }).unwrap();
    rec.advance_until_input();
    rec.martial_medicine_action(MartialMedicineAction::DianxueStrike(AcupointKind::MuteMeridian)).unwrap();
    rec.martial_medicine_action(MartialMedicineAction::AdministerThreeCorpseLeash).unwrap();
    rec.martial_medicine_action(MartialMedicineAction::ExecuteComboStrike(AoeShape::Ring)).unwrap();
    rec.martial_medicine_action(MartialMedicineAction::TemperAndBreedBloodline).unwrap();
    rec.martial_medicine_action(MartialMedicineAction::CastBloodlineSecretArt).unwrap();
    rec.martial_medicine_action(MartialMedicineAction::EntombInSpiritIce(20)).unwrap();

    let h = rec.state_hash();
    let save = rec.save();
    let loaded = SaveGame::from_json(&save.to_json()).unwrap();
    assert_eq!(Simulation::load(reg.clone(), &loaded).unwrap().state_hash(), h);
    let rlog = rec.replay_log().expect("replay").clone();
    assert_eq!(Simulation::replay(reg, &rlog).unwrap().state_hash(), h);
}
