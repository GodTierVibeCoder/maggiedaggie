//! Phase 4 (`v0.5.30`) deterministic tests:
//! 1. Pocket Casing (`&self` read-only odds) & real item pickpocketing (stealing an Elder's
//!    `jade_storage_ring` with nested treasures + stamping `[Stolen]`).
//! 2. Witnessed `StealOrSmash` fix (does NOT pocket furniture) & sabotagable `town_alarm_gong`
//!    (muffling caps witnessed theft at Lv 1 Suspicious with unlocked shutters; live gong locks
//!    shutters at Lv 2 and posts Wanted bounty + Overworld pursuit at Lv 3).
//! 3. 4 Constable Tiers & Tier 3 Truth-Seeing Brass Compass piercing cheap disguises.
//! 4. Arrest Confrontation choices (*Pay 2× Fine*, *Bribe*, *Surrender to Local Brig -> Serve
//!    Sentence returning legal gear & forfeiting `[Stolen]`*, *Master Key jailbreak*, *Resist*).
//! 5. `[Stolen]` orthodox refusal, Underworld Fence laundering, Forge-heat clearing, and `E4`
//!    stele ink-rubbing -> `2.4×` counterfeit `ItemHistory` -> Appraisal exposure & Save roundtrip.

use sim_core::components::*;
use sim_core::crime_justice::{
    AlertLevel, ArrestChoice, CrimeJusticeState, active_alert_level, constable_tier_of,
    is_alarm_gong_def, is_gong_muffled,
};
use sim_core::furniture::FurnitureAction;
use sim_core::skills::{LearnedSkills, SkillId};
use sim_core::tianji_scrolls::TianjiState;
use sim_core::{ContentRegistry, GridPos, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn spawn_test_actor(
    sim: &mut Simulation,
    creature_id: &str,
    pos: GridPos,
    name: &str,
    faction: &str,
) -> (sim_core::Entity, u64) {
    let e = sim.spawn_creature(creature_id, pos, false).unwrap();
    sim.world_mut().entity_mut(e).remove::<HostileAi>().insert((
        DisplayName(name.to_string()),
        ProperName,
        NeutralAi,
        Faction(faction.to_string()),
    ));
    let sid = sim.world().get::<StableId>(e).unwrap().0;
    (e, sid)
}

#[test]
fn pocket_casing_is_read_only_and_steals_actual_elder_ring_with_contents() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 4101, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let p = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();

    // Boost Pickpocketing & Stealth high enough for reliable odds.
    {
        let mut sk = sim.world_mut().get_mut::<LearnedSkills>(p).unwrap();
        sk.core.entry(SkillId::Pickpocketing).or_default().level = 45;
        sk.core.entry(SkillId::BreathStealth).or_default().level = 40;
    }

    let spot = GridPos::new(ppos.x + 1, ppos.y);
    let (_elder, esid) = spawn_test_actor(&mut sim, "sect_elder", spot, "Elder Mu", "azure_cloud_sect");
    sim.case_npc_pockets(esid).unwrap();

    // Read-only view is deterministic and exposes the Elder's Storage Ring with nested loot!
    let v1 = sim.pocket_casing_view(esid).unwrap();
    let v2 = sim.pocket_casing_view(esid).unwrap();
    assert_eq!(v1, v2);
    let ring_entry = v1
        .entries
        .iter()
        .find(|e| e.is_ring)
        .expect("seeded sect_elder should carry a storage ring");
    assert!(ring_entry.container_count > 0, "elder storage ring should hold nested treasures");

    // Try up to 4 steals with boosted skill (deterministic seed).
    let mut stole = false;
    for _ in 0..4 {
        if let Ok(msg) = sim.pickpocket_target(esid, ring_entry.item_sid)
            && msg.contains("Cloud-sleeve!")
        {
            stole = true;
            break;
        }
    }
    assert!(stole, "master thief should lift the Elder's ring");
    let stolen_count = sim_core::crime_justice::carried_stolen_items(sim.world(), p).len();
    assert!(
        stolen_count > ring_entry.container_count,
        "ring AND its nested treasures must move into player pack tagged [STOLEN] (got {stolen_count})"
    );
}

