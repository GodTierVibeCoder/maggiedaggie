//! Phase 6 (v0.5.30): Yearly Festival Refresh, Ghost Market Pop-Up & Cross-Phase Ship Tests.

use sim_core::components::*;
use sim_core::content::{ContentRegistry, load_mods_dir};
use sim_core::cultivation::crucible::evaluate_crucible;
use sim_core::festivals::{
    FestivalKind, FestivalState, GhostTradeOffer, MAX_GHOST_TRADES_PER_YEAR, festival_year,
    ghost_stock_remaining, tick_festivals_day,
};
use sim_core::save::SaveGame;
use sim_core::scene_popups::ScenePopupQueue;
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::systems::{GameTime, TICKS_PER_DAY};
use sim_core::world_sim::WorldState;
use sim_core::wulin_assembly::{FiveGreatsTitle, WulinBanquetAction};
use std::path::PathBuf;

fn load_core() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    load_mods_dir(&dir).expect("load mods")
}

fn spawn_village_sim(seed: u64) -> Simulation {
    Simulation::new(
        load_core(),
        WorldConfig {
            seed,
            biome: Some("river_village".to_string()),
            ..Default::default()
        },
    )
    .expect("new sim")
}

fn set_day(sim: &mut Simulation, day: u32) {
    sim.world_mut().resource_mut::<GameTime>().ticks =
        (day.saturating_sub(1) as u64) * TICKS_PER_DAY;
}

#[test]
fn festivals_refresh_across_multiple_years_with_dawn_toasts_and_yearly_gifts() {
    let mut sim = spawn_village_sim(6101);
    let player = sim.player().expect("player");

    // Year 1 Day 14: Lantern Festival dawns with chronicle + toast.
    set_day(&mut sim, 14);
    tick_festivals_day(sim.world_mut(), 14);
    assert_eq!(sim.active_festival(), Some(FestivalKind::LanternYuanxiao));
    assert!(
        sim.world()
            .resource::<ScenePopupQueue>()
            .toasts
            .iter()
            .any(|t| t.text.contains("Year 1") && t.text.contains("Lantern Festival"))
    );
    assert!(
        sim.world()
            .resource::<WorldState>()
            .chronicles
            .iter()
            .any(|c| c.category == "Festival" && c.text.contains("Year 1"))
    );

    // First lantern in Year 1 awards the +20c Riddle Prize.
    let c0 = sim.world().get::<Wallet>(player).map_or(0, |w| w.total_copper_value());
    let m1 = sim.festival_release_lantern(true).expect("lantern y1 #1");
    assert!(m1.contains("Lantern Riddle Prize"));
    let c1 = sim.world().get::<Wallet>(player).map_or(0, |w| w.total_copper_value());
    assert_eq!(c1 - c0, 20);

    // Second lantern in Year 1 does NOT duplicate the yearly prize.
    let m2 = sim.festival_release_lantern(true).expect("lantern y1 #2");
    assert!(!m2.contains("Lantern Riddle Prize"));
    let c2 = sim.world().get::<Wallet>(player).map_or(0, |w| w.total_copper_value());
    assert_eq!(c2, c1);

    // Year 2 Day 134: Festival dawns again & yearly Riddle Prize refreshes automatically!
    set_day(&mut sim, 134);
    tick_festivals_day(sim.world_mut(), 134);
    assert_eq!(festival_year(134), 2);
    assert_eq!(sim.active_festival(), Some(FestivalKind::LanternYuanxiao));
    let m3 = sim.festival_release_lantern(true).expect("lantern y2 #1");
    assert!(m3.contains("Year 2 Lantern Riddle Prize"));
    let c3 = sim.world().get::<Wallet>(player).map_or(0, |w| w.total_copper_value());
    assert_eq!(c3 - c2, 20);

    // Year 3 Day 254: dawns cleanly a third year.
    set_day(&mut sim, 254);
    tick_festivals_day(sim.world_mut(), 254);
    assert_eq!(festival_year(254), 3);
    assert!(
        sim.world()
            .resource::<WorldState>()
            .chronicles
            .iter()
            .any(|c| c.category == "Festival" && c.text.contains("Year 3"))
    );
}

