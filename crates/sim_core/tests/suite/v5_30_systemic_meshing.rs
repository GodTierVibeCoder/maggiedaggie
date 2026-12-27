//! Systemic Meshing Pass (Batches 1 & 2) integration tests for `v0.5.30`.

use sim_core::companions::{CompanionDoctrine, CompanionOrder, decide_companion_turn, preferred_stance_for_doctrine};
use sim_core::components::*;
use sim_core::content::{ContentRegistry, Element, load_mods_dir};
use sim_core::crafts::{count_craft_material, consume_craft_materials};
use sim_core::dao_creation::{ArtDelivery, ArtPayload, CustomArtSpec, evaluate_custom_art_budget};
use sim_core::dungeon::Dungeon;
use sim_core::festivals::{FestivalKind, FestivalState};
use sim_core::furniture::spawn_furniture;
use sim_core::grid::GridPos;
use sim_core::jianghu_code::{JianghuCodeState, record_blood_feud, record_evidence};
use sim_core::lore_codex::LoreCodexState;
use sim_core::manuals::{ManualFragmentState, deduction_chance_for};
use sim_core::martial_arts::{MartialChoreography, MartialStance};
use sim_core::mortal_empire::MortalEmpireState;
use sim_core::sect::SectState;
use sim_core::sect_commander::{SectCommanderState, tick_sect_commander};
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::surfaces::{SurfaceCell, SurfaceKind, SurfaceMap, is_outdoor_surface, react_element_at, tick_surfaces_and_tribulation};
use sim_core::systems::{GameTime, TICKS_PER_DAY};
use sim_core::teahouse::TeahouseDrink;
use sim_core::world_depth::{WeatherKind, WorldDepthState};
use std::path::PathBuf;

fn load_core() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    load_mods_dir(&dir).expect("load mods")
}

fn spawn_sim(seed: u64, biome: &str) -> Simulation {
    Simulation::new(
        load_core(),
        WorldConfig {
            seed,
            biome: Some(biome.to_string()),
            ..Default::default()
        },
    )
    .expect("new sim")
}

fn add_item_to_entity(sim: &mut Simulation, owner: sim_core::Entity, def_id: &str) -> sim_core::Entity {
    let pos = sim.player_pos().unwrap_or(GridPos::new(1, 1));
    let e = sim.spawn_item(def_id, pos).expect("spawn item");
    let _ = sim.world_mut().entity_mut(e).remove::<GridPos>();
    if sim.world().get::<Inventory>(owner).is_none() {
        sim.world_mut().entity_mut(owner).insert(Inventory::default());
    }
    sim.world_mut()
        .get_mut::<Inventory>(owner)
        .expect("inv")
        .items
        .push(e);
    e
}

#[test]
fn batch1_craft_from_nearby_chest_and_theft_guard() {
    let mut sim = spawn_sim(9101, "river_village");
    let player = sim.player().expect("player");
    let ppos = sim.player_pos().expect("ppos");

    // 1. Unlocked unowned chest within 2 tiles counts & consumes after pack.
    let chest = spawn_furniture(
        sim.world_mut(),
        "wooden_chest",
        Some("wood"),
        GridPos::new(ppos.x + 1, ppos.y),
        None,
        false,
        None,
    )
    .expect("spawn chest");
    add_item_to_entity(&mut sim, player, "raw_timber_log");
    add_item_to_entity(&mut sim, chest, "raw_timber_log");
    add_item_to_entity(&mut sim, chest, "raw_timber_log");

    // 2. Locked chest and other-faction chest must NEVER be counted or consumed!
    let locked = spawn_furniture(
        sim.world_mut(),
        "wooden_chest",
        Some("wood"),
        GridPos::new(ppos.x - 1, ppos.y),
        None,
        false,
        None,
    )
    .expect("spawn locked");
    sim.world_mut().get_mut::<PlacedFurniture>(locked).expect("pf").locked = true;
    add_item_to_entity(&mut sim, locked, "raw_timber_log");

    let merchant = spawn_furniture(
        sim.world_mut(),
        "wooden_chest",
        Some("wood"),
        GridPos::new(ppos.x, ppos.y + 1),
        Some("emerald_market"),
        false,
        None,
    )
    .expect("spawn merchant chest");
    add_item_to_entity(&mut sim, merchant, "raw_timber_log");

    let (pack, chest_cnt) = count_craft_material(sim.world(), player, "raw_timber_log");
    assert_eq!(pack, 1, "expected 1 log in pack");
    assert_eq!(chest_cnt, 2, "only unlocked unowned chest should count (got {chest_cnt})");

    // Consume 2 logs: takes 1 from pack, then 1 from unlocked chest.
    consume_craft_materials(sim.world_mut(), player, "raw_timber_log", 2);
    let (pack_after, chest_after) = count_craft_material(sim.world(), player, "raw_timber_log");
    assert_eq!(pack_after, 0);
    assert_eq!(chest_after, 1);
    assert_eq!(sim.world().get::<Inventory>(locked).expect("inv").items.len(), 1);
    assert_eq!(sim.world().get::<Inventory>(merchant).expect("inv").items.len(), 1);
}