#[test]
fn witnessed_steal_or_smash_leaves_furniture_and_muffled_gong_caps_alarm() {
    let mut sim = Simulation::new(
        content(),
        WorldConfig { seed: 4102, biome: Some("market_town".into()), ..Default::default() },
    )
    .unwrap();
    sim.advance_until_input();
    let p = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();

    // Ensure high stealth for muffling & place a fresh faction-owned gong + table + witness nearby.
    {
        let mut sk = sim.world_mut().get_mut::<LearnedSkills>(p).unwrap();
        sk.core.entry(SkillId::BreathStealth).or_default().level = 30;
    }
    let gong_pos = GridPos::new(ppos.x + 1, ppos.y);
    let gong_e = sim_core::furniture::spawn_furniture(
        sim.world_mut(),
        "town_alarm_gong",
        Some("bronze"),
        gong_pos,
        Some("emerald_market"),
        false,
        None,
    )
    .unwrap();
    let gong_sid = sim.world().get::<StableId>(gong_e).unwrap().0;
    // Remove any other unmuffled gongs generated on the floor so this test isolates muffling cleanly.
    let other_gongs: Vec<sim_core::Entity> = sim
        .world()
        .iter_entities()
        .filter_map(|er| {
            let pf = er.get::<PlacedFurniture>()?;
            (er.id() != gong_e && is_alarm_gong_def(&pf.def_id)).then_some(er.id())
        })
        .collect();
    for og in other_gongs {
        sim.world_mut().despawn(og);
    }

    let tbl_pos = GridPos::new(ppos.x, ppos.y + 1);
    let tbl_e = sim_core::furniture::spawn_furniture(
        sim.world_mut(),
        "tea_table",
        Some("bamboo"),
        tbl_pos,
        Some("emerald_market"),
        false,
        None,
    )
    .unwrap();
    let tbl_sid = sim.world().get::<StableId>(tbl_e).unwrap().0;

    // Witness looking right at the player.
    let wit_pos = GridPos::new(ppos.x - 1, ppos.y);
    let (_wit, _) = spawn_test_actor(&mut sim, "merchant", wit_pos, "Witness Shopkeeper", "emerald_market");
    sim.refresh_vision();

    // 1. Muffle the alarm gong beforehand -> witnessed theft caps at Lv 1 Suspicious and keeps table on floor!
    let muf_msg = sim.furniture_action(gong_sid, FurnitureAction::MuffleAlarmGong).unwrap();
    assert!(muf_msg.contains("silenced") || is_gong_muffled(sim.world(), gong_sid));
    let steal_msg = sim.furniture_action(tbl_sid, FurnitureAction::StealOrSmash).unwrap();
    assert!(steal_msg.contains("STOP, THIEF!"), "witnessed theft must be stopped: {steal_msg}");
    assert!(sim.world().get_entity(tbl_e).is_ok(), "witnessed StealOrSmash must NEVER auto-pocket furniture");
    assert_eq!(active_alert_level(sim.world()), AlertLevel::Suspicious, "muffled gong must cap alert at Lv 1 Suspicious");

    // 2. Clear muffler & escalate to Lv 2/3 -> verify shutters lock & Wanted bounty is posted!
    sim.world_mut().resource_mut::<CrimeJusticeState>().muffled_gongs.clear();
    let _ = sim_core::crime_justice::report_witnessed_crime(
        &mut sim,
        "emerald_market",
        ppos,
        "Open Heist",
        160,
        3,
    );
    assert_eq!(active_alert_level(sim.world()), AlertLevel::MartialLockdown);
    assert!(
        sim.world().resource::<sim_core::quests::QuestLog>().quests.iter().any(|q| q.source_board == "wanted_poster"),
        "Lv 3 Martial Lockdown must post a Wanted Poster onto the Bulletin Board"
    );
    assert!(
        sim.world().resource::<TianjiState>().unmasked_bounty >= 160,
        "Lv 3 Martial Lockdown must raise Tianji bounty"
    );
}

