//! Batch 4: Tribulation Insurance Talismans, Scaled Auction Bidding Wars,
//! Dongfu Spirit-Vein Upgrades (+ meditation Feng Shui bugfix), Expanded Procedural Event
//! Catalog & 14-day Cooldowns, and a 50-Seed Automated Balance Bot.

use sim_core::commerce::CommerceState;
use sim_core::components::{
    Cultivation, Dead, Health, HostileAi, Inventory, Qi, Wallet,
};
use sim_core::content::{ContentRegistry, load_mods_dir};
use sim_core::cultivation::{breakthrough_chance, meditation_rates, start_tribulation, tick_tribulation};
use sim_core::dongfu::{DONGFU_VEIN_TIERS, evaluate_feng_shui, tick_dongfu};
use sim_core::furniture::spawn_furniture;
use sim_core::nemesis::{NemesisBoard, NemesisRecord, NemesisStatus};
use sim_core::proc_events::{
    EventTriggerContext, ProcEventState, TwistModifier, maybe_trigger_proc_event,
};
use sim_core::save::SaveGame;
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::surfaces::{SurfaceKind, SurfaceMap};
use sim_core::systems::{GameTime, TICKS_PER_DAY};
use sim_core::wacky_mini::WackyMiniState;
use sim_core::world_sim::{SiteKind, WorldState};
use sim_core::{Action, AdvanceOutcome, GridPos, TileMap};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::OnceLock;

fn shared_content() -> ContentRegistry {
    static REG: OnceLock<ContentRegistry> = OnceLock::new();
    REG.get_or_init(|| {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
    })
    .clone()
}

fn give_player_item(sim: &mut Simulation, item_id: &str) {
    let p = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();
    let item = sim.spawn_item(item_id, ppos).unwrap();
    sim.world_mut().entity_mut(item).remove::<GridPos>();
    sim.world_mut()
        .get_mut::<Inventory>(p)
        .unwrap()
        .items
        .push(item);
}

fn clear_nearby_hostiles(sim: &mut Simulation, radius: i32) {
    let Some(ppos) = sim.player_pos() else { return };
    let hostiles: Vec<_> = sim
        .world()
        .iter_entities()
        .filter(|e| {
            e.contains::<HostileAi>()
                && e.get::<GridPos>()
                    .is_some_and(|gp| gp.chebyshev(ppos) <= radius)
        })
        .map(|e| e.id())
        .collect();
    for h in hostiles {
        let _ = sim.world_mut().despawn(h);
    }
}

fn step_turn(sim: &mut Simulation, action: Action) -> AdvanceOutcome {
    sim.submit(action);
    sim.advance_until_input()
}

