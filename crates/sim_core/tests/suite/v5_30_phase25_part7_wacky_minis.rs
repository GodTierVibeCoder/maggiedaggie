//! Phase 25 (Part VII): 6 Brand-New Wacky Mini-Systems tests.
//! Deterministic fixed-seed verification across MLM pyramids, Old Beggar scam-manual roulette,
//! Haunted Roadside Inns, Jianghu Tabloid Broadsheets, Cursed Estate-Sale Mystery Boxes,
//! Weather Betting & Spirit-Umbrella Cartels, and full Save/Load persistence.

use sim_core::components::{
    Cultivation, CurrencyKind, DisguisedOldMonster, DisplayName, HostileAi, Inventory, ItemKind,
    Wallet,
};
use sim_core::content::load_mods_dir;
use sim_core::crime_justice::CrimeJusticeState;
use sim_core::save::SaveGame;
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::titles_epithets::EarnedTitles;
use sim_core::wacky_mini::{is_rain_cartel_active, tick_wacky_mini_day};
use sim_core::world_depth::{WeatherKind, forecast_province_weather, tick_world_depth_day};
use sim_core::worldgen::ClimateProvince;
use std::path::Path;

fn fresh_sim(seed: u64) -> Simulation {
    let reg = load_mods_dir(Path::new("../../mods")).expect("load core mods");
    let cfg = WorldConfig {
        seed,
        biome: Some("market_town".to_string()),
        ..WorldConfig::default()
    };
    let mut sim = Simulation::new(reg, cfg).expect("spawn market_town sim");
    if let Some(player) = sim.player()
        && let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player)
    {
        w.receive_copper_value(1000);
        w.add(CurrencyKind::SpiritStone, 5);
    }
    sim
}

#[test]
fn part7_mlm_recruits_daily_dividend_and_bust() {
    let mut sim = fresh_sim(2501);
    let player = sim.player().expect("player");
    let prog_before = sim.world().get::<Cultivation>(player).map_or(0, |c| c.progress);

    assert!(sim.mlm_buy_starter_kit().expect("starter").contains("Rank 1"));
    assert!(sim.wacky_mini().mlm_active);
    let has_slip = sim.world().get::<Inventory>(player).is_some_and(|inv| {
        inv.items
            .iter()
            .any(|&e| sim.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "downline_jade_slip"))
    });
    assert!(has_slip);

    // Recruit 3 disciples -> Rank 2, then run daily tick for passive dividend.
    for _ in 0..3 {
        let _ = sim.mlm_recruit_disciple().expect("recruit");
    }
    assert_eq!(sim.wacky_mini().mlm_rank, 2);
    assert!(sim.wacky_mini().mlm_heat >= 60);

    tick_wacky_mini_day(sim.world_mut(), 2);
    let prog_after = sim.world().get::<Cultivation>(player).map_or(0, |c| c.progress);
    assert!(prog_after > prog_before, "expected MLM passive Qi dividend");

    // Harvest once more -> heat crosses >= 80 -> busted! Reset, sticky epithet, town heat, hostile avengers.
    let _ = sim.mlm_harvest_now().expect("harvest triggers bust");
    assert!(!sim.wacky_mini().mlm_active);
    assert_eq!(sim.wacky_mini().mlm_busts, 1);
    let titles = sim.world().get::<EarnedTitles>(player).expect("titles");
    assert!(
        titles.true_epithets.iter().any(|e| e.id == "pyramid_qi_swindler"),
        "expected sticky pyramid_qi_swindler epithet"
    );
    let has_bailiff = sim.world().iter_entities().any(|er| {
        er.contains::<HostileAi>()
            && er.get::<DisplayName>().is_some_and(|d| d.0.contains("Law-Enforcement Hall Bailiff"))
    });
    assert!(has_bailiff, "expected Law-Enforcement Hall Bailiff spawned on bust");
    let heat_total: u64 = sim
        .world()
        .resource::<CrimeJusticeState>()
        .ledgers
        .values()
        .map(|l| l.unmasked_heat_copper)
        .sum();
    assert!(heat_total >= 45);
}

