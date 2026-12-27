//! Phase 2 (v0.5.30): Rainy Inn, Teahouse Theater, Tavern Brawls & Live Storyteller tests.

use sim_core::components::*;
use sim_core::content::{ContentRegistry, load_mods_dir};
use sim_core::furniture::{FurnitureAction, spawn_furniture};
use sim_core::grid::{GridPos, Tile};
use sim_core::save::SaveGame;
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::surfaces::{SurfaceKind, SurfaceMap};
use sim_core::teahouse::{StorytellerAction, TeahouseDrink};
use sim_core::Entity;
use std::path::PathBuf;

fn load_core() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    load_mods_dir(&dir).expect("load mods")
}

fn spawn_test_inn_sim(seed: u64) -> Simulation {
    let reg = load_core();
    let cfg = WorldConfig {
        seed,
        biome: Some("river_village".to_string()),
        ..Default::default()
    };
    let mut sim = Simulation::new(reg, cfg).expect("new sim");
    let _ = sim.dev_sandbox_action("demo_v053_phase2_rainy_inn", "").expect("setup rainy inn");
    sim
}

fn nearest_furn_sid(sim: &Simulation, def_id: &str) -> u64 {
    let ppos = sim
        .world()
        .iter_entities()
        .find_map(|er| {
            er.contains::<DirectPlayerControl>()
                .then(|| er.get::<GridPos>().copied())
                .flatten()
        })
        .expect("player pos");
    sim.world()
        .iter_entities()
        .filter_map(|er| {
            er.get::<PlacedFurniture>().is_some_and(|pf| pf.def_id == def_id)
                .then(|| Some((er.get::<GridPos>()?.chebyshev(ppos), er.get::<StableId>()?.0)))
                .flatten()
        })
        .min_by_key(|(d, _)| *d)
        .map(|(_, sid)| sid)
        .expect("nearest furniture")
}

#[test]
fn settlement_teahouse_spawns_storyteller_and_inn_props() {
    let reg = load_core();
    let mut found_drum = false;
    let mut found_stool = false;
    let mut found_jar = false;
    let mut found_storyteller = false;
    for seed in [42u64, 77, 1337, 2026] {
        let sim = Simulation::new(
            reg.clone(),
            WorldConfig {
                seed,
                biome: Some("river_village".to_string()),
                ..Default::default()
            },
        )
        .expect("new willow_ford");
        for er in sim.world().iter_entities() {
            if let Some(pf) = er.get::<PlacedFurniture>() {
                if pf.def_id == "storyteller_drum_stand" {
                    found_drum = true;
                }
                if pf.def_id == "tavern_stool" {
                    found_stool = true;
                }
                if pf.def_id == "clay_wine_jar" {
                    found_jar = true;
                }
            }
            if er.get::<CreatureKind>().is_some_and(|k| k.0 == "storyteller") {
                found_storyteller = true;
            }
        }
        if found_drum && found_stool && found_jar && found_storyteller {
            break;
        }
    }
    assert!(found_drum, "settlement teahouse must spawn storyteller_drum_stand");
    assert!(found_stool, "settlement teahouse must spawn tavern_stool");
    assert!(found_jar, "settlement teahouse must spawn clay_wine_jar");
    assert!(found_storyteller, "settlement teahouse must spawn storyteller NPC");
}

#[test]
fn sit_sip_and_eavesdrop_applies_all_three_drink_buffs_and_hooks() {
    let mut sim = spawn_test_inn_sim(101);
    let table_sid = nearest_furn_sid(&sim, "teahouse_rumor_table");
    let player = sim.player().expect("player");

    // 1. Longjing Tea -> +25% XP bonus & hook.
    let msg1 = sim.order_teahouse_drink_and_eavesdrop(table_sid, TeahouseDrink::LongjingTea, true).expect("sip longjing");
    assert!(msg1.contains("Longjing"), "{msg1}");
    assert_eq!(sim.teahouse().active_drink, Some(TeahouseDrink::LongjingTea));
    assert_eq!(sim_core::teahouse::active_drink_xp_bonus_pct(sim.world(), player), 25);
    assert_eq!(sim.teahouse().hooks.len(), 1);

    // 2. Bamboo Leaf Green -> +Qi regen & calms heart demon.
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
        c.heart_demon = 12;
    }
    let _ = sim.order_teahouse_drink_and_eavesdrop(table_sid, TeahouseDrink::BambooLeafGreen, true).expect("sip bamboo");
    assert_eq!(sim.teahouse().active_drink, Some(TeahouseDrink::BambooLeafGreen));
    assert_eq!(sim_core::teahouse::active_drink_meditate_qi_bonus(sim.world(), player), 2);
    assert!(sim.world().get::<Cultivation>(player).is_some_and(|c| c.heart_demon <= 6));
    assert_eq!(sim.teahouse().hooks.len(), 2);

    // 3. Scorching Sorghum -> +3 melee brawl bonus.
    let _ = sim.order_teahouse_drink_and_eavesdrop(table_sid, TeahouseDrink::ScorchingSorghum, true).expect("sip sorghum");
    assert_eq!(sim.teahouse().active_drink, Some(TeahouseDrink::ScorchingSorghum));
    assert_eq!(sim_core::teahouse::active_drink_melee_bonus(sim.world(), player), 3);
    assert_eq!(sim.teahouse().hooks.len(), 3);

    // Buff decays cleanly via tick_teahouse_drink.
    for _ in 0..100 {
        sim_core::teahouse::tick_teahouse_drink(sim.world_mut());
    }
    assert_eq!(sim.teahouse().active_drink, None);
    assert_eq!(sim.teahouse().drink_turns_left, 0);
}