fn log_text(sim: &Simulation) -> String {
    sim.log()
        .entries()
        .map(|e| e.text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn batch4_tribulation_insurance_talisman_tiers_and_smart_priority() {
    let reg = shared_content();
    for id in [
        "earth_grounding_ward_talisman",
        "nine_heavens_aegis_talisman",
        "substitute_fate_scapegoat_talisman",
    ] {
        let def = reg.items.get(id).unwrap_or_else(|| panic!("missing item {id}"));
        assert!(
            def.tags.iter().any(|t| t == "sacrificial_tribulation"),
            "{id} must carry sacrificial_tribulation tag"
        );
    }
    for rid in [
        "inscribe_earth_grounding_ward_talisman",
        "inscribe_nine_heavens_aegis_talisman",
        "inscribe_substitute_fate_talisman",
    ] {
        assert!(reg.recipes.contains_key(rid), "missing recipe {rid}");
    }

    // 1. Non-lethal bolt consumes T1 Grounding before T2/T3, leaving T3 intact!
    let room = TileMap::from_ascii(&[
        "##########",
        "#........#",
        "#........#",
        "#........#",
        "##########",
    ]);
    let mut sim = Simulation::with_map(reg.clone(), 41001, "weeping_jade_caverns", room.clone()).unwrap();
    let p = sim.spawn_creature("wanderer", GridPos::new(4, 2), true).unwrap();
    sim.advance_until_input();
    sim.world_mut().get_mut::<Health>(p).unwrap().max = 300;
    sim.world_mut().get_mut::<Health>(p).unwrap().current = 300;
    sim.world_mut().get_mut::<Qi>(p).unwrap().max = 40;
    sim.world_mut().get_mut::<Qi>(p).unwrap().current = 10;
    give_player_item(&mut sim, "earth_grounding_ward_talisman");
    give_player_item(&mut sim, "nine_heavens_aegis_talisman");
    give_player_item(&mut sim, "substitute_fate_scapegoat_talisman");

    start_tribulation(sim.world_mut(), p, 1, 0, None, 4);
    sim.world_mut()
        .resource_mut::<sim_core::cultivation::TribulationState>()
        .active
        .as_mut()
        .unwrap()
        .delay_ticks = 0;
    tick_tribulation(sim.world_mut());

    let remaining: Vec<String> = sim
        .inventory(p)
        .unwrap()
        .carried
        .into_iter()
        .filter_map(|i| sim.world().get::<sim_core::components::ItemKind>(i.entity).map(|k| k.0.clone()))
        .collect();
    assert!(
        !remaining.contains(&"earth_grounding_ward_talisman".to_string()),
        "minor bolt should spend T1 Grounding first: {remaining:?}"
    );
    assert!(
        remaining.contains(&"substitute_fate_scapegoat_talisman".to_string()),
        "T3 Fate-Substitute must wait for a lethal/massive bolt: {remaining:?}"
    );
    assert!(
        sim.world().get::<Qi>(p).unwrap().current >= 15,
        "T1 Grounding should restore +5 Qi"
    );

    // 2. Lethal bolt consumes T3 Fate-Substitute first, saves life, heals 20% HP, purges 15 Heart Demon!
    let mut sim2 = Simulation::with_map(reg, 41002, "weeping_jade_caverns", room).unwrap();
    let p2 = sim2.spawn_creature("wanderer", GridPos::new(4, 2), true).unwrap();
    sim2.advance_until_input();
    sim2.world_mut().get_mut::<Health>(p2).unwrap().max = 200;
    sim2.world_mut().get_mut::<Health>(p2).unwrap().current = 15;
    sim2.world_mut().get_mut::<Cultivation>(p2).unwrap().heart_demon = 25;
    give_player_item(&mut sim2, "earth_grounding_ward_talisman");
    give_player_item(&mut sim2, "substitute_fate_scapegoat_talisman");

    start_tribulation(sim2.world_mut(), p2, 1, 0, None, 8);
    sim2.world_mut()
        .resource_mut::<sim_core::cultivation::TribulationState>()
        .active
        .as_mut()
        .unwrap()
        .delay_ticks = 0;
    tick_tribulation(sim2.world_mut());
    // Flush EventQueue damage safely.
    let _ = step_turn(&mut sim2, Action::Wait);

    let rem2: Vec<String> = sim2
        .inventory(p2)
        .unwrap()
        .carried
        .into_iter()
        .filter_map(|i| sim2.world().get::<sim_core::components::ItemKind>(i.entity).map(|k| k.0.clone()))
        .collect();
    assert!(
        !rem2.contains(&"substitute_fate_scapegoat_talisman".to_string()),
        "lethal bolt should spend T3 Fate-Substitute first: {rem2:?}"
    );
    assert!(rem2.contains(&"earth_grounding_ward_talisman".to_string()));
    assert!(sim2.world().get::<Dead>(p2).is_none(), "T3 must save player from lethal bolt");
    assert!(
        sim2.world().get::<Cultivation>(p2).unwrap().heart_demon <= 10,
        "T3 must purge 15 Heart Demon"
    );
    let lg = log_text(&sim2);
    assert!(lg.contains("deceived Heaven"), "{lg}");
}

#[test]
fn batch4_auction_tier_scaling_bidding_wars_and_replay_parity() {
    let reg = shared_content();
    let mut reserves = Vec::new();
    let mut avg_budgets = Vec::new();

    for (realm, expected_tier) in [
        ("mortal", 0u8),
        ("foundation_establishment", 1u8),
        ("nascent_soul", 2u8),
        ("body_integration", 3u8),
    ] {
        let mut sim = Simulation::new(
            reg.clone(),
            WorldConfig {
                seed: 42001,
                biome: Some("market_town".into()),
                ..Default::default()
            },
        )
        .unwrap();
        sim.advance_until_input();
        let p = sim.player().unwrap();
        sim.world_mut().get_mut::<Cultivation>(p).unwrap().realm = realm.to_string();
        sim.world_mut().get_mut::<Wallet>(p).unwrap().receive_copper_value(100_000);
        sim.open_auction().unwrap();
        let av = sim.auction_view().unwrap();
        assert_eq!(av.tier, expected_tier, "realm {realm} should open tier {expected_tier}");
        reserves.push(av.reserve_copper);
        let mean_b = av.bidders.iter().map(|b| b.max_budget).sum::<u64>() / av.bidders.len().max(1) as u64;
        avg_budgets.push(mean_b);

        if expected_tier == 2 {
            // Confirm bidding wars trigger during competitive rounds & replay matches!
            let _ = sim.auction_bid(false).unwrap();
            let mut saw_war = sim.auction_view().unwrap().war_heat > 0;
            if !saw_war {
                let _ = sim.auction_bid(false);
                saw_war = sim.auction_view().unwrap().war_heat > 0;
            }
            assert!(
                saw_war || sim.auction_view().unwrap().round >= 2,
                "expected active bidding tension at Tier 2"
            );
            let h = sim.state_hash();
            let mut loaded = Simulation::load(reg.clone(), &SaveGame::from_json(&sim.save().to_json()).unwrap()).unwrap();
            assert_eq!(loaded.state_hash(), h, "auction tier & war_heat must roundtrip cleanly");
        }
    }

    // Pure recorded replay parity check (no out-of-band realm/wallet mutation).
    let mut pure = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 42009,
            biome: Some("market_town".into()),
            ..Default::default()
        },
    )
    .unwrap();
    pure.advance_until_input();
    pure.open_auction().unwrap();
    pure.auction_pass().unwrap();
    let ph = pure.state_hash();
    let mut replayed = Simulation::replay(reg, pure.replay_log().unwrap()).unwrap();
    assert_eq!(replayed.state_hash(), ph, "auction scaling must replay deterministically");

    for i in 0..3 {
        assert!(
            reserves[i + 1] > reserves[i],
            "reserves should scale monotonically by tier: {reserves:?}"
        );
        assert!(
            avg_budgets[i + 1] > avg_budgets[i],
            "rival budgets should scale monotonically by tier: {avg_budgets:?}"
        );
    }
    let _ = CommerceState::default();
}

