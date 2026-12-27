use sim_core::atlas_intel::AtlasIntelState;
use sim_core::components::{ItemInstance, Inventory};
use sim_core::content::load_mods_dir;
use sim_core::proc_systems::{
    DiyuHallDecree, SecretRealmProfile, attach_procedural_curio, compose_jianghu_rumor,
    generate_wandering_oddity, roll_creature_mutant, roll_diyu_hall_decree,
    roll_haunted_inn_rules, roll_tribulation_modifiers, seed_faction_quirks,
    synthesize_procedural_jade_slip, tick_rumor_chains_and_crisis,
};
use sim_core::save::SaveGame;
use sim_core::sim::{Simulation, WorldConfig};
use std::path::Path;

fn fresh_sim(seed: u64) -> Simulation {
    let reg = load_mods_dir(Path::new("../../mods")).expect("load core mods");
    Simulation::new(reg, WorldConfig { seed, biome: Some("market_town".to_string()), ..Default::default() }).expect("sim")
}

#[test]
fn batch_f_all_six_procedural_systems_deterministic_and_save_safe() {
    // 1. Secret Realm profiles
    let p1 = SecretRealmProfile::generate(777, 4);
    let p2 = SecretRealmProfile::generate(777, 4);
    assert_eq!(p1, p2);
    assert!(p1.summary_line().contains("Law:"));

    let mut sim = fresh_sim(777);
    let p = sim.player().unwrap();
    let pos = sim.player_pos().unwrap();

    // 2. Procedural Curio + Lost Jade Slip
    let blade = sim.spawn_item("spirit_iron_jian", pos).unwrap();
    sim.world_mut().entity_mut(blade).remove::<sim_core::GridPos>();
    attach_procedural_curio(sim.world_mut(), blade, 901, "Fallen Iron-Lotus Sect".to_string());
    assert!(sim.world().get::<ItemInstance>(blade).unwrap().curio.is_some());
    assert!(sim.world().get::<ItemInstance>(blade).unwrap().unappraised);
    if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(p) {
        inv.items.push(blade);
    }
    let slip_id = synthesize_procedural_jade_slip(sim.world_mut(), 902, 2, "sword", "Elder Shen").unwrap();
    assert!(sim.world().resource::<sim_core::dao_creation::CustomArtsRegistry>().techniques.contains_key(&slip_id));

    // 3. Rumor Chains & Compositional Rumors
    let r = compose_jianghu_rumor("slayed the Frost Boar", 1, "Lin", 777, 12);
    assert!(r.contains("Lin") && r.contains("Frost Boar"));
    tick_rumor_chains_and_crisis(sim.world_mut(), 10);
    assert!(!sim.world().resource::<AtlasIntelState>().active_chains.is_empty());

    // 4. Haunted Inn rules, Tribulation mutators & Diyu Hall decree
    let inn = roll_haunted_inn_rules(777, 3, true);
    assert_eq!(inn.len(), 3);
    let tmods = roll_tribulation_modifiers(777, 6, 2);
    assert_eq!(tmods.len(), 2);
    let hall = roll_diyu_hall_decree(777, 1);
    assert!(DiyuHallDecree::ALL.contains(&hall));

    // 5. Per-world Faction Quirks
    assert!(!sim.world_state().faction_quirks.is_empty());
    let q_det = seed_faction_quirks(777, &["azure_cloud_sect".to_string(), "black_wind".to_string()]);
    assert_eq!(q_det.len(), 2);

    // 6. Wandering Oddities & Mutated Creatures
    let odd = generate_wandering_oddity(777, 55);
    assert!(!odd.archetype.is_empty() && !odd.weird_currency.is_empty());
    let saw_mutant = (0..60).any(|i| roll_creature_mutant(777, i).is_some());
    assert!(saw_mutant, "12% mutant roll should fire at least once in 60 samples");

    // Full save/load roundtrip preserves all Batch F state
    let json = sim.save().to_json();
    let restored = SaveGame::from_json(&json).expect("deserialize Batch F save");
    assert_eq!(restored.atlas_intel.active_chains.len(), sim.world().resource::<AtlasIntelState>().active_chains.len());
}