#[test]
fn part7_old_beggar_roulette_all_three_branches() {
    let mut sim = fresh_sim(2502);
    let player = sim.player().expect("player");

    // 80% scam branch.
    let m1 = sim.buy_old_beggar_manual_with_roll(1, 25).expect("scam roll");
    assert!(m1.contains("Foot-Massage"));
    assert_eq!(sim.wacky_mini().beggar_scams_bought, 1);
    assert!(
        sim.world()
            .get::<EarnedTitles>(player)
            .is_some_and(|t| t.true_epithets.iter().any(|e| e.id == "gullible_junior"))
    );

    // 15% flawed draft branch.
    let m2 = sim.buy_old_beggar_manual_with_roll(2, 88).expect("flawed roll");
    assert!(m2.contains("Toad-Breathing"));

    // 5% genuine Heaven-grade lost scripture jackpot.
    let m3 = sim.buy_old_beggar_manual_with_roll(3, 98).expect("jackpot roll");
    assert!(m3.contains("JACKPOT"));
    assert_eq!(sim.wacky_mini().beggar_jackpots, 1);
    assert!(
        sim.world()
            .get::<EarnedTitles>(player)
            .is_some_and(|t| t.true_epithets.iter().any(|e| e.id == "beggar_alley_fated_one"))
    );
}

#[test]
fn part7_haunted_inn_obey_and_break_paths() {
    let mut sim = fresh_sim(2503);
    let player = sim.player().expect("player");

    // Path A: Obey all 3 wooden-board rules -> rare Yin loot + epithet.
    let _ = sim.enter_haunted_roadside_inn().expect("enter inn");
    assert_eq!(sim.wacky_mini().haunted_inn_rules.len(), 3);
    assert!(sim.haunted_inn_resolve_step(true).expect("step 1").contains("1/3"));
    assert!(sim.haunted_inn_resolve_step(true).expect("step 2").contains("2/3"));
    assert!(sim.haunted_inn_resolve_step(true).expect("step 3").contains("Dawn breaks"));
    assert_eq!(sim.wacky_mini().haunted_inn_stays_survived, 1);
    let has_incense = sim.world().get::<Inventory>(player).is_some_and(|inv| {
        inv.items
            .iter()
            .any(|&e| sim.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "soul_cleansing_incense"))
    });
    assert!(has_incense);
    assert!(
        sim.world()
            .get::<EarnedTitles>(player)
            .is_some_and(|t| t.true_epithets.iter().any(|e| e.id == "midnight_rule_keeper"))
    );

    // Path B: Break a midnight rule -> angry shadow innkeeper ghost boss + sticky epithet.
    let _ = sim.enter_haunted_roadside_inn().expect("re-enter inn");
    let broke = sim.haunted_inn_resolve_step(false).expect("break rule");
    assert!(broke.contains("Room-4 Shadow Innkeeper"));
    assert!(
        sim.world()
            .get::<EarnedTitles>(player)
            .is_some_and(|t| t.true_epithets.iter().any(|e| e.id == "inn_rule_breaker"))
    );
    let has_boss = sim.world().iter_entities().any(|er| {
        er.contains::<HostileAi>()
            && er.get::<DisplayName>().is_some_and(|d| d.0 == "Room-4 Shadow Innkeeper")
    });
    assert!(has_boss);
}

#[test]
fn part7_jianghu_tabloid_dynamic_hooks_and_item_use() {
    let mut sim = fresh_sim(2504);
    sim_core::wacky_mini::push_tabloid_hook(
        sim.world_mut(),
        "cauldron_boom",
        "Apprentice launches alchemy lid straight through roof!",
    );
    let bought = sim.buy_jianghu_tabloid().expect("buy tabloid");
    assert!(bought.contains("Issue #1"));
    assert_eq!(sim.wacky_mini().tabloids_bought, 1);
    assert!(
        sim.wacky_mini()
            .tabloid_headlines
            .iter()
            .any(|h| h.body.contains("alchemy lid") && !h.rival_comment.is_empty())
    );
    // 7-day cycle publishes Issue #2.
    tick_wacky_mini_day(sim.world_mut(), 8);
    assert!(sim.wacky_mini().tabloid_issue_num >= 2);
}