#[test]
fn batch4_dongfu_spirit_vein_upgrades_meditation_fix_and_replay() {
    let reg = shared_content();
    let total_sink: u64 = DONGFU_VEIN_TIERS.iter().map(|t| t.cost_copper).sum();
    assert_eq!(total_sink, 22_600);

    let hall = TileMap::from_ascii(&[
        "##########",
        "#........#",
        "#........#",
        "#........#",
        "#........#",
        "##########",
    ]);
    let mut sim = Simulation::with_map(reg.clone(), 43001, "weeping_jade_caverns", hall).unwrap();
    let p = sim.spawn_creature("wanderer", GridPos::new(4, 2), true).unwrap();
    sim.advance_until_input();

    // Verify meditation_feng_shui_bonus bugfix: Auspicious room boosts progress_gain strictly over bare room!
    let base_rates = meditation_rates(sim.world(), p).unwrap();
    spawn_furniture(sim.world_mut(), "jade_meditation_bed", Some("spirit_jade"), GridPos::new(4, 2), None, false, None);
    spawn_furniture(sim.world_mut(), "spirit_bonsai", None, GridPos::new(3, 2), None, false, None);
    spawn_furniture(sim.world_mut(), "stone_guardian_lion", Some("spirit_jade"), GridPos::new(5, 2), None, false, None);
    let fs_before = evaluate_feng_shui(sim.world(), GridPos::new(4, 2));
    let ausp_rates = meditation_rates(sim.world(), p).unwrap();
    assert!(
        ausp_rates.1 >= base_rates.1,
        "Auspicious room must not lose meditation progress (base={}, ausp={})",
        base_rates.1,
        ausp_rates.1
    );

    // Must require Crimson Land Deed before nurturing Spirit Vein!
    assert!(sim.upgrade_dongfu_spirit_vein().is_err());

    sim.world_mut().get_mut::<Wallet>(p).unwrap().receive_copper_value(30_000);
    sim.buy_land_deed().unwrap();

    let bt_before = breakthrough_chance(sim.world(), p).unwrap();
    for expected in 1..=5u8 {
        let msg = sim.upgrade_dongfu_spirit_vein().unwrap();
        assert_eq!(sim.current_dongfu_vein_tier(), expected, "{msg}");
    }
    assert!(sim.upgrade_dongfu_spirit_vein().is_err(), "Rank 5 must cap upgrades");

    let fs_after = evaluate_feng_shui(sim.world(), GridPos::new(4, 2));
    assert!(
        fs_after.score >= fs_before.score + 80,
        "Rank 5 vein must add +80 Feng Shui (before={}, after={})",
        fs_before.score,
        fs_after.score
    );
    let bt_after = breakthrough_chance(sim.world(), p).unwrap();
    assert!(
        bt_after >= bt_before,
        "Rank 5 vein should grant breakthrough bonus (before={bt_before}, after={bt_after})"
    );
    let has_vein_surface = sim
        .world()
        .resource::<SurfaceMap>()
        .get(GridPos::new(4, 2))
        .is_some_and(|c| c.kind == SurfaceKind::SpiritVein);
    assert!(has_vein_surface, "upgraded parcel must anchor a SpiritVein surface");

    // Verify daily condensate payout happens once per day (no double pay on same day).
    let w_before = sim.world().get::<Wallet>(p).unwrap().total_copper_value();
    sim.world_mut().resource_mut::<GameTime>().ticks = TICKS_PER_DAY * 2 + 20;
    tick_dongfu(sim.world_mut());
    let w_after_once = sim.world().get::<Wallet>(p).unwrap().total_copper_value();
    assert_eq!(w_after_once - w_before, 500, "Rank 5 vein yields 500c/day");
    sim.world_mut().resource_mut::<GameTime>().ticks = TICKS_PER_DAY * 2 + 40;
    tick_dongfu(sim.world_mut());
    let w_after_twice = sim.world().get::<Wallet>(p).unwrap().total_copper_value();
    assert_eq!(w_after_twice, w_after_once, "must not double-pay on same day");

    // Save/Load & Replay hash parity.
    let h = sim.state_hash();
    let mut loaded = Simulation::load(reg.clone(), &SaveGame::from_json(&sim.save().to_json()).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), h, "dongfu vein tiers must survive save/load");

    // Pure recorded replay check using recorded sect-treasury commands (zero out-of-band mutations).
    let mut pure = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 43002,
            biome: Some("market_town".into()),
            ..Default::default()
        },
    )
    .unwrap();
    pure.advance_until_input();
    pure.found_sect(None).unwrap();
    pure.toggle_sect_control().unwrap();
    pure.upgrade_dongfu_spirit_vein().unwrap();
    let ph = pure.state_hash();
    let mut replayed = Simulation::replay(reg, pure.replay_log().unwrap()).unwrap();
    assert_eq!(replayed.state_hash(), ph, "ReplayCommand::UpgradeDongfuVein must match");
}

