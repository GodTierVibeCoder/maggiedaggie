//! Phase 6 (`v0.5.30`) integration tests:
//! - Dynamic 2-Tier Earned Titles (*Minghao*) & Sticky Street Epithets (*Waihao*)
//! - Live trade/suspicion/weiya modifiers, eclipse, Storyteller legend spin, save/load & replay
//! - `E2` 3-Slot Five-Element Cauldron, Recipe Notebook re-brew & physical `ArtifactSpiritAvatar`
//! - `E4` `tianji_jade_scroll` booklet decryption & Shadow Broker alias erasure
//! - `E6` targeted *Dianxue* / Silver-Needle / Three-Corpse Leash & Spirit-Ice Crisis Wakeup
//! - Nemesis 3-state portraits, Atlas pinning & Clan Ancestor epithet preservation

use sim_core::components::{DisplayName, Inventory, NeutralAi, Persona, ProperName, Sex, StableId, Wallet};
use sim_core::martial_medicine::{AcupointKind, MartialMedicineAction};
use sim_core::natal_alchemy::{ArtifactSpiritAvatar, CauldronFire, NatalAlchemyAction};
use sim_core::tianji_scrolls::{RankingBoard, TianjiAction, TianjiState};
use sim_core::titles_epithets::{
    EarnedTitles, TitleEpithetAction, active_epithet_modifiers, award_player_epithet,
    sync_player_official_titles,
};
use sim_core::{Action, ContentRegistry, GridPos, SaveGame, Simulation, TileMap, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn new_sim(seed: u64) -> Simulation {
    let map = TileMap::from_ascii(&[
        "################",
        "#..............#",
        "#..............#",
        "#..............#",
        "#..............#",
        "#..............#",
        "################",
    ]);
    let mut sim = Simulation::with_map(content(), seed, "weeping_jade_caverns", map).unwrap();
    let _ = sim.spawn_creature("wanderer", GridPos::new(4, 3), true).unwrap();
    sim.advance_until_input();
    sim
}

#[test]
fn titles_epithets_sticky_locks_eclipse_spin_and_save_roundtrip() {
    let mut sim = new_sim(601);
    let player = sim.player().unwrap();
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
        w.copper = 120;
    }

    sync_player_official_titles(sim.world_mut());
    assert!(
        sim.world()
            .get::<EarnedTitles>(player)
            .is_some_and(|et| !et.official_titles.is_empty()),
        "player must have synced official titles"
    );

    // Earn sticky blunder epithet.
    let earned = award_player_epithet(sim.world_mut(), "soot_faced_pill_bomber");
    assert_eq!(earned.as_deref(), Some("Soot-Faced Pill Bomber"));
    assert_eq!(active_epithet_modifiers(sim.world(), player).trade_discount_pct, -4);

    // Free unequip MUST fail while sticky.
    let err = sim
        .title_epithet_action(TitleEpithetAction::SelectEpithet { masked: false, id: None })
        .unwrap_err();
    assert!(err.contains("sticky"), "expected sticky refusal, got: {err}");

    // Save/load preserves EarnedTitles and sticky lock.
    let json = sim.save().to_json();
    let mut reloaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    let rp = reloaded.player().unwrap();
    assert_eq!(
        reloaded
            .world()
            .get::<EarnedTitles>(rp)
            .and_then(|et| et.active_epithet_label(false)),
        Some("Soot-Faced Pill Bomber")
    );

    // Higher-prestige heroic deed automatically eclipses & unlocks sticky blunder!
    let hero = award_player_epithet(sim.world_mut(), "silver_needle_bodhisattva");
    assert_eq!(hero.as_deref(), Some("Silver-Needle Bodhisattva"));
    assert_eq!(active_epithet_modifiers(sim.world(), player).trade_discount_pct, 5);
    assert!(
        sim.title_epithet_action(TitleEpithetAction::SelectEpithet { masked: false, id: None })
            .is_ok(),
        "eclipsed epithet must be freely clearable"
    );

    // Separate Masked Alias ledger keeps sticky blunder independent.
    let _ = award_player_epithet(sim.world_mut(), "sticky_fingers");
    sim.world_mut().resource_mut::<TianjiState>().mask_active = true;
    let _ = award_player_epithet(sim.world_mut(), "the_gong_ringer");
    assert_eq!(
        sim.world()
            .get::<EarnedTitles>(player)
            .and_then(|et| et.active_epithet_label(true)),
        Some("The Gong-Ringer")
    );
    assert_eq!(
        sim.world()
            .get::<EarnedTitles>(player)
            .and_then(|et| et.active_epithet_label(false)),
        Some("Sticky-Fingers")
    );

    // Storyteller legend spin clears sticky lock on active ledger.
    let spin_msg = sim
        .title_epithet_action(TitleEpithetAction::SpinNewLegend { masked: true })
        .unwrap();
    assert!(spin_msg.contains("Storytellers"));
    assert!(
        sim.world()
            .get::<EarnedTitles>(player)
            .and_then(|et| et.active_epithet_entry(true))
            .is_some_and(|e| !e.sticky)
    );
}