#[test]
fn part7_auction_estate_box_and_all_three_outcomes() {
    let mut sim = fresh_sim(2505);
    let player = sim.player().expect("player");

    // Auction always includes the 35c blind estate-sale mystery box lot.
    let _ = sim.open_auction().expect("open auction");
    let has_box_lot = sim
        .world()
        .resource::<sim_core::commerce::CommerceState>()
        .auction
        .as_ref()
        .is_some_and(|a| a.lots.iter().any(|l| l.reserve_copper == 35 && l.title.contains("Blind Box")));
    assert!(has_box_lot, "expected 35c blind estate box lot in auction");

    let give_box = |s: &mut Simulation| {
        let ppos = s.player_pos().expect("ppos");
        let b = s.spawn_item("cursed_estate_box", ppos).expect("box item");
        s.world_mut().entity_mut(b).remove::<sim_core::grid::GridPos>();
        s.world_mut().get_mut::<Inventory>(player).expect("inv").items.push(b);
    };

    // Outcome 1: Rusty ladle + 400c debt.
    give_box(&mut sim);
    let o1 = sim.crack_estate_mystery_box_with_roll(0, 10).expect("ladle");
    assert!(o1.contains("rusty ladle"));
    assert_eq!(sim.wacky_mini().estate_debt_copper, 400);

    // Legally-dead loophole cancels the 400c estate debt!
    sim.world_mut()
        .resource_mut::<sim_core::continuity::DiyuContinuityState>()
        .hell_grudge_escapes = 1;
    give_box(&mut sim);
    let o1b = sim.crack_estate_mystery_box_with_roll(0, 10).expect("ladle exempt");
    assert!(o1b.contains("death certificate"));
    assert_eq!(sim.wacky_mini().estate_debt_copper, 400);

    // Outcome 2: Priceless Heaven-grade manual.
    give_box(&mut sim);
    let o2 = sim.crack_estate_mystery_box_with_roll(0, 55).expect("manual");
    assert!(o2.contains("JACKPOT"));

    // Outcome 3: Furious sleeping DisguisedOldMonster wakes up!
    give_box(&mut sim);
    let o3 = sim.crack_estate_mystery_box_with_roll(0, 90).expect("old monster");
    assert!(o3.contains("WHO BOUGHT MY BED"));
    let has_om = sim.world().iter_entities().any(|er| {
        er.contains::<DisguisedOldMonster>()
            && er.get::<DisplayName>().is_some_and(|d| d.0.contains("Old Monster"))
    });
    assert!(has_om);
}

#[test]
fn part7_weather_unification_betting_umbrella_cartel_and_save_roundtrip() {
    let mut sim = fresh_sim(2506);
    let player = sim.player().expect("player");

    // Weather forecast matches tick_world_depth_day deterministically.
    let f_day = 12u32;
    let predicted = forecast_province_weather(sim.seed(), ClimateProvince::CentralJadePlains, f_day);
    tick_world_depth_day(sim.world_mut(), f_day);
    let rolled = sim
        .world_depth()
        .province_weather
        .get("CentralJadePlains")
        .copied()
        .unwrap_or(WeatherKind::Clear);
    assert_eq!(predicted, rolled);

    // Spawn rain gear and check merchant sell price jumps 300% under Rainstorm Miracle.
    let ppos = sim.player_pos().expect("ppos");
    let umb = sim.spawn_item("spirit_umbrella", ppos).expect("umbrella");
    sim.world_mut().entity_mut(umb).remove::<sim_core::grid::GridPos>();
    sim.world_mut().get_mut::<Inventory>(player).expect("inv").items.push(umb);
    let merchant = sim
        .world()
        .iter_entities()
        .find(|er| er.get::<sim_core::components::CreatureKind>().is_some_and(|k| k.0 == "merchant"))
        .map(|er| er.id())
        .expect("merchant");
    let dry_price = sim_core::interact::sell_price_copper(sim.world(), player, merchant, umb).unwrap_or(0);

    if let Some(mut q) = sim.world_mut().get_mut::<sim_core::components::Qi>(player) {
        q.max = q.max.max(30);
        q.current = q.max;
    }
    // Place weather bet on rainstorm, then summon Rainstorm Miracle -> weather tampering voids bet (+25 heat)!
    let _ = sim.place_weather_bet("rainstorm", 20).expect("bet");
    let total_before = sim.world().get::<Wallet>(player).map_or(0, |w| w.total_copper_value());
    let mir = sim.summon_cartel_rainstorm().expect("rain miracle");
    assert!(mir.contains("voided"));
    assert_eq!(sim.wacky_mini().weather_bets_won, 0);
    assert_eq!(sim.wacky_mini().weather_bets_lost, 1);
    assert!(is_rain_cartel_active(sim.world()));
    assert_eq!(sim.world_depth().weather_override_until_day, sim.world().resource::<sim_core::systems::GameTime>().day() as u32 + 3);
    let total_after = sim.world().get::<Wallet>(player).map_or(0, |w| w.total_copper_value());
    assert_eq!(total_after + CurrencyKind::SpiritStone.copper_value(), total_before);
    let heat_after_tamper: u64 = sim
        .world()
        .resource::<CrimeJusticeState>()
        .ledgers
        .values()
        .map(|l| l.unmasked_heat_copper)
        .sum();
    assert!(heat_after_tamper >= 25);

    // Override expires naturally after weather_override_until_day!
    let expire_day = sim.world_depth().weather_override_until_day + 1;
    tick_world_depth_day(sim.world_mut(), expire_day);
    assert!(sim.world_depth().weather_override.is_none());

    // Restore storm briefly to verify 300% markup & hawk_umbrellas_in_storm.
    sim.world_mut().resource_mut::<sim_core::world_depth::WorldDepthState>().weather_override = Some(WeatherKind::Rainstorm);
    let wet_price = sim_core::interact::sell_price_copper(sim.world(), player, merchant, umb).unwrap_or(0);
    assert!(wet_price >= dry_price * 2, "expected 300% storm markup ({dry_price} -> {wet_price})");

    // Hawk remaining rain gear at 300% markup (18c * 3 = 54c).
    let hawk = sim.hawk_umbrellas_in_storm().expect("hawk umbrellas");
    assert!(hawk.contains("54c"));
    assert_eq!(sim.wacky_mini().umbrella_cartel_profits, 54);
    assert!(
        sim.world()
            .get::<EarnedTitles>(player)
            .is_some_and(|t| t.true_epithets.iter().any(|e| e.id == "rainstorm_umbrella_baron"))
    );

    // Save/load round-trip preserves WackyMiniState cleanly.
    let saved_json = sim.save().to_json();
    let parsed = SaveGame::from_json(&saved_json).expect("parse save");
    let loaded = Simulation::load(sim.content().clone(), &parsed).expect("reload save");
    assert_eq!(loaded.wacky_mini().umbrella_cartel_profits, 54);
    assert_eq!(loaded.wacky_mini().weather_bets_lost, 1);
}