#[test]
fn batch1_sect_treasury_chest_and_festival_morale() {
    let mut sim = spawn_sim(9102, "river_village");
    let res = sim.found_sect(Some("Cloud Mist Pavilion".to_string()));
    assert!(res.is_ok(), "found_sect failed: {res:?}");
    let coffer_sid = sim.world().resource::<SectState>().treasury_chest_sid;
    assert!(coffer_sid.is_some(), "founding a sect should spawn a Sect Treasury Coffer");

    // Verify disciple drama can fall back to the physical coffer when pill_stock == 0.
    sim.world_mut().resource_mut::<SectState>().pill_stock = 0;
    let _ = sim.sect_commander_action("trigger_drama_sample", 0, "");
    let eid = sim.world().resource::<SectCommanderState>().drama_events[0].id;
    let msg = sim
        .sect_commander_action("resolve_drama", eid as i64, "0")
        .expect("resolve drama");
    assert!(
        msg.contains("Sect Treasury Coffer"),
        "expected treasury fallback note, got: {msg}"
    );

    // Active yearly festival boosts sect disciple mood on daily tick.
    let dsid = sim
        .world()
        .iter_entities()
        .find(|e| e.contains::<sim_core::sect::ColonistAi>() && !e.contains::<Dead>())
        .and_then(|e| e.get::<StableId>().map(|s| s.0))
        .expect("disciple sid");
    sim.world_mut()
        .resource_mut::<SectCommanderState>()
        .disciple_moods
        .insert(dsid, 60);
    sim.world_mut()
        .resource_mut::<FestivalState>()
        .festival_override = Some(FestivalKind::LanternYuanxiao);
    sim.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY * 4;
    tick_sect_commander(sim.world_mut());
    let mood_after = *sim
        .world()
        .resource::<SectCommanderState>()
        .disciple_moods
        .get(&dsid)
        .unwrap_or(&0);
    assert!(mood_after >= 68, "expected festival morale boost >= 68, got {mood_after}");
}

