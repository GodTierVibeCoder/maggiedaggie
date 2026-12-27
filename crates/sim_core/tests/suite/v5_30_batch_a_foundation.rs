use sim_core::components::{
    Corpse, CreatureKind, Cultivation, Dead, DirectPlayerControl, Health, HostileAi, Inventory,
    ItemKind, Qi, StableId,
};
use sim_core::content::{Element, load_mods_dir};
use sim_core::cultivation::handle_technique;
use sim_core::dao_creation::{ArtDelivery, ArtPayload, CustomArtKind, CustomArtSpec, CustomArtsRegistry};
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::systems::{GameTime, TICKS_PER_DAY};
use sim_core::species::{NonHumanState, PlayableSpecies};
use sim_core::tutorial::TutorialState;
use sim_core::wacky_mini::{maybe_trigger_organic_world_event, OrganicEventContext, WackyMiniState};
use sim_core::{GridPos, Tile, TileMap};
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

fn open_arena_sim(seed: u64) -> Simulation {
    let reg = load_mods_dir(Path::new("../../mods")).expect("load core mods");
    let mut map = TileMap::new(22, 16, Tile::Floor);
    for x in 0..22 {
        map.set(GridPos::new(x, 0), Tile::Wall);
        map.set(GridPos::new(x, 15), Tile::Wall);
    }
    for y in 0..16 {
        map.set(GridPos::new(0, y), Tile::Wall);
        map.set(GridPos::new(21, y), Tile::Wall);
    }
    let mut sim = Simulation::with_map(reg, seed, "market_town", map).expect("sim");
    let _ = sim.spawn_creature("wanderer", GridPos::new(6, 8), true).expect("player");
    sim.refresh_vision();
    sim
}

#[test]
fn batch_a_organic_events_unblocked_on_default_solo_run() {
    let mut sim = fresh_sim(2026);
    {
        let tut = sim.world().resource::<TutorialState>();
        assert!(!tut.active);
        assert_eq!(tut.chapter, 1);
    }
    sim.world_mut().resource_mut::<GameTime>().ticks = TICKS_PER_DAY * 3;
    let ppos = sim.player_pos().unwrap();
    let hostiles: Vec<_> = sim
        .world()
        .iter_entities()
        .filter(|e| e.contains::<HostileAi>() && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 6))
        .map(|e| e.id())
        .collect();
    for h in hostiles {
        let _ = sim.world_mut().despawn(h);
    }
    let mut fired = false;
    for i in 0..40u32 {
        {
            let mut wm = sim.world_mut().resource_mut::<WackyMiniState>();
            wm.organic_event_steps = 30 + i;
            wm.last_organic_event_day = 0;
        }
        if maybe_trigger_organic_world_event(sim.world_mut(), OrganicEventContext::RoadTravel) {
            fired = true;
            break;
        }
    }
    assert!(fired, "organic world event must fire on default solo run (inactive TutorialState)");
}