#[test]
fn spawned_npcs_receive_deterministic_earned_titles() {
    let mut sim = new_sim(602);
    let npc = sim.spawn_creature("blacksmith", GridPos::new(6, 3), false).unwrap();
    let et = sim.world().get::<EarnedTitles>(npc).expect("spawned NPC should carry EarnedTitles");
    assert_eq!(et.active_official_label(), Some("Forge Master"));
}

#[test]
fn cauldron_three_slot_notebook_and_physical_artifact_avatar() {
    let mut sim = new_sim(603);
    let player = sim.player().unwrap();
    // Spawn two sets of harmonious reagents for brew + 1-click re-brew.
    let mut set1 = [0u64; 3];
    for (idx, iid) in ["lingzhi", "blood_ginseng", "frost_lotus"].iter().enumerate() {
        let ie = sim.spawn_item(iid, GridPos::new(4, 3)).unwrap();
        sim.world_mut().entity_mut(ie).remove::<GridPos>();
        set1[idx] = sim.world().get::<StableId>(ie).unwrap().0;
        sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(ie);
        // Second set for notebook re-brew.
        let ie2 = sim.spawn_item(iid, GridPos::new(4, 3)).unwrap();
        sim.world_mut().entity_mut(ie2).remove::<GridPos>();
        sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(ie2);
    }

    let brew_msg = sim
        .natal_alchemy_action(NatalAlchemyAction::BrewThreeSlotCauldron {
            slots: set1,
            fire: CauldronFire::SteadyFlame,
        })
        .unwrap();
    assert!(brew_msg.contains("saved formula to Notebook"), "got: {brew_msg}");
    assert_eq!(sim.natal_alchemy().notebook.len(), 1);

    // 1-click re-brew from Recipe Notebook.
    let reb_msg = sim
        .natal_alchemy_action(NatalAlchemyAction::RebrewNotebookFormula(0))
        .unwrap();
    assert!(reb_msg.contains("3 Slot Cauldron"), "got: {reb_msg}");
    assert_eq!(sim.natal_alchemy().notebook[0].times_brewed, 2);

    // Nurture Natal Fabao & toggle physical ArtifactSpiritAvatar entity.
    let _ = sim
        .natal_alchemy_action(NatalAlchemyAction::ForgeOrNurtureNatalFabao)
        .unwrap();
    let _ = sim
        .natal_alchemy_action(NatalAlchemyAction::ProjectArtifactSpiritAvatar)
        .unwrap();
    let avatar_count = sim
        .world()
        .iter_entities()
        .filter(|er| er.contains::<ArtifactSpiritAvatar>())
        .count();
    assert_eq!(avatar_count, 1, "manifested spirit avatar must exist as an ECS entity");

    // Save/load retains ArtifactSpiritAvatar.
    let json = sim.save().to_json();
    let loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(
        loaded
            .world()
            .iter_entities()
            .filter(|er| er.contains::<ArtifactSpiritAvatar>())
            .count(),
        1
    );

    // Recall despawns it cleanly.
    let _ = sim
        .natal_alchemy_action(NatalAlchemyAction::ProjectArtifactSpiritAvatar)
        .unwrap();
    assert_eq!(
        sim.world()
            .iter_entities()
            .filter(|er| er.contains::<ArtifactSpiritAvatar>())
            .count(),
        0
    );
}

#[test]
fn tianji_jade_booklet_use_and_compromised_alias_erasure() {
    let mut sim = new_sim(604);
    let player = sim.player().unwrap();
    let hidden_before = sim.tianji().hidden_count();
    assert!(hidden_before > 0);

    let scroll = sim.spawn_item("tianji_jade_scroll", GridPos::new(4, 3)).unwrap();
    sim.world_mut().entity_mut(scroll).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(scroll);

    sim.submit(Action::Use(scroll));
    sim.advance_until_input();
    assert!(
        sim.tianji().hidden_count() < hidden_before,
        "using tianji_jade_scroll should decrypt hidden Tianji entries"
    );

    // Erase compromised masked alias.
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
        w.copper = 100;
    }
    sim.world_mut().resource_mut::<TianjiState>().masked_bounty = 140;
    let old_alias = sim.tianji().masked_alias.clone();
    let msg = sim
        .tianji_action(TianjiAction::EraseCompromisedAlias(2))
        .unwrap();
    assert!(msg.contains("0c"), "got: {msg}");
    assert_eq!(sim.tianji().masked_bounty, 0);
    assert_ne!(sim.tianji().masked_alias, old_alias);

    // 3-state Tianji portraits produce valid 96x96 RGBA buffers.
    let rgba = sim.tianji_entry_portrait_rgba(RankingBoard::HeavenRoll, 1);
    assert_eq!(rgba.len(), 96 * 96 * 4);
}