#[test]
fn drinking_duel_is_deterministic_and_updates_state() {
    let mut sim_a = spawn_test_inn_sim(202);
    let mut sim_b = spawn_test_inn_sim(202);
    let player = sim_a.player().expect("player");
    let ppos = sim_a.player_pos().expect("ppos");
    // Give both players strong constitution so test confirms win payout cleanly as well.
    if let Some(mut ps) = sim_a.world_mut().get_mut::<sim_core::persona_stats::PersonaStats>(player) {
        ps.constitution = 95;
    }
    let pb = sim_b.player().expect("player b");
    if let Some(mut ps) = sim_b.world_mut().get_mut::<sim_core::persona_stats::PersonaStats>(pb) {
        ps.constitution = 95;
    }
    let patron_a = sim_a
        .world()
        .iter_entities()
        .find_map(|er| {
            (er.get::<CreatureKind>().is_some_and(|k| k.0 == "villager")
                && er.get::<GridPos>().is_some_and(|p| p.chebyshev(ppos) <= 4))
            .then(|| er.get::<StableId>().map(|s| s.0))
            .flatten()
        })
        .expect("villager patron");
    let patron_b = sim_b
        .world()
        .iter_entities()
        .find_map(|er| {
            (er.get::<CreatureKind>().is_some_and(|k| k.0 == "villager")
                && er.get::<GridPos>().is_some_and(|p| p.chebyshev(ppos) <= 4))
            .then(|| er.get::<StableId>().map(|s| s.0))
            .flatten()
        })
        .expect("villager patron b");

    let msg_a = sim_a.challenge_drinking_duel(patron_a, true).expect("duel a");
    let msg_b = sim_b.challenge_drinking_duel(patron_b, true).expect("duel b");
    assert_eq!(msg_a, msg_b, "drinking duel must be 100% deterministic");
    assert!(sim_a.teahouse().drinking_duels_won == 1 || sim_a.teahouse().active_drink == Some(TeahouseDrink::ScorchingSorghum));
}