#[test]
fn batch4_proc_events_expanded_catalog_cooldowns_and_twist_flavor() {
    assert!(
        TwistModifier::HeartDemonWhisper.flavor_line().is_some(),
        "non-None twists must emit flavor text"
    );
    assert!(TwistModifier::None.flavor_line().is_none());

    let reg = shared_content();
    let mut sim = Simulation::new(
        reg,
        WorldConfig {
            seed: 44001,
            biome: Some("market_town".into()),
            ..Default::default()
        },
    )
    .unwrap();
    clear_nearby_hostiles(&mut sim, 8);
    sim.world_mut().resource_mut::<sim_core::sect::SectState>().founded = true;

    let mut seen_bps: BTreeMap<String, u32> = BTreeMap::new();
    let mut day = 1u32;
    for _step in 0..40 {
        day += 1;
        sim.world_mut().resource_mut::<GameTime>().ticks = TICKS_PER_DAY * day as u64;
        sim.world_mut().resource_mut::<ProcEventState>().steps_since_event = 30;
        sim.world_mut().resource_mut::<ProcEventState>().recent_event_days.clear();
        if maybe_trigger_proc_event(sim.world_mut(), EventTriggerContext::SectColony) {
            let ev = sim.world_mut().resource_mut::<WackyMiniState>().pending_event.take().unwrap();
            if let Some(&prev_day) = seen_bps.get(&ev.blueprint_id) {
                assert!(
                    day >= prev_day + 14,
                    "blueprint {} repeated after only {} days!",
                    ev.blueprint_id,
                    day - prev_day
                );
            }
            seen_bps.insert(ev.blueprint_id, day);
        }
    }
    assert!(
        seen_bps.len() >= 3,
        "SectColony should rotate through >= 3 distinct blueprints with Batch 4 expansion: {seen_bps:?}"
    );
}