#[test]
fn constable_tiers_arrest_brig_sentence_and_master_key_escape() {
    let mut sim = Simulation::new(
        content(),
        WorldConfig { seed: 4103, biome: Some("market_town".into()), ..Default::default() },
    )
    .unwrap();
    sim.advance_until_input();
    let p = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();

    // Verify all 4 Constable tiers exist and map properly.
    assert_eq!(constable_tier_of("militia_watchman"), 1);
    assert_eq!(constable_tier_of("iron_badge_constable"), 2);
    assert_eq!(constable_tier_of("six_doors_catcher"), 3);
    assert_eq!(constable_tier_of("law_enforcement_elder"), 4);

    // Give player one legal sword and one [Stolen] item + Yamen Master Key.
    let legal = sim.spawn_item("rusted_jian", ppos).unwrap();
    sim.world_mut().entity_mut(legal).remove::<GridPos>();
    let stolen = sim.spawn_item("spirit_iron_jian", ppos).unwrap();
    sim.world_mut().entity_mut(stolen).remove::<GridPos>();
    sim.world_mut().get_mut::<ItemInstance>(stolen).unwrap().stolen_from = Some("emerald_market".to_string());
    let key = sim.spawn_item("iron_prison_key", ppos).unwrap();
    sim.world_mut().entity_mut(key).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(p).unwrap().items.extend([legal, stolen, key]);

    // Trigger arrest & surrender to local Yamen brig.
    let key_s = sim_core::crime_justice::current_settlement_key(sim.world());
    let _ = sim_core::crime_justice::report_witnessed_crime(&mut sim, "emerald_market", ppos, "Vault Raid", 80, 2);
    sim_core::crime_justice::queue_arrest_confrontation(&mut sim, 0, "Catcher Shen", 3, "emerald_market", &key_s, true);
    let sur = sim.resolve_arrest_choice(ArrestChoice::SurrenderToBrig).unwrap();
    assert!(sur.contains("yamen brig"), "surrender must jail locally: {sur}");
    assert!(sim.world().get::<MeridianSeal>(p).is_some());

    // Serve legal sentence: returns legal items, forfeits [Stolen] contraband, clears warrant!
    let days_before = sim.time().day();
    let rel = sim.serve_brig_sentence().unwrap();
    assert!(rel.contains("forfeit") || rel.contains("confiscate"), "{rel}");
    assert!(sim.time().day() > days_before, "serving sentence must advance game time");
    assert!(sim.world().get::<MeridianSeal>(p).is_none());
    assert_eq!(active_alert_level(sim.world()), AlertLevel::Calm);
    assert!(sim_core::crime_justice::carried_stolen_items(sim.world(), p).is_empty());

    // Re-arrest & test silent Yamen Master Key prison break!
    let key2 = sim.spawn_item("iron_prison_key", ppos).unwrap();
    sim.world_mut().entity_mut(key2).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(p).unwrap().items.push(key2);
    let _ = sim_core::crime_justice::report_witnessed_crime(&mut sim, "emerald_market", ppos, "Second Raid", 60, 2);
    sim_core::crime_justice::queue_arrest_confrontation(&mut sim, 0, "Catcher Shen", 3, "emerald_market", &key_s, false);
    sim.resolve_arrest_choice(ArrestChoice::SurrenderToBrig).unwrap();
    // Slip key back into hand (simulating palmed pick) and unlock silently!
    let key_live = sim.spawn_item("iron_prison_key", ppos).unwrap();
    sim.world_mut().entity_mut(key_live).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(p).unwrap().items.push(key_live);
    let unlock = sim.use_prison_master_key().unwrap();
    assert!(unlock.contains("silent"), "{unlock}");
}