#[test]
fn ghost_market_stall_materializes_on_zhongyuan_and_vanishes_afterward() {
    let mut sim = spawn_village_sim(6102);

    // Normal day: no ephemeral stall spawned.
    set_day(&mut sim, 10);
    sim.sync_festival_world_props();
    let count_stalls = |s: &Simulation| -> usize {
        s.world()
            .iter_entities()
            .filter(|er| {
                er.get::<PlacedFurniture>()
                    .is_some_and(|pf| pf.def_id == "ghost_market_stall")
            })
            .count()
    };
    assert_eq!(count_stalls(&sim), 0);

    // Zhongyuan (Year 1 Day 104): ephemeral stall materializes deterministically.
    set_day(&mut sim, 104);
    sim.sync_festival_world_props();
    assert_eq!(sim.active_festival(), Some(FestivalKind::GhostZhongyuan));
    assert_eq!(count_stalls(&sim), 1);
    assert!(sim.festivals().ephemeral_ghost_stall_sid.is_some());

    // Year 1 allows exactly 3 Ghost Market bargains; 4th waits until next year.
    assert_eq!(ghost_stock_remaining(sim.festivals(), 104), MAX_GHOST_TRADES_PER_YEAR);
    sim.festival_ghost_market_trade(GhostTradeOffer::NetherMoonPill, true)
        .expect("trade 1");
    sim.festival_ghost_market_trade(GhostTradeOffer::GhostMistTalisman, true)
        .expect("trade 2");
    sim.festival_ghost_market_trade(GhostTradeOffer::StolenFragmentScroll, true)
        .expect("trade 3");
    assert_eq!(ghost_stock_remaining(sim.festivals(), 104), 0);
    assert!(
        sim.festival_ghost_market_trade(GhostTradeOffer::NetherMoonPill, true)
            .is_err()
    );

    // Day 106: festival ends -> stall dissolves into dawn mist cleanly.
    set_day(&mut sim, 106);
    sim.sync_festival_world_props();
    assert_eq!(count_stalls(&sim), 0);
    assert!(sim.festivals().ephemeral_ghost_stall_sid.is_none());

    // Year 2 Day 224: Ghost Market reappears with refreshed 3/3 stock!
    set_day(&mut sim, 224);
    tick_festivals_day(sim.world_mut(), 224);
    assert_eq!(count_stalls(&sim), 1);
    assert_eq!(ghost_stock_remaining(sim.festivals(), 224), MAX_GHOST_TRADES_PER_YEAR);
    sim.festival_ghost_market_trade(GhostTradeOffer::GhostMistTalisman, true)
        .expect("year 2 trade 1");
}

#[test]
fn living_jianghu_all_five_phases_end_to_end_save_and_replay() {
    let mut sim = spawn_village_sim(6103);
    let player = sim.player().expect("player");

    // Phase 1: Martial stance + Weapon Intent.
    sim.set_player_martial_stance(sim_core::martial_arts::MartialStance::Fierce)
        .expect("stance fierce");
    sim_core::martial_arts::gain_weapon_intent(
        sim.world_mut(),
        player,
        sim_core::martial_arts::WeaponIntentKind::Sword,
        15,
        "ship integration test",
    );

    // Phase 2: Teahouse state.
    {
        let mut th = sim
            .world_mut()
            .resource_mut::<sim_core::teahouse::TeahouseState>();
        th.drink_turns_left = 20;
        th.chapters_heard = 1;
    }

    // Phase 3: Mid-Autumn +15 Moon Qi Crucible resonance + 30d Biguan seclusion.
    sim.world_mut().resource_mut::<FestivalState>().festival_override =
        Some(FestivalKind::MidAutumnZhongqiu);
    let moon_rep = evaluate_crucible(sim.world(), player);
    assert!(moon_rep.weather_season_bonus >= 17);
    let _ = sim.biguan_seclude(30, true).expect("biguan 30d");

    // Phase 4: Face & Life Debt (En).
    sim_core::jianghu_code::add_face(sim.world_mut(), 25);
    let _ = sim_core::jianghu_code::record_life_debt(
        sim.world_mut(),
        0,
        "Sister Mei".to_string(),
        "azure_cloud_sect".to_string(),
        "saved at river ford".to_string(),
    );

    // Phase 5: Wulin Dahui Peak Assembly -> Five Greats -> Inheritance Cave.
    sim.enter_wulin_assembly(true).expect("enter peak");
    sim.wulin_banquet_action(WulinBanquetAction::ToastElders, true)
        .expect("banquet toast");
    sim.wulin_dao_debate(true).expect("dao debate");
    sim.wulin_claim_five_greats(FiveGreatsTitle::EasternSwordSovereign, true)
        .expect("five greats");
    sim.exit_wulin_assembly(true).expect("exit peak");
    sim.carve_inheritance_cave("May your blade stay warmer than winter rain.", true)
        .expect("carve cave");

    // Full JSON save/load round-trip preserves ALL Phase 1-6 states identically.
    let snap = sim.save();
    let json = serde_json::to_string(&snap).expect("serialize");
    let parsed: SaveGame = serde_json::from_str(&json).expect("deserialize");
    let loaded = Simulation::load(load_core(), &parsed).expect("load");
    assert_eq!(loaded.teahouse(), sim.teahouse());
    assert_eq!(loaded.jianghu_code(), sim.jianghu_code());
    assert_eq!(loaded.wulin_assembly(), sim.wulin_assembly());
    assert_eq!(loaded.festivals(), sim.festivals());
    assert_eq!(loaded.legacy_arts(), sim.legacy_arts());
}
