//! Phase 15 (`v0.5.30`): Upper Realms Part B tests covering Immortal manuals/recipes,
//! playable Clan Bloodline Trials + Jade Treasury, Heavenly Bulletin Boards, Censorate Field Raids,
//! Immortal Branch Sects, Ascension Relay Altar, and Embodying relayed heirs in Heaven.

use sim_core::components::{Cultivation, CurrencyKind, DirectPlayerControl, DisplayName, Inventory, StableId, Wallet};
use sim_core::heaven_court_depth::{HeavenCourtAction, clan_treasury_catalog};
use sim_core::immortal::ImmortalState;
use sim_core::living_bonds::{LivingBondsState, RoamingHeirRecord};
use sim_core::quests::{QuestLog, QuestStatus};
use sim_core::sect::ColonistAi;
use sim_core::{ContentRegistry, GridPos, SaveGame, Simulation, Tile, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn heaven_arena() -> Simulation {
    let reg = content();
    let map = TileMap::new(24, 16, Tile::Floor);
    let mut sim = Simulation::with_map(reg, 1501, "jade_cloud_terrace", map).expect("sim builds");
    sim.world_mut().resource_mut::<ImmortalState>().ascended = true;
    sim.world_mut().resource_mut::<ImmortalState>().current_world = "jade_cloud_heaven".to_string();
    let p = sim.spawn_creature("wanderer", GridPos::new(12, 8), true).expect("player spawns");
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(p) {
        c.realm = "true_immortal".to_string();
        c.stage = 0;
    }
    sim
}

#[test]
fn phase15_manuals_reagents_recipes_and_fixtures_load_cleanly() {
    let reg = content();
    for mid in [
        "phoenix_nirvana_scripture",
        "taiyi_primordial_sword_canon",
        "star_forger_titan_sutra",
        "baihu_astral_slaughter_art",
        "nether_moon_mirage_canon",
        "qinglong_empyrean_scroll",
    ] {
        assert!(reg.methods.contains_key(mid), "missing immortal method `{mid}`");
    }
    for iid in [
        "phoenix_nirvana_manual",
        "taiyi_sword_manual",
        "star_titan_manual",
        "baihu_slaughter_manual",
        "nether_moon_manual",
        "qinglong_empyrean_manual",
        "phoenix_plume_reagent",
        "celestial_dao_fruit",
        "nether_jade_shard",
    ] {
        assert!(reg.items.contains_key(iid), "missing immortal item `{iid}`");
    }
    for rid in [
        "brew_nine_turn_nirvana_pill",
        "brew_nine_turn_celestial_elixir",
        "forge_marshal_heaven_halberd",
        "forge_nether_shatter_dao",
        "forge_phoenix_plume_fan",
        "forge_empyrean_cloud_armor",
    ] {
        assert!(reg.recipes.contains_key(rid), "missing immortal recipe `{rid}`");
    }
    for fid in [
        "heavenly_bulletin_board",
        "clan_bloodline_trial_altar",
        "censorate_field_ledger",
        "ascension_relay_altar",
    ] {
        assert!(reg.furniture.contains_key(fid), "missing immortal fixture `{fid}`");
    }
}

#[test]
fn phase15_clan_trial_treasury_heaven_board_and_censor_raid() {
    let mut sim = heaven_arena();
    let p = sim.player().expect("player exists");

    // 1. Start and complete a Mystical Clan Bloodline Trial.
    let start_msg = sim
        .heaven_court_action(HeavenCourtAction::StartClanBloodlineTrial("imm_clan_phoenix_zhuque".to_string()))
        .expect("trial starts");
    assert!(start_msg.contains("Bloodline Trial begun"));
    assert!(sim.heaven_depth().active_clan_trial.is_some());
    // Defeat the Bloodline Trial Guardian legitimately before completing the trial.
    if let Some(gsid) = sim.heaven_depth().active_clan_trial.as_ref().and_then(|t| t.guardian_sid) {
        let ge = sim
            .world()
            .iter_entities()
            .find(|e| e.get::<sim_core::components::StableId>().is_some_and(|s| s.0 == gsid))
            .map(|e| e.id());
        if let Some(ent) = ge {
            sim.world_mut().entity_mut(ent).insert(sim_core::components::Dead);
        }
    }

    let done_msg = sim
        .heaven_court_action(HeavenCourtAction::CompleteClanBloodlineTrial)
        .expect("trial completes");
    assert!(done_msg.contains("Phoenix Nirvana Flame"));
    assert!(sim.heaven_depth().claimed_heritages.iter().any(|h| h == "phoenix_nirvana_flame"));
    let jade_after_trial = sim.world().get::<Wallet>(p).expect("wallet").count(CurrencyKind::ImmortalSpiritJade);
    assert!(jade_after_trial >= 1);

    // 2. Spend Immortal Spirit Jade at the Clan Treasury.
    let catalog = clan_treasury_catalog("imm_clan_phoenix_zhuque");
    assert_eq!(catalog.len(), 3);
    // Buy index 1 (reagent costing 1 Jade).
    let inv_before = sim.world().get::<Inventory>(p).map_or(0, |i| i.items.len());
    sim.heaven_court_action(HeavenCourtAction::BuyClanTreasuryItem {
        clan_id: "imm_clan_phoenix_zhuque".to_string(),
        item_idx: 1,
    })
    .expect("treasury purchase succeeds");
    let inv_after = sim.world().get::<Inventory>(p).map_or(0, |i| i.items.len());
    assert_eq!(inv_after, inv_before + 1);

    // 3. Censorate Field Ledger Raid unseals dossier and awards Jade + Evidence.
    sim.heaven_court_action(HeavenCourtAction::StartCensorateFieldRaid(0))
        .expect("censor raid succeeds");
    assert!(sim.heaven_depth().lord_dossiers[0].inspected);
    assert!(sim.heaven_depth().field_ledger_raids_done.contains(&0));
    let jade_after_raid = sim.world().get::<Wallet>(p).expect("wallet").count(CurrencyKind::ImmortalSpiritJade);
    assert!(jade_after_raid >= 2);
    assert!(sim.immortal_state().corruption_evidence >= 25);

    // 4. Heavenly Bulletin Board posts plane-specific contracts and pays Immortal Spirit Jade.
    let added = sim.discover_board_contracts("heavenly_board");
    assert!(added >= 1, "heavenly board should discover contracts");
    let qid = {
        let mut ql = sim.world_mut().resource_mut::<QuestLog>();
        let q = ql
            .quests
            .iter_mut()
            .find(|q| q.source_board == "heavenly_board")
            .expect("heavenly quest posted");
        q.status = QuestStatus::Completed;
        q.progress = q.target_count;
        q.id
    };
    let claim_msg = sim.claim_quest_reward(qid).expect("claim heavenly quest");
    assert!(claim_msg.contains("Immortal Spirit Jade"));
    let jade_after_quest = sim.world().get::<Wallet>(p).expect("wallet").count(CurrencyKind::ImmortalSpiritJade);
    assert!(jade_after_quest > jade_after_raid);
}

#[test]
fn phase15_immortal_branch_sect_relay_altar_and_embody_heir_roundtrip() {
    let mut sim = heaven_arena();
    let p = sim.player().expect("player exists");
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(p) {
        w.add(CurrencyKind::ImmortalSpiritJade, 4);
    }

    // Seed a roaming adult heir from Phase 12 so the Ascension Relay Altar pulls them upward.
    sim.world_mut().resource_mut::<LivingBondsState>().roaming_heirs.push(RoamingHeirRecord {
        npc_id: 99_001,
        name: "Lin Xinghe".to_string(),
        realm_idx: 5,
        age: 28,
        departed_day: 10,
        tianji_ranked: true,
        ascended_to_heaven: false,
        current_region: "Central Jade Plains".to_string(),
        portrait_seed: 99_001,
        skills: Vec::new(),
        equipped_def_ids: Vec::new(),
    });

    // Found Immortal Branch Sect and relay mortal kin upward.
    sim.heaven_court_action(HeavenCourtAction::FoundImmortalBranchSect {
        name: Some("Cloud-Zenith Hall".to_string()),
    })
    .expect("immortal branch sect founded");
    assert_eq!(sim.heaven_depth().immortal_branch_sect_plane.as_deref(), Some("jade_cloud_heaven"));

    let relay_msg = sim
        .heaven_court_action(HeavenCourtAction::PullMortalRosterUpward)
        .expect("relay succeeds");
    assert!(relay_msg.contains("Lin Xinghe"));
    assert!(sim.world().resource::<LivingBondsState>().roaming_heirs[0].ascended_to_heaven);

    // Find relayed heir entity and embody them directly using Phase 13's `embody_sect_member`!
    let heir_sid = sim
        .world()
        .iter_entities()
        .find(|e| {
            e.get::<DisplayName>().is_some_and(|n| n.0 == "Lin Xinghe")
                && e.get::<ColonistAi>().is_some()
        })
        .and_then(|e| e.get::<StableId>().map(|s| s.0))
        .expect("relayed heir spawned as ColonistAi disciple");

    sim.embody_sect_member(heir_sid).expect("embody relayed heir in Heaven");
    let controlled = sim.controlled_creature().expect("controlled entity");
    assert_eq!(sim.world().get::<StableId>(controlled).map(|s| s.0), Some(heir_sid));
    assert!(sim.world().get::<DirectPlayerControl>(controlled).is_some());

    // Roundtrip Save/Load preserves all Phase 15 fields cleanly.
    let json = sim.save().to_json();
    let loaded = Simulation::load(content(), &SaveGame::from_json(&json).expect("valid json")).expect("load ok");
    assert_eq!(loaded.heaven_depth().immortal_branch_sect_plane.as_deref(), Some("jade_cloud_heaven"));
    assert!(loaded.heaven_depth().relayed_mortal_roster.iter().any(|n| n == "Lin Xinghe"));
}