#[test]
fn batch_a_custom_dao_art_scales_past_core_formation_and_barehand_has_no_meridian() {
    let mut sim = open_arena_sim(4242);
    let p = sim.player().unwrap();
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(p) {
        c.realm = "core_formation".to_string();
        c.stage = 2;
    }
    sim.world_mut()
        .get_mut::<sim_core::components::DaoMastery>(p)
        .unwrap()
        .daos
        .insert("unarmed".to_string(), 240);
    sim_core::cultivation::recompute_stats(sim.world_mut(), p);
    if let Some(mut q) = sim.world_mut().get_mut::<Qi>(p) {
        q.max = q.max.max(60);
        q.current = q.max;
    }
    let spec = CustomArtSpec {
        name: "Azure Skybreaker Palm".to_string(),
        kind: CustomArtKind::MartialStrike,
        dao: "unarmed".to_string(),
        element: Some(Element::Metal),
        delivery: Some(ArtDelivery::SingleStrike),
        payloads: vec![ArtPayload::ArmorWeiyaPierce],
        power_scale: 100,
        ..Default::default()
    };
    sim.create_custom_art(spec).unwrap();
    let art_id = sim
        .world()
        .resource::<CustomArtsRegistry>()
        .techniques
        .keys()
        .next()
        .unwrap()
        .clone();
    let tdef = sim
        .world()
        .resource::<CustomArtsRegistry>()
        .techniques
        .get(&art_id)
        .unwrap()
        .clone();
    assert_eq!(tdef.meridian, None, "unarmed custom art should not be muted by a single meridian");

    let ppos = sim.player_pos().unwrap();
    let tgt_pos = GridPos::new(ppos.x + 1, ppos.y);
    let foe = sim.spawn_creature("jackal_bandit", tgt_pos, false).unwrap();
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(foe) {
        c.realm = "core_formation".to_string();
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), foe);
    if let Some(mut h) = sim.world_mut().get_mut::<Health>(foe) {
        h.max = 200;
        h.current = 200;
    }
    sim.world_mut().entity_mut(foe).insert(HostileAi);
    let hp_before = sim.world().get::<Health>(foe).unwrap().current;
    let slot = sim
        .world()
        .get::<sim_core::components::Techniques>(p)
        .unwrap()
        .0
        .iter()
        .position(|t| t == &art_id)
        .unwrap() as u8;
    handle_technique(sim.world_mut(), p, slot, tgt_pos);
    sim_core::systems::process_events(sim.world_mut());
    let hp_after = sim.world().get::<Health>(foe).map_or(0, |h| h.current);
    let dealt = hp_before - hp_after;
    assert!(dealt > 15, "Core Formation custom art should scale with innate atk (dealt {dealt})");
}

#[test]
fn batch_a_systemic_damage_kills_cleanly_without_zero_hp_zombies() {
    let mut sim = open_arena_sim(5151);
    let p = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();
    let foe = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x + 1, ppos.y), false).unwrap();
    if let Some(mut h) = sim.world_mut().get_mut::<Health>(foe) {
        h.max = 10;
        h.current = 10;
    }
    sim_core::systems::deal_systemic_damage(sim.world_mut(), foe, Some(p), 12);
    assert!(
        sim.world().get::<Dead>(foe).is_some(),
        "lethal systemic damage must mark entity Dead instead of leaving a 0-HP zombie"
    );
}

#[test]
fn batch_a_multiday_travel_runs_daily_ticks_sequentially() {
    let mut sim = fresh_sim(6060);
    let before_day = sim.world().resource::<sim_core::world_sim::WorldState>().last_simulated_day;
    sim_core::world_sim::step_background_days(sim.world_mut(), 10);
    let after_day = sim.world().resource::<sim_core::world_sim::WorldState>().last_simulated_day;
    assert_eq!(after_day, before_day + 10);
    let weather_day = sim.world().resource::<sim_core::world_depth::WorldDepthState>().last_weather_day;
    assert!(
        weather_day >= after_day,
        "multi-day step must run tick_world_depth_day across elapsed days (got {weather_day}, expected >= {after_day})"
    );
}

#[test]
fn batch_a_raise_corpse_thrall_prunes_dead_thrall_sids() {
    let mut sim = open_arena_sim(7070);
    let p = sim.player().unwrap();
    sim.world_mut().entity_mut(p).insert(NonHumanState::new(PlayableSpecies::YinGhost));
    if let Some(mut st) = sim.world_mut().get_mut::<NonHumanState>(p) {
        st.corpse_thrall_sids = vec![999_001, 999_002];
    }
    let ppos = sim.player_pos().unwrap();
    let corpse = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x + 1, ppos.y), false).unwrap();
    sim.world_mut().entity_mut(corpse).insert((Dead, Corpse { decay_ticks: 500, harvested: 0 }));
    let res = sim.raise_corpse_thrall();
    assert!(res.is_ok(), "stale dead thrall sids must be pruned before cap check: {res:?}");
    let count = sim.world().get::<NonHumanState>(p).unwrap().corpse_thrall_sids.len();
    assert_eq!(count, 1);
}