#[test]
fn batch1_weather_five_phase_combat_surfaces() {
    let mut sim = spawn_sim(9103, "river_village");
    let ppos = sim.player_pos().expect("ppos");
    let cell = GridPos::new(ppos.x + 1, ppos.y);

    // Outdoor Thunderstorm conducts Metal without pre-existing puddle.
    assert!(is_outdoor_surface(sim.world()));
    sim.world_mut()
        .resource_mut::<WorldDepthState>()
        .weather_override = Some(WeatherKind::Thunderstorm);
    let dmg_storm = react_element_at(sim.world_mut(), cell, Element::Metal);
    assert!(dmg_storm >= 8, "expected Thunderstorm lightning arc >= 8, got {dmg_storm}");

    // Outdoor Rainstorm/Thunderstorm extinguishes Fire twice as fast.
    sim.world_mut()
        .resource_mut::<SurfaceMap>()
        .0
        .insert(cell, SurfaceCell { kind: SurfaceKind::Fire, ttl: Some(2) });
    tick_surfaces_and_tribulation(sim.world_mut());
    assert!(
        sim.world().resource::<SurfaceMap>().get(cell).is_none(),
        "fire TTL=2 should extinguish in 1 rain tick"
    );

    // Outdoor Blizzard flash-freezes Element::Water into IceSheet and freezes puddles on tick 4.
    sim.world_mut()
        .resource_mut::<WorldDepthState>()
        .weather_override = Some(WeatherKind::Blizzard);
    let _ = react_element_at(sim.world_mut(), cell, Element::Water);
    assert_eq!(
        sim.world().resource::<SurfaceMap>().get(cell).map(|c| c.kind),
        Some(SurfaceKind::IceSheet)
    );
    let cell2 = GridPos::new(ppos.x + 2, ppos.y);
    sim.world_mut()
        .resource_mut::<SurfaceMap>()
        .0
        .insert(cell2, SurfaceCell { kind: SurfaceKind::Water, ttl: Some(8) });
    sim.world_mut().resource_mut::<GameTime>().ticks = 4;
    tick_surfaces_and_tribulation(sim.world_mut());
    assert_eq!(
        sim.world().resource::<SurfaceMap>().get(cell2).map(|c| c.kind),
        Some(SurfaceKind::IceSheet),
        "blizzard tick 4 should freeze temporary water puddle"
    );

    // Underground floor ignores outdoor weather completely.
    sim.world_mut().resource_mut::<Dungeon>().floor = 1;
    assert!(!is_outdoor_surface(sim.world()));
}

#[test]
fn batch1_companion_stances_teahouse_chuan_gong_and_lore_manuals_dao() {
    let mut sim = spawn_sim(9104, "river_village");
    let player = sim.player().expect("player");
    let player_sid = sim.world().get::<StableId>(player).expect("sid").0;
    let ppos = sim.player_pos().expect("ppos");

    // Spawn a sworn companion next to player.
    let comp = sim
        .spawn_creature("wanderer", GridPos::new(ppos.x + 1, ppos.y), false)
        .expect("spawn comp");
    let comp_sid = sim.world().get::<StableId>(comp).expect("comp sid").0;
    sim.world_mut().entity_mut(comp).remove::<NeutralAi>().insert((
        Companion { leader: player_sid },
        CompanionOrder {
            doctrine: CompanionDoctrine::Aggressive,
            ..Default::default()
        },
    ));

    // Doctrine -> MartialStance sync.
    decide_companion_turn(sim.world_mut(), comp);
    assert_eq!(
        sim.world().get::<MartialChoreography>(comp).map(|m| m.stance),
        Some(preferred_stance_for_doctrine(CompanionDoctrine::Aggressive))
    );
    assert_eq!(
        sim.world().get::<MartialChoreography>(comp).map(|m| m.stance),
        Some(MartialStance::Fierce)
    );

    // Teahouse drink shares a round with nearby companions + Festival toast bonus.
    sim.world_mut()
        .get_mut::<Wallet>(player)
        .expect("wallet")
        .receive_copper_value(100);
    let tbl = spawn_furniture(
        sim.world_mut(),
        "tea_table",
        Some("wood"),
        GridPos::new(ppos.x, ppos.y + 1),
        None,
        false,
        None,
    )
    .expect("spawn table");
    let tbl_sid = sim.world().get::<StableId>(tbl).expect("tbl sid").0;
    sim.world_mut()
        .resource_mut::<FestivalState>()
        .festival_override = Some(FestivalKind::MidAutumnZhongqiu);
    let drink_msg = sim
        .order_teahouse_drink_and_eavesdrop(tbl_sid, TeahouseDrink::LongjingTea, false)
        .expect("order drink");
    assert!(drink_msg.contains("Shared a round"), "got: {drink_msg}");
    assert!(drink_msg.contains("Mid-Autumn Toast"), "got: {drink_msg}");
    assert!(sim.world().get::<CompanionOrder>(comp).expect("ord").bond_xp >= 12);

    // Chuan Gong grants companion XP, weapon intent, and records a LifeDebt.
    let debts_before = sim.jianghu_code().unpaid_debt_count();
    let cg_msg = sim.impart_chuan_gong(comp_sid, false).expect("chuan gong");
    assert!(cg_msg.contains("Chuan Gong"));
    assert_eq!(sim.jianghu_code().unpaid_debt_count(), debts_before + 1);
    assert!(sim.world().get::<CompanionOrder>(comp).expect("ord").bond_xp >= 97);

    // Lore Codex boosts Torn Manual deduction chance; completed manual boosts Dao Forge cap & discount.
    if let Some(mut ps) = sim.world_mut().get_mut::<sim_core::persona_stats::PersonaStats>(player) {
        ps.wit = 30;
    }
    let base_chance = deduction_chance_for(sim.world(), player, 0);
    sim.world_mut()
        .resource_mut::<LoreCodexState>()
        .discovered_myth_ids
        .insert("sundered_heaven_war".to_string());
    let lore_chance = deduction_chance_for(sim.world(), player, 0);
    assert!(lore_chance > base_chance, "expected {lore_chance} > {base_chance}");

    let spec = CustomArtSpec {
        delivery: Some(ArtDelivery::CleaveArc),
        payloads: vec![ArtPayload::QiSiphon],
        ..Default::default()
    };
    let f_before = evaluate_custom_art_budget(sim.world(), player, &spec);
    sim.world_mut()
        .resource_mut::<ManualFragmentState>()
        .completed_sets
        .push("nine_yin_sutra".to_string());
    let f_after = evaluate_custom_art_budget(sim.world(), player, &spec);
    assert!(f_after.budget_cap >= f_before.budget_cap + 4);
    assert!(f_after.budget_used <= f_before.budget_used);
}

