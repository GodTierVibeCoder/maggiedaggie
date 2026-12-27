use sim_core::components::{Cultivation, Health, Qi};
use sim_core::content::load_mods_dir;
use sim_core::heaven_court_depth::{HeavenCourtDepthState, heaven_heritage_bonuses};
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::species::{NonHumanState, PlayableSpecies};
use std::path::Path;

fn fresh_sim(seed: u64) -> Simulation {
    let reg = load_mods_dir(Path::new("../../mods")).expect("load core mods");
    let cfg = WorldConfig {
        seed,
        biome: Some("market_town".to_string()),
        ..WorldConfig::default()
    };
    Simulation::new(reg, cfg).expect("spawn market_town sim")
}

#[test]
fn batch_b_bridging_manuals_and_deviation_mutations_exist() {
    let reg = load_mods_dir(Path::new("../../mods")).expect("load core mods");
    for (method_id, expected_realm) in [
        ("gilded_cauldron_verse", "core_formation"),
        ("nine_abyss_spirit_sutra", "soul_transformation"),
        ("void_severing_blade_manual", "void_refinement"),
        ("primordial_wood_integration_canon", "body_integration"),
        ("mahayana_star_scroll", "mahayana"),
        ("jade_cloud_entry_verse", "earth_immortal"),
    ] {
        let m = reg.methods.get(method_id).unwrap_or_else(|| panic!("missing method {method_id}"));
        assert_eq!(m.max_realm, expected_realm);
    }
    for realm in reg.realms.values() {
        if realm.order >= 6 {
            assert!(
                !realm.deviation_mutations.is_empty(),
                "realm {} (order {}) must have deviation_mutations",
                realm.id,
                realm.order
            );
        }
    }
    // Check Order 10 -> 11 speed inversion is fixed (true_immortal stage req > trib_trans).
    let tt = &reg.realms["tribulation_transcendence"];
    let ti = &reg.realms["true_immortal"];
    assert!(
        ti.progress_per_stage >= tt.progress_per_stage * 4,
        "true_immortal ({}) should account for immortal qi density vs trib_trans ({})",
        ti.progress_per_stage,
        tt.progress_per_stage
    );
    // Missing set pieces exist.
    for iid in [
        "celestial_cloud_greaves",
        "diyu_yama_bracers",
        "diyu_yama_greaves",
        "diyu_yama_boots",
    ] {
        assert!(reg.items.contains_key(iid), "missing gear piece {iid}");
    }
}

#[test]
fn batch_b_heritage_and_species_scale_past_mortal() {
    let mut sim = fresh_sim(1313);
    let p = sim.player().unwrap();
    sim.world_mut()
        .resource_mut::<HeavenCourtDepthState>()
        .claimed_heritages
        .push("phoenix_nirvana_flame".to_string());
    let (hp_mortal, dmg_mortal, _, _) = heaven_heritage_bonuses(sim.world(), p);
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(p) {
        c.realm = "true_immortal".to_string();
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), p);
    let (hp_imm, dmg_imm, _, _) = heaven_heritage_bonuses(sim.world(), p);
    assert!(hp_imm > hp_mortal * 20, "True Immortal heritage HP ({hp_imm}) must scale far above mortal ({hp_mortal})");
    assert!(dmg_imm > dmg_mortal * 20, "True Immortal heritage DMG ({dmg_imm}) must scale far above mortal ({dmg_mortal})");

    sim.world_mut().entity_mut(p).insert(NonHumanState::new(PlayableSpecies::PlantSpirit));
    if let Some(mut q) = sim.world_mut().get_mut::<Qi>(p) {
        q.current = q.max;
    }
    let _ = sim.world().get::<Health>(p);
    let atk_scale = sim_core::cultivation::realm_scale_atk(sim.world(), p);
    assert!(atk_scale > 1000, "realm_scale_atk should scale for True Immortal (got {atk_scale})");
}

#[test]
fn batch_b_heaven_opening_pill_breakthrough_aid_capped() {
    let mut sim = fresh_sim(1414);
    let p = sim.player().unwrap();
    let pos = sim.player_pos().unwrap();
    for _ in 0..8 {
        let pill = sim.spawn_item("heaven_opening_pill", pos).unwrap();
        sim_core::items::handle_used(sim.world_mut(), p, pill);
    }
    let aid = sim.world().get::<Cultivation>(p).unwrap().breakthrough_aid;
    assert!(aid <= 35, "pill breakthrough_aid must cap at <= 35 (got {aid})");
}
