use sim_core::ascension_paths::{
    AscensionPathsState, BodyRegion, BodyTemperingRealm, CrucibleHazard, SoulSeveringChoice,
    YaoDharmaTotem,
};
use sim_core::components::{Body, Cultivation, Dead, Health, Inventory, PartCondition, StableId};
use sim_core::crucible_soul_depth::Phase8CultivationAction as P8;
use sim_core::cultivation::TribulationState;
use sim_core::immortal::ImmortalState;
use sim_core::surfaces::{SurfaceKind, place_surface};
use sim_core::{GridPos, Simulation, WorldConfig};

fn make_sim(seed: u64) -> Simulation {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    let reg = sim_core::load_mods_dir(&dir).expect("load mods");
    Simulation::new(
        reg,
        WorldConfig {
            seed,
            ..Default::default()
        },
    )
    .expect("new sim")
}

#[test]
fn phase8_crucibles_regions_overdrive_totem_and_limb_regrowth() {
    let mut sim = make_sim(801);
    let player = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");

    // Without any nearby wild surface or Dongfu crucible, tempering is rejected cleanly.
    let err = sim
        .phase8_action(P8::StudioTemperPhysicalCrucible(CrucibleHazard::LavaCrucible))
        .expect_err("requires real crucible");
    assert!(err.contains("Stand near"));

    // Place a wild Magma Pool adjacent -> 2.5x Crucible gain + Arms & BloodFurnace XP.
    place_surface(
        sim.world_mut(),
        GridPos::new(ppos.x + 1, ppos.y),
        SurfaceKind::MagmaPool,
        None,
    );
    let msg = sim
        .phase8_action(P8::StudioTemperPhysicalCrucible(CrucibleHazard::LavaCrucible))
        .expect("wild magma temper");
    assert!(msg.contains("2.5x"));
    let ap = sim.ascension_paths();
    assert!(ap.tixiu.crucible_progress >= 100);
    assert!(ap.tixiu.region_exp[BodyRegion::Arms.idx()] > 0);
    assert!(ap.tixiu.over_temper_streak >= 1);

    // Blood-Furnace Overdrive & Yao-King Dharma Totem.
    {
        let mut apm = sim.world_mut().resource_mut::<AscensionPathsState>();
        apm.tixiu.blood_vitality = 80;
        apm.tixiu.max_blood_vitality = 80;
        apm.tixiu.realm = BodyTemperingRealm::DragonElephantSaint;
    }
    let od = sim.phase8_action(P8::ToggleBloodFurnaceOverdrive).expect("overdrive");
    assert!(od.contains("Overdrive ignited"));
    let tot = sim
        .phase8_action(P8::ImprintYaoTotem(YaoDharmaTotem::BasaltTortoise))
        .expect("totem");
    assert!(tot.contains("Basalt Tortoise"));

    // Tier 7+ severed-limb regrowth.
    let severed_name = {
        let mut body = sim.world_mut().get_mut::<Body>(player).expect("body");
        let part = body.parts.iter_mut().find(|p| !p.internal).expect("limb");
        part.condition = PartCondition::Severed;
        part.name.clone()
    };
    let rg = sim.phase8_action(P8::RegrowSeveredLimb).expect("regrow");
    assert!(rg.contains(&severed_name));
    assert!(
        sim.world()
            .get::<Body>(player)
            .unwrap()
            .parts
            .iter()
            .all(|p| p.condition != PartCondition::Severed)
    );
}

#[test]
fn phase8_three_soul_severings_fenshen_revive_and_grid_real_soul_arts() {
    let mut sim = make_sim(802);
    let player = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");

    {
        let mut apm = sim.world_mut().resource_mut::<AscensionPathsState>();
        apm.soul.soul_tier = 6;
        apm.soul.soul_force = 90;
        apm.soul.max_soul_force = 90;
    }

    // Complete all Three Soul-Severings (1 -> 2 You Qing -> 3 Fenshen Clone).
    sim.phase8_action(P8::BeginSoulSeveringTrial(1)).expect("s1 begin");
    sim.phase8_action(P8::ResolveSoulSeveringTrial { stage: 1, choice: None })
        .expect("s1 resolve");
    sim.phase8_action(P8::BeginSoulSeveringTrial(2)).expect("s2 begin");
    sim.phase8_action(P8::ResolveSoulSeveringTrial {
        stage: 2,
        choice: Some(SoulSeveringChoice::PassionateYouQing),
    })
    .expect("s2 resolve");
    assert_eq!(sim_core::crucible_soul_depth::you_qing_sanity_floor(sim.world()), 20);

    sim.phase8_action(P8::BeginSoulSeveringTrial(3)).expect("s3 begin");
    sim.phase8_action(P8::ResolveSoulSeveringTrial { stage: 3, choice: None })
        .expect("s3 resolve");
    assert!(sim.ascension_paths().soul.fenshen_sid.is_some());
    assert!(sim.phase8_action(P8::ToggleFenshenOrder).expect("toggle").contains("Meditate"));

    // Bind a real carried weapon into Orbiting Spirit-Blade Ring.
    let wep = sim.spawn_item("spirit_iron_jian", ppos).expect("sword");
    sim.world_mut().entity_mut(wep).remove::<GridPos>();
    let wep_sid = sim.world().get::<StableId>(wep).expect("sid").0;
    sim.world_mut().get_mut::<Inventory>(player).expect("inv").items.push(wep);
    sim.phase8_action(P8::BindSpiritBlade(wep_sid)).expect("bind blade");
    assert_eq!(sim.ascension_paths().soul.bound_blade_sids, vec![wep_sid]);
    sim.phase8_action(P8::UnbindSpiritBlade(wep_sid)).expect("unbind blade");
    assert!(sim.ascension_paths().soul.bound_blade_sids.is_empty());

    // Out-of-Body Yin-Soul & Mirror Lotus Decoys.
    sim.phase8_action(P8::ToggleOutOfBodyYinSoul).expect("yin out");
    assert!(sim.ascension_paths().soul.yin_soul_turns > 0);
    sim.phase8_action(P8::ToggleOutOfBodyYinSoul).expect("yin back");
    assert_eq!(sim.ascension_paths().soul.yin_soul_turns, 0);
    sim.phase8_action(P8::SpawnMirrorLotusDecoys).expect("decoys");
    assert!(!sim.ascension_paths().soul.decoy_sids.is_empty());

    // Fenshen clone saves player from lethal blow.
    assert!(sim_core::crucible_soul_depth::try_soul_fenshen_vessel_revive(sim.world_mut(), player));
    assert!(sim.world().get::<Dead>(player).is_none());
    assert!(sim.ascension_paths().soul.fenshen_sid.is_none());
}