#[test]
fn physician_targeted_actions_and_spirit_ice_crisis_wakeup() {
    let mut sim = new_sim(605);
    let npc = sim.spawn_creature("villager", GridPos::new(5, 3), false).unwrap();
    sim.world_mut()
        .entity_mut(npc)
        .insert((DisplayName("Elder Lin".to_string()), ProperName, NeutralAi));
    let nsid = sim.world().get::<StableId>(npc).unwrap().0;
    let player = sim.player().unwrap();

    // Missing required items/conditions must be rejected in Phase 7.5.
    assert!(
        sim.martial_medicine_action(MartialMedicineAction::SilverNeedleTarget { target_sid: nsid })
            .is_err(),
        "SilverNeedleTarget should require silver_needle_roll and an injury/debuff"
    );
    assert!(
        sim.martial_medicine_action(MartialMedicineAction::ImplantThreeCorpseTarget { target_sid: nsid })
            .is_err(),
        "ImplantThreeCorpseTarget should require three_corpse_brain_pill and <=45% HP"
    );

    // Grant real medical consumables and wound Elder Lin below 45% HP.
    for kind in ["silver_needle_roll", "three_corpse_brain_pill", "lingzhi"] {
        let it = sim.spawn_item(kind, GridPos::new(4, 3)).unwrap();
        sim.world_mut().entity_mut(it).remove::<GridPos>();
        sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(it);
    }
    if let Some(mut h) = sim.world_mut().get_mut::<sim_core::components::Health>(npc) {
        h.current = (h.max / 3).max(1);
    }

    let d_msg = sim
        .martial_medicine_action(MartialMedicineAction::StrikeAcupointTarget {
            target_sid: nsid,
            kind: AcupointKind::MuteMeridian,
        })
        .unwrap();
    assert!(d_msg.contains("Elder Lin"), "got: {d_msg}");

    let c_msg = sim
        .martial_medicine_action(MartialMedicineAction::SilverNeedleTarget { target_sid: nsid })
        .unwrap();
    assert!(c_msg.contains("Elder Lin"), "got: {c_msg}");

    // Silver-needle cure healed Elder Lin; wound again below 45% HP to test Three-Corpse leash.
    if let Some(mut h) = sim.world_mut().get_mut::<sim_core::components::Health>(npc) {
        h.current = (h.max / 3).max(1);
    }
    let l_msg = sim
        .martial_medicine_action(MartialMedicineAction::ImplantThreeCorpseTarget { target_sid: nsid })
        .unwrap();
    assert!(l_msg.contains("30 day"), "got: {l_msg}");
    let r_msg = sim
        .martial_medicine_action(MartialMedicineAction::GrantThreeCorpseAntidote(0))
        .unwrap();
    assert!(r_msg.contains("renewed"), "got: {r_msg}");

    // Seed a Warlord Nemesis to trigger E6 Spirit-Ice Crisis Wakeup before 30 years elapse.
    {
        let mut nb = sim.world_mut().resource_mut::<sim_core::nemesis::NemesisBoard>();
        nb.enabled = true;
        nb.records.push(sim_core::nemesis::NemesisRecord {
            id: 77,
            name: "Xue Ba".to_string(),
            epithet: "Iron-Fang".to_string(),
            creature: "bandit_chief".to_string(),
            faction: "black_wind_bandits".to_string(),
            rank: 4,
            level: 18,
            grudge: 80,
            personality: vec![],
            persona: Some(Persona { sex: Sex::Male, age: 44 }),
            portrait: None,
            traits: vec![],
            revealed: 0,
            scars: vec![],
            history: vec![],
            status: sim_core::nemesis::NemesisStatus::Active,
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
    let ice_msg = sim
        .martial_medicine_action(MartialMedicineAction::EntombInSpiritIce(30))
        .unwrap();
    assert!(ice_msg.contains("CRISIS WAKEUP"), "expected early crisis wakeup, got: {ice_msg}");
    assert!(sim.martial_medicine().entombed_years_total < 30);
    assert!(sim.martial_medicine().crisis_wakeup_alert.is_some());
}

#[test]
fn nemesis_portraits_atlas_pin_and_clan_ancestor_epithet() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 606, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let _ = sim.dev_sandbox_action("demo_phase6_jianghu", "").unwrap();

    // Nemesis 3-state portraits & Atlas pinning.
    let first_id = sim.world().resource::<sim_core::nemesis::NemesisBoard>().records[0].id;
    let (_, bytes) = sim.nemesis_portrait_viewed(first_id).expect("nemesis portrait");
    assert_eq!(bytes.len(), 96 * 96 * 4);
    let pin_msg = sim.pin_nemesis_on_atlas(first_id).unwrap();
    assert!(pin_msg.contains("Atlas"), "got: {pin_msg}");

    // Clan portrait & memorial sepia tint.
    let aid = sim.clan().ancestors[0].id;
    let a_bytes = sim.clan_member_portrait_rgba(aid, true);
    assert_eq!(a_bytes.len(), 96 * 96 * 4);

    // Succeeding as a living child records the old protagonist's epithet on the Ancestor Tablet.
    let child_id = sim
        .family_tree_view()
        .members
        .into_iter()
        .find(|m| m.can_succeed)
        .expect("demo heir")
        .id;
    let _ = sim.succeed_as(child_id).unwrap();
    let latest_anc = sim.clan().ancestors.last().unwrap();
    assert!(!latest_anc.epithet.is_empty(), "ancestor tablet should preserve earned epithet");
}
