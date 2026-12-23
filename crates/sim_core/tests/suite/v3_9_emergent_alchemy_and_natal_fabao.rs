use sim_core::components::{Cultivation, Inventory, ItemInstance, ItemKind};
use sim_core::persona_stats::PersonaStats;
use sim_core::natal_alchemy::{
    CauldronFire, NatalAlchemyAction, QuenchMedium, natal_fabao_combat_bonus,
};
use sim_core::{ContentRegistry, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn v3_9_emergent_alchemy_cauldron_blast_quenching_and_natal_fabao_spirit_work() {
    let reg = content();
    let mut sim = Simulation::new(reg.clone(), WorldConfig { seed: 309, ..Default::default() }).unwrap();
    sim.advance_until_input();

    let p = sim.player().unwrap();
    // 1. Brewing without any herb or beast core fails; carrying real herbs consumes them cleanly.
    assert!(
        sim.natal_alchemy_action(NatalAlchemyAction::BrewEmergentCauldron(CauldronFire::SteadyFlame)).is_err(),
        "cauldron should require an unlocked herb or beast core"
    );
    let ppos = sim.player_pos().unwrap();
    for _ in 0..2 {
        let herb = sim.spawn_item("lingzhi", ppos).unwrap();
        sim.submit(sim_core::Action::PickUp(herb));
        sim.advance_until_input();
    }
    sim.natal_alchemy_action(NatalAlchemyAction::BrewEmergentCauldron(CauldronFire::SteadyFlame)).unwrap();
    sim.natal_alchemy_action(NatalAlchemyAction::BrewEmergentCauldron(CauldronFire::HeavenlyOverdrive)).unwrap();
    assert_eq!(sim.natal_alchemy().cauldron_explosions, 1);
    let has_slag = sim.world().get::<Inventory>(p).unwrap().items.iter().any(|it| {
        sim.world().get::<ItemKind>(*it).is_some_and(|k| k.0 == "hallucinogenic_pill_slag")
    });
    assert!(has_slag, "cauldron explosion should yield hallucinogenic_pill_slag");

    // 2. Custom quenching refines equipped gear & adds ItemHistory provenance.
    sim.natal_alchemy_action(NatalAlchemyAction::CustomQuenchGear(QuenchMedium::TribulationLightningQuench)).unwrap();
    let wep = sim.world().get::<sim_core::components::Body>(p).unwrap().equipped().next().unwrap();
    let inst = sim.world().get::<ItemInstance>(wep).unwrap();
    assert!(inst.refinement >= 1);
    assert!(inst.history.as_ref().is_some_and(|h| h.provenance_events.iter().any(|ev| ev.contains("Lightning"))));

    // 3. Natal Treasure (Benming Fabao) + Embodied Artifact Spirit avatar, rogue twist & shatter backlash!
    sim.natal_alchemy_action(NatalAlchemyAction::ForgeOrNurtureNatalFabao).unwrap();
    sim.natal_alchemy_action(NatalAlchemyAction::ProjectArtifactSpiritAvatar).unwrap();
    let (fdmg, farm) = natal_fabao_combat_bonus(sim.world(), p);
    assert!(fdmg >= 7 && farm >= 2);

    // Go rogue then shatter -> Dantian backlash hurts HP & resets bonus until reforged!
    sim.natal_alchemy_action(NatalAlchemyAction::TriggerRogueOrShatterTest).unwrap();
    assert!(sim.natal_alchemy().natal.rogue_masterless);
    sim.natal_alchemy_action(NatalAlchemyAction::TriggerRogueOrShatterTest).unwrap();
    assert!(sim.natal_alchemy().natal.shattered);
    sim.natal_alchemy_action(NatalAlchemyAction::ForgeOrNurtureNatalFabao).unwrap();
    assert!(!sim.natal_alchemy().natal.shattered);

    // 4. Memory Puppets, Gu Jar, Yao Hotpot & Aged Wine, Banquets, Zither + Calligraphy.
    sim.natal_alchemy_action(NatalAlchemyAction::RefineMemoryCorpsePuppet).unwrap();
    assert_eq!(sim.natal_alchemy().puppets.len(), 1);

    sim.natal_alchemy_action(NatalAlchemyAction::CultivateHundredVenomGu).unwrap();
    sim.natal_alchemy_action(NatalAlchemyAction::CultivateHundredVenomGu).unwrap();
    assert_eq!(sim.natal_alchemy().gu_rank, 2);

    sim.natal_alchemy_action(NatalAlchemyAction::CookYaoHotpotAndWine).unwrap();
    assert_eq!(sim.natal_alchemy().buried_wines, 1);

    sim.natal_alchemy_action(NatalAlchemyAction::HostSectBanquet(false)).unwrap();
    let karma_before = sim.world().get::<Cultivation>(p).unwrap().karma;
    sim.natal_alchemy_action(NatalAlchemyAction::HostSectBanquet(true)).unwrap();
    assert_eq!(sim.world().get::<Cultivation>(p).unwrap().karma, karma_before - 20);

    let san_before = sim.world().get::<PersonaStats>(p).unwrap().sanity;
    sim.natal_alchemy_action(NatalAlchemyAction::PlayZitherAndCalligraphy(false)).unwrap();
    assert!(sim.world().get::<PersonaStats>(p).unwrap().sanity > san_before);
    assert!(sim.natal_alchemy().calligraphy_harmony_pct >= 12);

    // 5. Save/Load & Replay determinism.
    let mut rec = Simulation::new(reg.clone(), WorldConfig { seed: 904, ..Default::default() }).unwrap();
    rec.advance_until_input();
    rec.natal_alchemy_action(NatalAlchemyAction::ForgeOrNurtureNatalFabao).unwrap();
    rec.natal_alchemy_action(NatalAlchemyAction::ProjectArtifactSpiritAvatar).unwrap();
    rec.natal_alchemy_action(NatalAlchemyAction::CultivateHundredVenomGu).unwrap();
    rec.natal_alchemy_action(NatalAlchemyAction::RefineMemoryCorpsePuppet).unwrap();
    rec.natal_alchemy_action(NatalAlchemyAction::CookYaoHotpotAndWine).unwrap();
    rec.natal_alchemy_action(NatalAlchemyAction::PlayZitherAndCalligraphy(true)).unwrap();

    let h = rec.state_hash();
    let save = rec.save();
    let loaded = SaveGame::from_json(&save.to_json()).unwrap();
    assert_eq!(Simulation::load(reg.clone(), &loaded).unwrap().state_hash(), h);
    let rlog = rec.replay_log().expect("replay").clone();
    assert_eq!(Simulation::replay(reg, &rlog).unwrap().state_hash(), h);
}