#[test]
fn batch2_crime_jianghu_code_weijunzi_and_auction_blackmail_festival_canjuan() {
    let mut sim = spawn_sim(9201, "market_town");
    let player = sim.player().expect("player");
    let ppos = sim.player_pos().expect("ppos");

    // Seed a Weijunzi hypocrite state and commit a high-heat unmasked crime -> exposed!
    {
        let mut jc = sim.world_mut().resource_mut::<JianghuCodeState>();
        jc.public_renown = 60;
        jc.secret_karma = 40;
        jc.unmasked_hypocrite = false;
    }
    let _ = sim_core::crime_justice::report_witnessed_crime(
        &mut sim,
        "emerald_market",
        ppos,
        "brazen vault robbery",
        90,
        2,
    );
    assert!(sim.jianghu_code().unmasked_hypocrite, "high-heat unmasked crime must expose Weijunzi");
    assert!(sim.jianghu_code().active_evidence_count() >= 1);
    assert!(
        sim.world()
            .resource::<MortalEmpireState>()
            .edicts_log
            .iter()
            .any(|l| l.contains("Dragon-Guard scandal dossier"))
    );

    // Open auction with active evidence + festival + uncollected Canjuan -> spawns special lots.
    sim.world_mut()
        .resource_mut::<FestivalState>()
        .festival_override = Some(FestivalKind::MidAutumnZhongqiu);
    sim.world_mut()
        .get_mut::<Wallet>(player)
        .expect("wallet")
        .receive_copper_value(2000);
    let _ = sim.open_auction().expect("open auction");
    let lots = sim
        .world()
        .resource::<sim_core::commerce::CommerceState>()
        .auction
        .as_ref()
        .expect("auction session")
        .lots
        .clone();
    assert!(
        lots.iter().any(|l| l.blackmail_evidence_id.is_some()),
        "auction should list Blackmail Dossier lot"
    );
    assert!(
        lots.iter().any(|l| l.category_note == "Festival Rarity"),
        "auction should list Festival Rarity lot"
    );
}

