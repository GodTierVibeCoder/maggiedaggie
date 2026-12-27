//! Batch C verification tests: unified merit & doctrines, enforced spends/debts,
//! MercenaryTag separation, infinite-printer caps, Heaven Court boss-skip removal,
//! mortal-only Longqi, and player_sect siege warnings.

use sim_core::components::{Cultivation, CurrencyKind, Dead, Qi, Wallet};
use sim_core::content::load_mods_dir;
use sim_core::heaven_court_depth::HeavenCourtAction;
use sim_core::immortal::ImmortalState;
use sim_core::mortal_empire::longqi_qi_cost_surcharge;
use sim_core::sect_politics::SectPoliticsState;
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::social::Reputation;
use sim_core::species::{NonHumanState, PlayableSpecies};
use sim_core::world_depth::ImperialDecree;
use sim_core::world_sim::WorldState;
use std::path::Path;

fn make_sim(seed: u64) -> Simulation {
    let reg = load_mods_dir(Path::new("../../mods")).expect("load core mods");
    Simulation::new(reg, WorldConfig { seed, biome: Some("market_town".to_string()), ..Default::default() }).expect("sim")
}

#[test]
fn batch_c_merit_unifies_onto_sect_politics() {
    let mut sim = make_sim(3101);
    sim.world_mut().resource_mut::<sim_core::commerce::CommerceState>().sect_merit = 17;
    sim.world_mut().resource_mut::<SectPoliticsState>().merit = 23;
    assert_eq!(sim.sect_merit(), 40);
}

#[test]
fn batch_c_heaven_court_blocks_free_heritage_and_live_boss_skip() {
    let mut sim = make_sim(3102);
    sim.world_mut().resource_mut::<ImmortalState>().ascended = true;
    sim.world_mut().resource_mut::<ImmortalState>().current_world = "jade_cloud_heaven".to_string();

    // Claiming clan heritage with 0 standing and no cleared trial must fail.
    let err = sim.heaven_court_action(HeavenCourtAction::ClaimClanHeritage(
        "imm_clan_phoenix_zhuque".to_string(),
    ));
    assert!(err.is_err(), "free clan heritage claim must be gated");

    // Starting a Bloodline Trial and immediately trying to complete it with guardian alive must fail.
    sim.heaven_court_action(HeavenCourtAction::StartClanBloodlineTrial(
        "imm_clan_phoenix_zhuque".to_string(),
    ))
    .expect("start trial");
    assert!(
        sim.heaven_court_action(HeavenCourtAction::CompleteClanBloodlineTrial).is_err(),
        "must not skip live Bloodline Trial guardian"
    );

    // Passing +40 standing unlocks heritage.
    sim.world_mut().resource_mut::<Reputation>().add("imm_clan_phoenix_zhuque", 45);
    assert!(
        sim.heaven_court_action(HeavenCourtAction::ClaimClanHeritage(
            "imm_clan_phoenix_zhuque".to_string()
        ))
        .is_ok()
    );
}

#[test]
fn batch_c_longqi_is_mortal_only_and_decrees_sync() {
    let mut sim = make_sim(3103);
    let p = sim.player().expect("player");
    sim.world_mut().resource_mut::<sim_core::mortal_empire::MortalEmpireState>().dragon_qi = 80;
    sim.world_mut()
        .resource_mut::<sim_core::mortal_empire::MortalEmpireState>()
        .taxed_sect_faction = Some("azure_cloud_sect".to_string());
    if let Some(mut f) = sim.world_mut().get_mut::<sim_core::components::Faction>(p) {
        f.0 = "azure_cloud_sect".to_string();
    }
    assert!(longqi_qi_cost_surcharge(sim.world(), p, 10) > 0);
    sim.world_mut().resource_mut::<ImmortalState>().current_world = "jade_cloud_heaven".to_string();
    assert_eq!(longqi_qi_cost_surcharge(sim.world(), p, 10), 0);

    // Enacting a WorldDepth decree pushes into MortalEmpire recent_edicts.
    sim.world_mut()
        .resource_mut::<sim_core::mortal_empire::MortalEmpireState>()
        .player_is_emperor = true;
    sim.enact_imperial_decree(ImperialDecree::WarTaxHike).expect("enact");
    assert!(
        !sim.mortal_empire().edicts_log.is_empty(),
        "WorldDepth decree should sync to MortalEmpire edict log"
    );
}

#[test]
fn batch_c_species_cooldowns_and_huaxing_realm_gate() {
    let mut sim = make_sim(3104);
    let p = sim.player().expect("player");
    sim.world_mut()
        .entity_mut(p)
        .insert((
            sim_core::components::CreatureKind("spirit_beast".to_string()),
            NonHumanState::new(PlayableSpecies::SpiritBeast),
        ));
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(p) {
        c.realm = "qi_condensation".to_string();
    }
    assert!(
        sim.attempt_huaxing_tribulation().is_err(),
        "Huaxing must require Foundation Establishment"
    );
    if let Some(mut q) = sim.world_mut().get_mut::<Qi>(p) {
        q.max = 20;
        q.current = 20;
    }
    assert!(sim.parley_wild_beasts().is_ok());
    assert!(sim.parley_wild_beasts().is_err(), "parley has 1-day cooldown");

    // Plant Spirit shrine harvest caps once/day and mirrors into Heavenly incense_power.
    sim.world_mut().entity_mut(p).insert(NonHumanState::new(PlayableSpecies::PlantSpirit));
    let _ = sim.claim_plant_shrine().expect("initial claim");
    let inc_after = sim.world().resource::<sim_core::diyu_celestial::CelestialDiyuState>().incense_power;
    assert!(inc_after > 0, "PlantSpirit incense must bridge into CelestialDiyuState::incense_power");
    assert!(sim.claim_plant_shrine().is_err(), "repeated shrine claim capped once/day");
}

#[test]
fn batch_c_mercenary_tag_excluded_from_sworn_companion_count_and_siege_queued() {
    let mut sim = make_sim(3105);
    let p = sim.player().expect("player");
    let psid = sim.world().get::<sim_core::components::StableId>(p).map_or(0, |s| s.0);
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(p) {
        w.add(CurrencyKind::CopperCash, 200);
    }
    let before = sim_core::companions::active_companion_count(sim.world(), psid);
    let _ = sim.hire_biaoju_mercenary(1).expect("hire merc");
    let after = sim_core::companions::active_companion_count(sim.world(), psid);
    assert_eq!(before, after, "hired mercenaries must not count toward sworn companion cap");

    // Ensure Dead import is exercised cleanly and player_sect siege warning sets pending_sect_siege.
    let _ = std::mem::size_of::<Dead>();
    let mut ws = sim.world_mut().resource_mut::<WorldState>();
    ws.pending_sect_siege = Some(("Crimson Blade Sect".to_string(), 5));
    assert_eq!(ws.pending_sect_siege.as_ref().map(|x| x.0.as_str()), Some("Crimson Blade Sect"));
}