#[test]
fn batch_a_meng_po_preserves_non_human_species() {
    let mut sim = fresh_sim(8080);
    let p = sim.player().unwrap();
    sim.world_mut().entity_mut(p).insert(NonHumanState::new(PlayableSpecies::SpiritBeast));
    sim.world_mut().entity_mut(p).insert(CreatureKind("playable_spirit_beast".to_string()));
    sim.world_mut().entity_mut(p).insert(Dead);
    if let Some(mut h) = sim.world_mut().get_mut::<Health>(p) {
        h.current = 0;
    }
    sim.death_drink_meng_po().unwrap();
    let new_p = sim.player().unwrap();
    assert_eq!(
        sim_core::species::species_of(sim.world(), new_p),
        PlayableSpecies::SpiritBeast,
        "Meng Po rebirth must preserve non-human species"
    );
    assert!(sim.world().get::<DirectPlayerControl>(new_p).is_some());
}

#[test]
fn batch_a_diyu_warden_bribe_unseals_gate_immediately() {
    let mut sim = fresh_sim(9090);
    let p = sim.player().unwrap();
    sim.world_mut().entity_mut(p).insert(Dead);
    if let Some(mut h) = sim.world_mut().get_mut::<Health>(p) {
        h.current = 0;
    }
    sim.enter_diyu_underworld_trial("diyu_spectral_blade").unwrap();
    let pos = sim.player_pos().unwrap();
    let joss = sim.spawn_item("counterfeit_joss_paper", pos).unwrap();
    sim.world_mut().entity_mut(joss).remove::<GridPos>();
    if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(p) {
        inv.items.push(joss);
    }
    let _ = sim.world().get::<ItemKind>(joss);
    let _ = sim.world().get::<StableId>(p);
    sim.world_mut().resource_mut::<sim_core::continuity::DiyuContinuityState>().diyu_stage = 1;
    sim.bribe_diyu_warden_joss().unwrap();
    assert_eq!(
        sim.world().resource::<sim_core::continuity::DiyuContinuityState>().diyu_stage,
        3,
        "bribing Diyu wardens from stage 1 must immediately unseal Room 1 -> 2 -> 3"
    );
}

#[test]
fn batch_a_body_and_soul_one_turn_chunks_use_accumulator() {
    let mut sim = open_arena_sim(9191);
    let body_start = sim.world().resource::<sim_core::ascension_paths::AscensionPathsState>().tixiu.crucible_progress;
    for _ in 0..11 {
        let _ = sim.cultivate_body_chunk(1);
    }
    let body_after_11 = sim.world().resource::<sim_core::ascension_paths::AscensionPathsState>().tixiu.crucible_progress;
    assert_eq!(body_after_11, body_start, "11 single-turn body clicks must not give 11 free procs");
    let _ = sim.cultivate_body_chunk(1);
    let body_after_12 = sim.world().resource::<sim_core::ascension_paths::AscensionPathsState>().tixiu.crucible_progress;
    assert!(body_after_12 > body_start, "12th accumulated body turn must trigger 1 proc");

    let soul_start = sim.world().resource::<sim_core::ascension_paths::AscensionPathsState>().soul.soul_exp;
    for _ in 0..13 {
        let _ = sim.cultivate_soul_chunk(1);
    }
    assert_eq!(
        sim.world().resource::<sim_core::ascension_paths::AscensionPathsState>().soul.soul_exp,
        soul_start,
        "13 single-turn soul clicks must not give 13 free procs"
    );
    let _ = sim.cultivate_soul_chunk(1);
    assert!(
        sim.world().resource::<sim_core::ascension_paths::AscensionPathsState>().soul.soul_exp > soul_start,
        "14th accumulated soul turn must trigger 1 proc"
    );
}