#[test]
fn batch2_wulin_feud_and_lineage_inheritance_vault() {
    let mut sim = spawn_sim(9202, "river_village");
    let player = sim.player().expect("player");
    let ppos = sim.player_pos().expect("ppos");

    // Seed a Blood Feud and found a sect, then enter Wulin Dahui -> pulls feud rival into bracket!
    let _ = sim.found_sect(Some("Iron Lotus Hall".to_string()));
    let prest_before = sim.world().resource::<SectState>().prestige;
    let fid = record_blood_feud(
        sim.world_mut(),
        "Elder Bai".to_string(),
        "azure_cloud_sect".to_string(),
        8888,
        1,
    );
    let _ = sim.enter_wulin_assembly(false).expect("enter wulin");
    assert_eq!(sim.wulin_assembly().summit_feud_id, Some(fid));
    let _ = sim.wulin_cloud_duel_bout(false).expect("win peak duel");
    assert!(sim.jianghu_code().blood_feuds.iter().any(|f| f.id == fid && f.resolved));
    assert!(sim.world().resource::<SectState>().prestige >= prest_before + 15);
    let _ = sim.exit_wulin_assembly(false);

    // Inheritance Cave spawns an Inheritance Vault Chest and preserves stocked items.
    let vault = spawn_furniture(
        sim.world_mut(),
        "iron_vault_chest",
        Some("iron"),
        GridPos::new(ppos.x + 1, ppos.y),
        None,
        false,
        None,
    )
    .expect("spawn vault");
    sim.world_mut()
        .entity_mut(vault)
        .insert(DisplayName("Inheritance Vault Chest".to_string()));
    add_item_to_entity(&mut sim, vault, "spirit_stone");
    let _ = sim.carve_inheritance_cave("Remember the rain.", false).expect("carve cave");
    let cave = sim.legacy_arts().inheritance_caves.last().expect("cave");
    assert!(cave.vault_items.iter().any(|id| id == "spirit_stone"));

    // Claiming grants vaulted items cleanly.
    let stones_before = sim
        .world()
        .get::<Inventory>(player)
        .expect("inv")
        .items
        .iter()
        .filter(|&&e| sim.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "spirit_stone"))
        .count();
    let _ = sim.claim_inheritance_cave(cave.id, false).expect("claim cave");
    let stones_after = sim
        .world()
        .get::<Inventory>(player)
        .expect("inv")
        .items
        .iter()
        .filter(|&&e| sim.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "spirit_stone"))
        .count();
    assert!(stones_after > stones_before, "claim should grant vaulted spirit_stone");

    // Verify Tabloid picks up Five Greats / active warrant / cave live headlines!
    let _ = record_evidence(
        sim.world_mut(),
        "Innkeeper".to_string(),
        "jianghu".to_string(),
        "broke a bowl".to_string(),
    );
    let issue = sim_core::wacky_mini::publish_tabloid_issue(sim.world_mut(), 10);
    assert!(issue >= 1);
    assert!(!sim.world().resource::<sim_core::wacky_mini::WackyMiniState>().tabloid_headlines.is_empty());
}

#[test]
fn polish_hover_summary_shows_stance_chest_eligibility_and_weather() {
    let mut sim = spawn_sim(9301, "river_village");
    let player = sim.player().expect("player");
    let player_sid = sim.world().get::<StableId>(player).expect("sid").0;
    let ppos = sim.player_pos().expect("ppos");

    let c_free = GridPos::new(ppos.x + 1, ppos.y);
    let c_own = GridPos::new(ppos.x - 1, ppos.y);
    let c_comp = GridPos::new(ppos.x, ppos.y + 1);

    spawn_furniture(sim.world_mut(), "wooden_chest", Some("wood"), c_free, None, false, None)
        .expect("free chest");
    spawn_furniture(
        sim.world_mut(),
        "wooden_chest",
        Some("wood"),
        c_own,
        Some("emerald_market"),
        false,
        None,
    )
    .expect("owned chest");

    let comp = sim.spawn_creature("wanderer", c_comp, false).expect("comp");
    sim.world_mut().entity_mut(comp).remove::<NeutralAi>().insert((
        Companion { leader: player_sid },
        MartialChoreography {
            stance: MartialStance::Fierce,
            ..Default::default()
        },
    ));
    sim.world_mut()
        .resource_mut::<WorldDepthState>()
        .weather_override = Some(WeatherKind::Thunderstorm);
    sim.refresh_vision();

    let h_free = sim.hover_tile_summary(c_free);
    assert!(h_free.contains("[Craft-Eligible Chest]"), "got: {h_free}");
    assert!(h_free.contains("Weather: Thunderstorm"), "got: {h_free}");

    let h_own = sim.hover_tile_summary(c_own);
    assert!(h_own.contains("[Owned by emerald market: Theft Risk]"), "got: {h_own}");

    let h_comp = sim.hover_tile_summary(c_comp);
    assert!(h_comp.contains("[Stance: Fierce]"), "got: {h_comp}");
}
