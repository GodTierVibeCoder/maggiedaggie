use sim_core::biaoju_caravan::{ActiveBiaojuEscort, BiaojuCargoKind, BiaojuState, trigger_biaoju_cargo_event};
use sim_core::components::*;
use sim_core::content::ContentRegistry;
use sim_core::dongfu::tick_feng_shui_exposure;
use sim_core::ecology_phenomena::{EcologyPhenomenaState, PhenomenaAction, step_ecology_day};
use sim_core::furniture::{FurnitureAction, HomesteadState, spawn_furniture};
use sim_core::grid::{GridPos, Tile, TileMap};
use sim_core::gu_worms::{GuSpecies, GuWorm};
use sim_core::natal_alchemy::NatalAlchemyState;
use sim_core::persona_stats::PersonaStats;
use sim_core::sect::{ColonistAi, SectJob, SectRank};
use sim_core::sect_commander::{SectCommanderState, tick_sect_spies};
use sim_core::surfaces::{SurfaceKind, SurfaceMap, place_surface, resolve_ice_sheet_slide};
use sim_core::swimming::{apply_bathhouse_soak, tick_river_sweep_items};
use sim_core::tactical_realms::{handle_secret_realm_furniture, tick_rival_expedition_ai};
use sim_core::tianji_scrolls::TianjiState;
use sim_core::titles_epithets::EarnedTitles;
use sim_core::world_depth::{GuqinScore, WorldDepthState};
use sim_core::{CharacterSpec, Simulation};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn new_sim(seed: u64) -> Simulation {
    let cfg = sim_core::sim::WorldConfig {
        seed,
        character: Some(CharacterSpec {
            unbound_sandbox: true,
            ..Default::default()
        }),
        ..Default::default()
    };
    Simulation::new(content(), cfg).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn npc_wide_feng_shui_murder_room_and_hoa_bailiff_redirect() {
    let mut sim = new_sim(24001);
    sim.advance_until_input();
    let ppos = sim.player_pos().unwrap();
    let bpos = GridPos::new(ppos.x + 1, ppos.y);

    // Spawn an unpaid LandTaxCollector bailiff, ply him with wine, and redirect him!
    let bailiff = sim.spawn_creature("sect_disciple", bpos, false).unwrap();
    let bsid = sim.world().get::<StableId>(bailiff).unwrap().0;
    sim.world_mut().entity_mut(bailiff).insert(LandTaxCollector {
        faction: "azure_cloud_sect".to_string(),
        amount_copper: 60,
        paid: false,
        escalation_stage: 2,
    });
    // Without wine or baleful exposure, redirect fails cleanly.
    assert!(sim.redirect_bailiff_to_rival(bsid).is_err());

    // Intoxicate the bailiff and redirect to audit a rival sect!
    sim.world_mut().entity_mut(bailiff).insert(PersonaStats {
        intoxication: 60,
        ..Default::default()
    });
    let msg = sim.redirect_bailiff_to_rival(bsid).unwrap();
    assert!(msg.contains("EXEMPT"));
    assert!(sim.world().get::<LandTaxCollector>(bailiff).unwrap().paid);

    // Verify NPC Feng Shui exposure tracks non-player entities too.
    tick_feng_shui_exposure(sim.world_mut(), bailiff, false);
    assert!(sim.world().get::<FengShuiExposure>(bailiff).is_some());
}

#[test]
fn jealous_heavenly_flame_hijacks_screaming_nether_glazed_bun() {
    let mut sim = new_sim(24002);
    sim.advance_until_input();
    let player = sim.player().unwrap();
    sim.world_mut().get_mut::<Wallet>(player).unwrap().receive_copper_value(100);
    {
        let mut eco = sim.world_mut().resource_mut::<EcologyPhenomenaState>();
        eco.tamed_flames = vec![
            "Nine-Serpent Crimson Lotus Flame".to_string(),
            "Void-Devouring Nether Bone Fire".to_string(),
        ];
        eco.active_flame_idx = 0;
        eco.flame_jealousy = 20;
    }
    let sel = sim.select_active_flame(1).unwrap();
    assert!(sel.contains("jealousy"));
    assert!(sim.ecology().flame_jealousy >= 40);

    let cook = sim.cook_with_heavenly_flame().unwrap();
    assert!(cook.contains("HEARTH HIJACK"));
    assert_eq!(sim.ecology().hearth_hijacks, 1);

    // Find the Screaming Nether-Glazed Bun in player's pack and eat it.
    let bun_e = sim
        .world()
        .get::<Inventory>(player)
        .unwrap()
        .items
        .iter()
        .copied()
        .find(|&it| {
            sim.world()
                .get::<ItemInstance>(it)
                .is_some_and(|i| i.nether_glazed)
        })
        .expect("nether-glazed bun must exist in player inventory");
    let qi_before = sim.world().get::<Qi>(player).unwrap().current;
    sim_core::items::handle_used(sim.world_mut(), player, bun_e);
    let qi_after = sim.world().get::<Qi>(player).unwrap().current;
    assert!(qi_after > qi_before, "nether-glazed bun should boost Qi");
    let fire_cells = sim
        .world()
        .resource::<SurfaceMap>()
        .0
        .values()
        .filter(|c| c.kind == SurfaceKind::Fire)
        .count();
    assert!(fire_cells >= 1, "eating nether-glazed bun should belch Fire tiles");
}

#[test]
fn slapstick_sect_spy_sabotage_and_cozy_sect_defection() {
    let mut sim = new_sim(24003);
    sim.advance_until_input();
    sim.found_sect(None).unwrap();
    let ppos = sim.player_pos().unwrap();

    let spy = sim.spawn_creature("sect_disciple", ppos, false).unwrap();
    let spy_sid = sim.world().get::<StableId>(spy).unwrap().0;
    sim.world_mut().entity_mut(spy).insert(ColonistAi {
        job: SectJob::RefinePills,
        rank: SectRank::OuterDisciple,
        loyalty: 30,
    });
    sim.world_mut()
        .resource_mut::<SectCommanderState>()
        .undercover_spy_sids
        .insert(spy_sid);

    // Low stipend -> slapstick sabotage fires!
    tick_sect_spies(sim.world_mut(), 3);
    assert!(!sim.sect_commander().spy_sabotage_log.is_empty());
    assert!(sim.sect_commander().undercover_spy_sids.contains(&spy_sid));

    // Max stipend + mentor + high mood -> Cozy-Sect Defection!
    {
        let mut sc = sim.world_mut().resource_mut::<SectCommanderState>();
        sc.stipend_level = 2;
        sc.mentor_pairs.insert(spy_sid, 999);
        sc.disciple_moods.insert(spy_sid, 95);
    }
    tick_sect_spies(sim.world_mut(), 4);
    assert!(sim.sect_commander().converted_spy_sids.contains(&spy_sid));
    assert!(!sim.sect_commander().undercover_spy_sids.contains(&spy_sid));
    assert_eq!(sim.world().get::<ColonistAi>(spy).unwrap().loyalty, 95);
}

#[test]
fn bizarre_biaoju_cargo_manifests_palanquin_cask_and_clucking_roosters() {
    let mut sim = new_sim(24004);
    sim.advance_until_input();
    let ppos = sim.player_pos().unwrap();

    let make_escort = |cargo_kind: BiaojuCargoKind| ActiveBiaojuEscort {
        quest_id: 1,
        origin_xy: (10, 10),
        dest_site_id: 1,
        dest_name: "Test Post".to_string(),
        dest_xy: (15, 10),
        ambush_xy: (12, 10),
        star_rating: 3,
        cart_hp: 200,
        cart_max_hp: 200,
        in_skirmish: true,
        ambush_resolved: false,
        pristine_bonus: false,
        wave: 2,
        total_waves: 2,
        cart_sid: None,
        cargo_kind,
        cargo_event_triggered: false,
    };

    // 1. Unstable Pill Cask detonates fire.
    sim.world_mut().resource_mut::<BiaojuState>().active_escort = Some(make_escort(BiaojuCargoKind::UnstablePillCask));
    let m1 = trigger_biaoju_cargo_event(&mut sim).unwrap();
    assert!(m1.contains("Pill-Dreg Cask"));
    assert_eq!(sim.world().resource::<BiaojuState>().active_escort.as_ref().unwrap().cart_hp, 190);

    // 2. Demonic Bride Palanquin spawns the Escaping Demonic Bride.
    sim.world_mut().resource_mut::<BiaojuState>().active_escort = Some(make_escort(BiaojuCargoKind::DemonicBridePalanquin));
    let m2 = trigger_biaoju_cargo_event(&mut sim).unwrap();
    assert!(m2.contains("Demonic Bride"));
    assert!(sim.world().iter_entities().any(|er| {
        er.get::<DisplayName>().is_some_and(|d| d.0 == "Escaping Demonic Bride")
    }));

    // 3. Immortal Spirit-Roosters triggers clucking tax checkpoint!
    sim.world_mut().resource_mut::<BiaojuState>().active_escort = Some(make_escort(BiaojuCargoKind::ImmortalSpiritRoosters));
    let m3 = trigger_biaoju_cargo_event(&mut sim).unwrap();
    assert!(m3.contains("Spirit-Roosters"));
    let cp = sim.world().resource::<WorldDepthState>().pending_checkpoint.as_ref().unwrap();
    assert!(cp.reason.contains("clucking"));
    let _ = ppos;
}

#[test]
fn ice_sheet_curling_river_sweep_items_and_bathhouse_disguise_unmasking() {
    let mut sim = new_sim(24005);
    sim.advance_until_input();
    let player = sim.player().unwrap();
    let start = GridPos::new(5, 5);
    let mut map = TileMap::new(16, 16, Tile::Floor);
    map.set(GridPos::new(10, 10), Tile::SwiftRiver);
    map.set(GridPos::new(10, 11), Tile::SwiftRiver);
    sim.world_mut().insert_resource(map);
    sim.world_mut().get_mut::<GridPos>(player).unwrap().clone_from(&start);

    // IceSheet curling from (5,5) -> (6,5) slides over (7,5), (8,5) into MagmaPool at (9,5)!
    place_surface(sim.world_mut(), GridPos::new(6, 5), SurfaceKind::IceSheet, None);
    place_surface(sim.world_mut(), GridPos::new(7, 5), SurfaceKind::IceSheet, None);
    place_surface(sim.world_mut(), GridPos::new(8, 5), SurfaceKind::IceSheet, None);
    place_surface(sim.world_mut(), GridPos::new(9, 5), SurfaceKind::MagmaPool, None);
    sim.world_mut().get_mut::<GridPos>(player).unwrap().clone_from(&GridPos::new(6, 5));
    resolve_ice_sheet_slide(sim.world_mut(), player, start, GridPos::new(6, 5));
    assert_eq!(sim.player_pos().unwrap(), GridPos::new(9, 5));

    // SwiftRiver loot sweep moves dropped item from (10,10) -> (10,11).
    let dropped = sim.spawn_item("spirit_stone", GridPos::new(10, 10)).unwrap();
    tick_river_sweep_items(sim.world_mut());
    assert_eq!(*sim.world().get::<GridPos>(dropped).unwrap(), GridPos::new(10, 11));

    // Bathhouse soak melts active Tianji mask disguise!
    sim.world_mut().resource_mut::<TianjiState>().mask_active = true;
    apply_bathhouse_soak(sim.world_mut(), player);
    assert!(!sim.world().resource::<TianjiState>().mask_active);
}

#[test]
fn active_mijing_rival_expedition_ai_and_smash_node_griefing() {
    let mut sim = new_sim(24006);
    sim.advance_until_input();
    let ppos = sim.player_pos().unwrap();
    let npos = GridPos::new(ppos.x + 1, ppos.y);

    let node = spawn_furniture(sim.world_mut(), "vault_array_node", Some("bronze"), npos, None, false, None).unwrap();
    let rival = sim.spawn_creature("sect_disciple", GridPos::new(ppos.x + 2, ppos.y), false).unwrap();
    sim.world_mut().entity_mut(rival).insert(RivalExpeditionMember {
        sect_name: "Taiyi Sword Clan".to_string(),
        is_leader: true,
    });
    let hp_before = sim.world().get::<Health>(rival).unwrap().current;

    // Griefing smash hits nearby rival!
    let player = sim.player().unwrap();
    let smsg = handle_secret_realm_furniture(&mut sim, player, node, npos, "vault_array_node", FurnitureAction::SmashArrayNode).unwrap();
    assert!(smsg.contains("Griefing masterclass"));
    let hp_after = sim.world().get::<Health>(rival).unwrap().current;
    assert!(hp_after < hp_before);

    // Rival AI decodes an adjacent vault_array_node.
    let node2 = spawn_furniture(sim.world_mut(), "vault_array_node", Some("bronze"), GridPos::new(ppos.x + 2, ppos.y + 1), None, false, None).unwrap();
    tick_rival_expedition_ai(sim.world_mut());
    assert!(sim.world().get_entity(node2).is_err(), "rival AI should decode adjacent vault_array_node");
}

#[test]
fn ghost_market_shadow_mortgage_heart_mirror_fail_and_mirage_sand_fraud() {
    let mut sim = new_sim(24007);
    sim.advance_until_input();
    let player = sim.player().unwrap();
    sim.world_mut().resource_mut::<EcologyPhenomenaState>().ghost_market_open = true;
    sim.world_mut().get_mut::<Wallet>(player).unwrap().receive_copper_value(100);

    let m_msg = sim.ghost_market_weird_barter("mortgage_shadow").unwrap();
    assert!(m_msg.contains("pawn your shadow"));
    assert!(sim.ecology().shadow_mortgaged_until_day > 0);

    // Touching Jasper Heart-Mirror with a pawned shadow triggers +20 heat!
    let ppos = sim.player_pos().unwrap();
    let mirror = spawn_furniture(sim.world_mut(), "jasper_heart_mirror", Some("spirit_jade"), ppos, None, false, None).unwrap();
    let hm_msg = sim_core::sect_trials::handle_trial_furniture(&mut sim, player, mirror, "jasper_heart_mirror", FurnitureAction::TouchHeartMirror).unwrap();
    assert!(hm_msg.contains("NO SHADOW"));

    // Mirage chalice dissolves into Mirage Sand Pile and triggers fraud warrant!
    let ch_msg = sim.ghost_market_weird_barter("mirage_chalice").unwrap();
    assert!(ch_msg.contains("Mirage-Forged"));
    sim.world_mut()
        .resource_mut::<EcologyPhenomenaState>()
        .mirage_sand_victims
        .push(("emerald_market".to_string(), "Mirage-Forged Jade Chalice".to_string(), 2));
    step_ecology_day(sim.world_mut(), 5);
    let dissolved = sim.world().iter_entities().any(|er| {
        er.get::<DisplayName>().is_some_and(|d| d.0 == "Mirage Sand Pile")
    });
    assert!(dissolved, "expired mirage chalice should dissolve into Mirage Sand Pile");
    let has_epi = sim
        .world()
        .get::<EarnedTitles>(player)
        .is_some_and(|t| t.true_epithets.iter().any(|e| e.id == "sand_mirage_swindler"));
    assert!(has_epi, "mirage fraud should award sand_mirage_swindler epithet");
}

#[test]
fn weaponized_hexagram_mirror_bounce_prophet_boar_guqin_heist_beast_roast_and_gu_pit() {
    let mut sim = new_sim(24008);
    sim.advance_until_input();
    let player = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();
    sim.world_mut().get_mut::<Wallet>(player).unwrap().receive_copper_value(300);

    // 1. Prophet Boar enlightenment when overreaching without mirror.
    let boar = sim.spawn_creature("wild_boar", GridPos::new(ppos.x + 2, ppos.y), false).unwrap();
    let h_msg = sim.ecology_action(PhenomenaAction::CastHexagramDivination(true)).unwrap();
    assert!(h_msg.contains("Hexagram Prophet Boar"));
    assert_eq!(sim.world().get::<DisplayName>(boar).unwrap().0, "Hexagram Prophet Boar");

    // 2. Beast translation works on nearby Prophet Boar.
    let t_msg = sim.translate_nearby_beast().unwrap();
    assert!(t_msg.contains("Prophet Boar"));

    // 3. Mirror Bounce when bronze_vanity_mirror is placed adjacent!
    let _mirror = spawn_furniture(sim.world_mut(), "bronze_vanity_mirror", Some("bronze"), GridPos::new(ppos.x - 1, ppos.y), None, false, None).unwrap();
    let b_msg = sim.ecology_action(PhenomenaAction::CastHexagramDivination(true)).unwrap();
    assert!(b_msg.contains("MIRROR BOUNCE"));

    // 4. Off-key Guqin sours buried wine jar.
    if let Some(mut hs) = sim.world_mut().get_resource_mut::<HomesteadState>() {
        hs.buried_wines.push(sim_core::furniture::BuriedWineJar {
            id: 1,
            label: "Peach Blossom Nectar".to_string(),
            buried_day: 1,
            dilation_bonus_days: 0,
        });
    }
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 20;
    let g_msg = sim.play_guqin_score(GuqinScore::AmbushFromTenSides).unwrap();
    assert!(g_msg.contains("vinegar"));

    // 5. Gu-Pit 3-round betting ring with Rank-2 Chainsaw Centipede.
    {
        let mut na = sim.world_mut().resource_mut::<NatalAlchemyState>();
        na.gu_roster.push(GuWorm {
            id: 99,
            species: GuSpecies::ChainsawCentipedeGu,
            rank: 2,
            hunger_days_left: 20,
            dormant: false,
            injured: false,
            in_aperture: true,
            is_vital: false,
        });
    }
    let pit_msg = sim.enter_gu_pit_match(30, false).unwrap();
    assert!(pit_msg.contains("Chainsaw") || pit_msg.contains("VICTORY") || pit_msg.contains("DEFEAT") || pit_msg.contains("CHAOS"));
}