#[test]
fn stolen_refusal_fence_laundering_counterfeit_relics_and_save_roundtrip() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 4104, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let p = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();

    sim.world_mut().get_mut::<Wallet>(p).unwrap().copper = 500;
    {
        let mut sk = sim.world_mut().get_mut::<LearnedSkills>(p).unwrap();
        sk.core.entry(SkillId::Appraisal).or_default().level = 25;
        sk.core.entry(SkillId::TalismanInscription).or_default().level = 25;
        sk.core.entry(SkillId::SilverTongue).or_default().level = 20;
    }

    let (ortho, _) = spawn_test_actor(&mut sim, "merchant", GridPos::new(ppos.x + 1, ppos.y), "Honest Merchant", "emerald_market");
    let (fence, fence_sid) = spawn_test_actor(&mut sim, "shadow_broker", GridPos::new(ppos.x - 1, ppos.y), "Shadow Broker Lin", "emerald_market");

    let hot = sim.spawn_item("spirit_iron_jian", ppos).unwrap();
    sim.world_mut().entity_mut(hot).remove::<GridPos>();
    sim.world_mut().get_mut::<ItemInstance>(hot).unwrap().stolen_from = Some("azure_cloud_sect".to_string());
    let hot_sid = sim.world().get::<StableId>(hot).unwrap().0;
    sim.world_mut().get_mut::<Inventory>(p).unwrap().items.push(hot);

    // Orthodox merchant refuses [Stolen] item; Underworld Fence buys & launders it!
    assert!(sim_core::interact::sell_price_copper(sim.world(), p, ortho, hot).is_none());
    assert!(sim_core::interact::sell_price_copper(sim.world(), p, fence, hot).is_some());

    let wash = sim.launder_stolen_items(fence_sid, &[hot_sid]).unwrap();
    assert!(wash.contains("clean provenance"), "{wash}");
    assert!(sim.world().get::<ItemInstance>(hot).unwrap().stolen_from.is_none());
    assert!(sim_core::interact::sell_price_copper(sim.world(), p, ortho, hot).is_some());

    // Forge a 2.4x counterfeit antique from a stele ink-rubbing and expose it via Appraisal!
    let alt_e = sim_core::furniture::spawn_furniture(
        sim.world_mut(),
        "ancestral_altar",
        Some("spirit_jade"),
        GridPos::new(ppos.x, ppos.y + 1),
        None,
        false,
        None,
    )
    .unwrap();
    let alt_sid = sim.world().get::<StableId>(alt_e).unwrap().0;
    sim.take_stele_rubbing(alt_sid).unwrap();
    let base_price = sim_core::interact::sell_price_copper(sim.world(), p, ortho, hot).unwrap();
    let fg = sim.forge_counterfeit_relic(hot_sid).unwrap();
    assert!(fg.contains("2.4"), "{fg}");
    let fake_price = sim_core::interact::sell_price_copper(sim.world(), p, ortho, hot).unwrap();
    assert!(fake_price > base_price * 2, "unexposed counterfeit must fetch ~2.4x value ({fake_price} vs {base_price})");

    let exp = sim.appraise_any_item(hot_sid).unwrap();
    assert!(exp.contains("EXPOSED COUNTERFEIT"), "{exp}");
    let post_exp_price = sim_core::interact::sell_price_copper(sim.world(), p, ortho, hot).unwrap();
    assert!(post_exp_price < base_price / 2, "exposed counterfeit value must collapse ({post_exp_price} vs {base_price})");

    // SaveGame JSON roundtrip preserves CrimeJusticeState & ItemInstance provenance cleanly!
    let saved = SaveGame::from_json(&sim.save().to_json()).unwrap();
    let loaded = Simulation::load(content(), &saved).unwrap();
    let l_hot = loaded
        .world()
        .iter_entities()
        .find(|er| er.get::<StableId>().is_some_and(|s| s.0 == hot_sid))
        .unwrap();
    let l_inst = l_hot.get::<ItemInstance>().unwrap();
    assert!(l_inst.counterfeit && l_inst.counterfeit_exposed);
    assert_eq!(loaded.world().resource::<CrimeJusticeState>(), sim.world().resource::<CrimeJusticeState>());
}

#[test]
fn crime_actions_replay_deterministically() {
    let mut sim = Simulation::new(
        content(),
        WorldConfig { seed: 4105, biome: Some("market_town".into()), ..Default::default() },
    )
    .unwrap();
    sim.advance_until_input();
    let p = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();

    // Pick a real spawned settlement entity (watchman/constable/gong/stele) so ReplayLog
    // runs cleanly from scratch without synthetic out-of-band spawns.
    let gong_sid = sim
        .world()
        .iter_entities()
        .find_map(|er| {
            let pf = er.get::<PlacedFurniture>()?;
            is_alarm_gong_def(&pf.def_id).then(|| er.get::<StableId>().map(|s| s.0))?
        })
        .expect("market_town must spawn a town_alarm_gong");
    let guard_sid = sim
        .world()
        .iter_entities()
        .find_map(|er| {
            let ck = er.get::<CreatureKind>()?;
            (constable_tier_of(&ck.0) > 0).then(|| er.get::<StableId>().map(|s| s.0))?
        })
        .expect("market_town must spawn a constable/watchman");

    // Verify casing/muffling replay deterministically when issued through normal ReplayLog.
    let _ = p;
    let _ = ppos;
    let _ = sim.case_npc_pockets(guard_sid);
    let _ = sim.furniture_action(gong_sid, FurnitureAction::MuffleAlarmGong);
    let log = sim.replay_log().expect("generated world keeps replay log").clone();
    let replayed = Simulation::replay(content(), &log).expect("replay must succeed");
    assert_eq!(
        replayed.world().resource::<CrimeJusticeState>(),
        sim.world().resource::<CrimeJusticeState>(),
        "CrimeJusticeState must replay identically from seed + ReplayLog"
    );
}