#[test]
fn dragon_inn_furniture_brawl_and_wine_lantern_chain_ignition() {
    let mut sim = spawn_test_inn_sim(303);
    let ppos = sim.player_pos().expect("ppos");
    // Place a clear lane east: player -> stool (x+1) -> ruffian (x+3).
    {
        let mut map = sim.world_mut().resource_mut::<sim_core::grid::TileMap>();
        for dx in -1..=5 {
            map.set(GridPos::new(ppos.x + dx, ppos.y), Tile::Floor);
            map.set(GridPos::new(ppos.x + dx, ppos.y + 1), Tile::Floor);
            map.set(GridPos::new(ppos.x + dx, ppos.y - 1), Tile::Floor);
        }
    }
    // Remove anything in the exact test lane cells.
    let clear: Vec<Entity> = sim
        .world()
        .iter_entities()
        .filter_map(|er| {
            let p = er.get::<GridPos>().copied()?;
            ((p.y == ppos.y && p.x > ppos.x && p.x <= ppos.x + 4)
                || (p == GridPos::new(ppos.x + 1, ppos.y - 1)))
            .then_some(er.id())
        })
        .collect();
    for e in clear {
        if sim.world().get_entity(e).is_ok() {
            let _ = sim.world_mut().despawn(e);
        }
    }

    let stool_e = spawn_furniture(sim.world_mut(), "tavern_stool", Some("ironwood"), GridPos::new(ppos.x + 1, ppos.y), None, false, None).expect("stool");
    let stool_sid = sim.world().get::<StableId>(stool_e).expect("sid").0;
    let foe_e = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x + 3, ppos.y), false).expect("foe");
    if let Some(mut h) = sim.world_mut().get_mut::<Health>(foe_e) {
        h.max = 60;
        h.current = 60;
    }

    // 1. Kick stool -> damages & stuns foe.
    let m_stool = sim.furniture_action(stool_sid, FurnitureAction::HurlFurniture).expect("hurl stool");
    assert!(m_stool.contains("stuns them"), "{m_stool}");
    assert!(sim.world().get::<Health>(foe_e).expect("hp").current < 60);
    assert!(sim.world().get::<CombatStatus>(foe_e).is_some_and(|st| st.stunned_turns >= 1));

    // 2. Smash clay_wine_jar at (ppos.x + 1, ppos.y - 1) -> 3x3 AlcoholSpill!
    let jar_e = spawn_furniture(sim.world_mut(), "clay_wine_jar", Some("stone"), GridPos::new(ppos.x + 1, ppos.y - 1), None, false, None).expect("jar");
    let jar_sid = sim.world().get::<StableId>(jar_e).expect("jar sid").0;
    let m_jar = sim.hurl_tavern_furniture(jar_sid, true).expect("hurl jar");
    assert!(m_jar.contains("wine spill") || m_jar.contains("roars ablaze"), "{m_jar}");
    let alcohol_count = sim
        .world()
        .resource::<SurfaceMap>()
        .0
        .values()
        .filter(|c| matches!(c.kind, SurfaceKind::AlcoholSpill | SurfaceKind::Fire))
        .count();
    assert!(alcohol_count >= 3, "shattered wine jar must create flammable alcohol spill");

    // 3. Kick street_lantern north-east into the alcohol spill -> chain ignition into Fire!
    let lantern_e = spawn_furniture(sim.world_mut(), "street_lantern", None, GridPos::new(ppos.x + 1, ppos.y - 1), None, false, None).expect("lantern");
    let lantern_sid = sim.world().get::<StableId>(lantern_e).expect("lantern sid").0;
    let m_lan = sim.hurl_tavern_furniture(lantern_sid, true).expect("hurl lantern");
    assert!(m_lan.contains("inferno") || m_lan.contains("sparks"), "{m_lan}");
    let has_fire = sim
        .world()
        .resource::<SurfaceMap>()
        .0
        .values()
        .any(|c| c.kind == SurfaceKind::Fire);
    assert!(has_fire, "lantern hurled onto alcohol spill must ignite Fire");
    assert_eq!(sim.teahouse().furniture_hurled, 3);
}

#[test]
fn live_storyteller_chapters_tipping_and_legend_lead() {
    let mut sim = spawn_test_inn_sim(404);
    let drum_sid = nearest_furn_sid(&sim, "storyteller_drum_stand");

    // 1. Listen queues a storyteller_chapter scene popup.
    let _ = sim.storyteller_action(drum_sid, StorytellerAction::Listen, true).expect("listen");
    assert_eq!(sim.teahouse().chapters_heard, 1);
    let pq = sim.world().resource::<sim_core::scene_popups::ScenePopupQueue>();
    assert!(pq.scenes.iter().any(|s| s.kind == "storyteller_chapter"), "must push storyteller_chapter popup");

    // 2. Tip Praise Self adds fame bonus and rumor.
    let rumors_before = sim.world().resource::<sim_core::world_sim::WorldState>().rumors.len();
    let _ = sim.storyteller_action(drum_sid, StorytellerAction::TipPraiseSelf, true).expect("praise");
    assert!(sim.teahouse().rumor_fame_bonus >= 5);
    assert_eq!(sim.world().resource::<sim_core::world_sim::WorldState>().rumors.len(), rumors_before + 1);

    // 3. Tip Smear Rival adds scandal hook and rumor.
    let _ = sim.storyteller_action(drum_sid, StorytellerAction::TipSmearRival, true).expect("smear");
    assert!(sim.teahouse().hooks.iter().any(|h| h.title.starts_with("Scandal:")));

    // 4. Ask Legend adds a secret realm or stolen manual hook.
    let hooks_before = sim.teahouse().hooks.len();
    let _ = sim.storyteller_action(drum_sid, StorytellerAction::AskLegend, true).expect("legend");
    assert_eq!(sim.teahouse().hooks.len(), hooks_before + 1);
}

#[test]
fn teahouse_state_survives_save_load_round_trip() {
    let mut sim = spawn_test_inn_sim(505);
    let table_sid = nearest_furn_sid(&sim, "teahouse_rumor_table");
    let drum_sid = nearest_furn_sid(&sim, "storyteller_drum_stand");

    let _ = sim.order_teahouse_drink_and_eavesdrop(table_sid, TeahouseDrink::LongjingTea, true).expect("sip");
    let _ = sim.storyteller_action(drum_sid, StorytellerAction::Listen, true).expect("listen");
    let _ = sim.storyteller_action(drum_sid, StorytellerAction::TipPraiseSelf, true).expect("praise");

    let expected = sim.teahouse().clone();
    let json = sim.save().to_json();
    let loaded = SaveGame::from_json(&json).expect("parse save");
    assert_eq!(loaded.teahouse, expected);
    let restored = Simulation::load(load_core(), &loaded).expect("restore sim");
    assert_eq!(restored.teahouse(), &expected);
}