#[test]
fn part7_organic_world_event_flows_and_save_roundtrip() {
    use sim_core::wacky_mini::{OrganicEventContext, WorldEventKind, maybe_trigger_organic_world_event, trigger_specific_world_event};

    let mut sim = fresh_sim(2507);
    let player = sim.player().expect("player");

    // Trigger Haunted Roadside Inn organically -> Check In -> auto-queues Step 1/3 -> 2/3 -> 3/3 -> dawn reward!
    assert!(trigger_specific_world_event(sim.world_mut(), WorldEventKind::HauntedInnArrival));
    assert_eq!(sim.wacky_mini().pending_event.as_ref().map(|e| e.kind), Some(WorldEventKind::HauntedInnArrival));

    // Save/load preserves pending_event verbatim!
    let snap = SaveGame::from_json(&sim.save().to_json()).expect("parse save");
    let mut loaded = Simulation::load(sim.content().clone(), &snap).expect("load save");
    assert_eq!(loaded.wacky_mini().pending_event.as_ref().map(|e| e.kind), Some(WorldEventKind::HauntedInnArrival));

    let _ = loaded.resolve_pending_world_event(0).expect("check in");
    assert_eq!(loaded.wacky_mini().pending_event.as_ref().map(|e| e.kind), Some(WorldEventKind::HauntedInnStep));
    let _ = loaded.resolve_pending_world_event(0).expect("obey 1");
    let _ = loaded.resolve_pending_world_event(0).expect("obey 2");
    let dawn = loaded.resolve_pending_world_event(0).expect("obey 3");
    assert!(dawn.contains("Dawn breaks"));
    assert!(loaded.wacky_mini().pending_event.is_none());
    assert_eq!(loaded.wacky_mini().haunted_inn_stays_survived, 1);

    // Anti-spam cooldown blocks immediate repeat organic rolls on same day.
    assert!(!maybe_trigger_organic_world_event(loaded.world_mut(), OrganicEventContext::SettlementStroll));

    // Natural weather bet payout still works 3:1 when weather matches naturally on settle_day!
    let settle_day = sim.world().resource::<sim_core::systems::GameTime>().day() as u32 + 7;
    sim.world_mut().resource_mut::<sim_core::world_depth::WorldDepthState>().weather_override = Some(WeatherKind::Rainstorm);
    let _ = sim.place_weather_bet("rainstorm", 20).expect("natural bet");
    let before = sim.world().get::<Wallet>(player).map_or(0, |w| w.total_copper_value());
    tick_wacky_mini_day(sim.world_mut(), settle_day);
    assert_eq!(sim.wacky_mini().weather_bets_won, 1);
    let after = sim.world().get::<Wallet>(player).map_or(0, |w| w.total_copper_value());
    assert_eq!(after, before + 60);
}