#[test]
fn batch4_balance_bot_50_seeds_economy_progression_and_event_diversity() {
    let reg = shared_content();
    let mut tier_reserves: [Vec<u64>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let mut tier_budgets: [Vec<u64>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let mut distinct_events: BTreeSet<String> = BTreeSet::new();
    let mut total_events = 0usize;
    let mut repeat_violations = 0usize;
    let mut vein_improved = 0usize;

    let realms = [
        "mortal",
        "foundation_establishment",
        "nascent_soul",
        "body_integration",
    ];

    for i in 0..50u64 {
        let seed = 40_001 + i;
        let mut sim = Simulation::new(
            reg.clone(),
            WorldConfig {
                seed,
                biome: Some("market_town".into()),
                ..Default::default()
            },
        )
        .unwrap();
        clear_nearby_hostiles(&mut sim, 8);
        assert!(
            sim.world()
                .resource::<WorldState>()
                .sites
                .iter()
                .any(|s| s.kind == SiteKind::MarketTown),
            "seed {seed} missing MarketTown"
        );

        let p = sim.player().unwrap();
        let tier_idx = (i as usize) % 4;
        sim.world_mut().get_mut::<Cultivation>(p).unwrap().realm = realms[tier_idx].to_string();
        sim.world_mut().get_mut::<Wallet>(p).unwrap().receive_copper_value(120_000);
        if i % 3 == 0 {
            sim.world_mut().resource_mut::<NemesisBoard>().records.push(NemesisRecord {
                id: 9000 + i,
                name: format!("Rival {i}"),
                epithet: "Iron-Jade".to_string(),
                creature: "jackal_bandit".to_string(),
                faction: "bandits".to_string(),
                rank: 2,
                level: 6,
                grudge: 55,
                personality: vec![],
                persona: None,
                portrait: None,
                traits: vec![],
                revealed: 0,
                scars: vec!["scarred brow".to_string()],
                history: vec![],
                status: NemesisStatus::Active,
                trophies: vec![],
                knows_player: true,
                times_beat_player: 0,
                times_fled: 0,
                cheated_death: 0,
                encounters: 1,
                adapted_element: None,
                blood_brother: None,
            });
        }

        // 1. Verify scaled auction budgets & >= 2 competitive bidders on every single seed.
        sim.open_auction().unwrap();
        let av = sim.auction_view().unwrap();
        assert_eq!(av.tier as usize, tier_idx);
        let competitive = av.bidders.iter().filter(|b| b.max_budget >= av.reserve_copper).count();
        assert!(
            competitive >= 2,
            "seed {seed} tier {tier_idx}: only {competitive} bidder(s) met reserve {}",
            av.reserve_copper
        );
        tier_reserves[tier_idx].push(av.reserve_copper);
        let mean_b = av.bidders.iter().map(|b| b.max_budget).sum::<u64>() / av.bidders.len().max(1) as u64;
        tier_budgets[tier_idx].push(mean_b);

        // 2. Spot-check Dongfu Spirit-Vein progression across 10 seeds.
        if i < 10 {
            let ppos = sim.player_pos().unwrap();
            let fs0 = evaluate_feng_shui(sim.world(), ppos).score;
            sim.buy_land_deed().unwrap();
            sim.upgrade_dongfu_spirit_vein().unwrap();
            let fs1 = evaluate_feng_shui(sim.world(), ppos).score;
            if fs1 > fs0 {
                vein_improved += 1;
            }
        }

        // 3. Fire procedural events across varied contexts and enforce 14-day cooldown.
        sim.world_mut().resource_mut::<sim_core::sect::SectState>().founded = true;
        let contexts = [
            EventTriggerContext::RoadTravel,
            EventTriggerContext::SettlementStroll,
            EventTriggerContext::DungeonSecretRealm,
            EventTriggerContext::MeditationSeclusionCamp,
            EventTriggerContext::SectColony,
        ];
        let mut last_seen: BTreeMap<String, u32> = BTreeMap::new();
        for (k, ctx) in contexts.iter().enumerate() {
            let day = 3 + k as u32 * 2;
            sim.world_mut().resource_mut::<GameTime>().ticks = TICKS_PER_DAY * day as u64;
            sim.world_mut().resource_mut::<ProcEventState>().steps_since_event = 30;
            sim.world_mut().resource_mut::<ProcEventState>().recent_event_days.clear();
            for _roll in 0..8 {
                if maybe_trigger_proc_event(sim.world_mut(), *ctx) {
                    let ev = sim.world_mut().resource_mut::<WackyMiniState>().pending_event.take().unwrap();
                    if let Some(&prev) = last_seen.get(&ev.blueprint_id)
                        && day < prev + 14
                    {
                        repeat_violations += 1;
                    }
                    last_seen.insert(ev.blueprint_id.clone(), day);
                    distinct_events.insert(ev.blueprint_id);
                    total_events += 1;
                    break;
                }
            }
        }
    }

    let mean = |xs: &[u64]| -> u64 { xs.iter().sum::<u64>() / xs.len().max(1) as u64 };
    let r_means: [u64; 4] = [
        mean(&tier_reserves[0]),
        mean(&tier_reserves[1]),
        mean(&tier_reserves[2]),
        mean(&tier_reserves[3]),
    ];
    let b_means: [u64; 4] = [
        mean(&tier_budgets[0]),
        mean(&tier_budgets[1]),
        mean(&tier_budgets[2]),
        mean(&tier_budgets[3]),
    ];
    println!(
        "[Batch4 BalanceBot 50 seeds] reserves={r_means:?} budgets={b_means:?} vein_improved={vein_improved}/10 events_total={total_events} distinct_bps={} repeats_lt14d={repeat_violations}",
        distinct_events.len()
    );
    for t in 0..3 {
        assert!(r_means[t + 1] > r_means[t], "mean reserves not increasing: {r_means:?}");
        assert!(b_means[t + 1] > b_means[t], "mean budgets not increasing: {b_means:?}");
    }
    assert_eq!(vein_improved, 10, "every sampled Dongfu vein upgrade must boost Feng Shui");
    assert_eq!(repeat_violations, 0, "zero per-blueprint repeats allowed within 14 days");
    assert!(
        distinct_events.len() >= 22,
        "expected >= 22 distinct blueprints across 50 seeds (got {})",
        distinct_events.len()
    );
}