#[test]
fn phase8_ascension_storm_fist_shatter_and_earth_bound_defiance() {
    let mut sim = make_sim(803);
    let player = sim.player().expect("player");
    {
        let mut apm = sim.world_mut().resource_mut::<AscensionPathsState>();
        apm.tixiu.realm = BodyTemperingRealm::ShatterVoidBodyGod;
        apm.tixiu.blood_vitality = 100;
        apm.tixiu.max_blood_vitality = 100;
        let mut c = sim.world_mut().get_mut::<Cultivation>(player).expect("cult");
        c.realm = "tribulation_transcendence".to_string();
        let mut hp = sim.world_mut().get_mut::<Health>(player).expect("hp");
        hp.max = 2000;
        hp.current = 2000;
    }

    sim.phase8_action(P8::SummonNineHeavensAscension).expect("summon 9-wave storm");
    assert!(sim.world().resource::<TribulationState>().ascension_storm);
    sim.phase8_action(P8::ToggleFistShatterThunderStance).expect("fist shatter");
    assert!(sim.world().resource::<TribulationState>().fist_shatter_stance);

    // Tick through all waves (delay_ticks + 9 waves) while keeping HP healthy.
    for _ in 0..12 {
        if let Some(mut hp) = sim.world_mut().get_mut::<Health>(player) {
            hp.current = hp.max;
        }
        sim_core::cultivation::tick_tribulation(sim.world_mut());
    }
    assert!(sim.world().resource::<TribulationState>().bolts_punched > 0);
    assert!(sim.world().resource::<ImmortalState>().celestial_gate_open);

    // Choose Earth-Bound Sovereign defiance -> permanent Ascension Dao Stele & Court heat.
    let defy = sim.phase8_action(P8::DefyCelestialGateEarthBound).expect("defy gate");
    assert!(defy.contains("Earth-Bound Sovereign"));
    let imm = sim.world().resource::<ImmortalState>();
    assert!(imm.earth_bound_sovereign);
    assert!(!imm.celestial_gate_open);
    assert_eq!(imm.ascension_steles.len(), 1);
    assert!(
        sim.world()
            .resource::<sim_core::family::ClanState>()
            .ancestors
            .iter()
            .any(|a| a.epithet == "Earth-Bound Patriarch")
    );
}

#[test]
fn phase8_body_god_gate_ascension_and_arms_wall_smash() {
    use sim_core::grid::{Direction, Tile, TileMap};
    use sim_core::Action;

    // 1. Pure Body-God at mortal Qi realm can open & step through Golden Celestial Gate.
    let mut sim = make_sim(804);
    let player = sim.player().expect("player");
    {
        let mut apm = sim.world_mut().resource_mut::<AscensionPathsState>();
        apm.tixiu.realm = BodyTemperingRealm::ShatterVoidBodyGod;
        apm.tixiu.region_tiers[BodyRegion::Arms.idx()] = 4;
        let mut c = sim.world_mut().get_mut::<Cultivation>(player).expect("cult");
        c.realm = "mortal".to_string();
        let mut hp = sim.world_mut().get_mut::<Health>(player).expect("hp");
        hp.max = 2000;
        hp.current = 2000;
    }

    // Verify Arms Tier 4+ bumping an interior wall converts it to Tile::Floor.
    let ppos = sim.player_pos().expect("pos");
    let east = ppos.step(Direction::E);
    {
        let mut map = sim.world_mut().resource_mut::<TileMap>();
        assert!(east.x > 0 && east.x + 1 < map.width() && east.y > 0 && east.y + 1 < map.height());
        map.set(east, Tile::Wall);
    }
    sim.submit(Action::Move(Direction::E));
    let _ = sim.advance_until_input();
    assert_eq!(sim.tile_map().get(east), Tile::Floor);

    // Open & step through the Golden Celestial Gate directly as a mortal-Qi Body God.
    sim.world_mut().resource_mut::<ImmortalState>().celestial_gate_open = true;
    let res = sim.phase8_action(P8::StepThroughCelestialGate).expect("gate ascend");
    assert!(res.contains("Jade Cloud Lower Heaven"));
    let imm = sim.world().resource::<ImmortalState>();
    assert!(imm.ascended);
    assert_eq!(imm.current_world, "jade_cloud_heaven");
    assert_eq!(imm.ascension_steles.len(), 1);
    assert!(
        sim.world()
            .resource::<sim_core::family::ClanState>()
            .ancestors
            .iter()
            .any(|a| a.epithet == "Living Patriarch")
    );
}
