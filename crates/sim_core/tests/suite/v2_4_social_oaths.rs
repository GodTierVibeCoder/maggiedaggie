//! V2.4 tests: 30+ traits & social masks, Yandere Obsession (dialogue bleed, active & cross-floor
//! stalking, keepsake theft, rival sabotage, Ride-or-Die & Sealing-Array climaxes), binding
//! Heart-Demon Oaths & literal-wording loopholes, and Personal Disciples + Spirit Tablets.

use sim_core::components::{
    Companion, Cultivation, Dead, Health, HostileAi, Inventory, NeutralAi, Persona,
    PersonalityTraits, Qi, SpiritTablet, StableId, Techniques,
};
use sim_core::knowledge::{KNOW_INNER_HEART, effective_knowledge, reveal_to_player};
use sim_core::oaths::{OathKind, OathLedger, ObsessionLedger, count_personal_disciples};
use sim_core::social::Bond;
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Direction, GridPos, SaveGame, Simulation, TileMap, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn room() -> TileMap {
    TileMap::from_ascii(&[
        "################",
        "#..............#",
        "#..............#",
        "#..............#",
        "#..............#",
        "#..............#",
        "#..............#",
        "################",
    ])
}

fn act(sim: &mut Simulation, action: Action) -> AdvanceOutcome {
    sim.submit(action);
    sim.advance()
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

#[test]
fn thirty_plus_traits_and_social_masks_hide_until_probed_or_unmasked() {
    let reg = content();
    assert!(reg.traits.len() >= 30, "expected >=30 traits, found {}", reg.traits.len());

    let mut sim = Simulation::with_map(reg, 601, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(3, 3), true).unwrap();
    let npc = sim.spawn_creature("villager", GridPos::new(4, 3), false).unwrap();
    sim.advance();

    sim.world_mut().get_mut::<PersonalityTraits>(npc).unwrap().0 =
        vec!["two_faced".to_string(), "obsessive".to_string()];

    // Chat reveals surface traits (KNOW_TRAITS), while high concealment keeps KNOW_INNER_HEART veiled!
    act(&mut sim, Action::Talk(npc));
    let bits_before = effective_knowledge(sim.world(), Some(player), npc);
    assert_eq!(bits_before & KNOW_INNER_HEART, 0, "high concealment hides inner heart");

    let masked_names: Vec<String> = sim.profile(npc).unwrap().traits.into_iter().map(|(n, _)| n).collect();
    assert!(masked_names.contains(&"Sociable".to_string()), "two_faced masks as Sociable: {masked_names:?}");
    assert!(masked_names.contains(&"Kind-hearted".to_string()), "obsessive masks as Kind-hearted: {masked_names:?}");

    // Piercing KNOW_INNER_HEART reveals the true traits with [Unmasked].
    reveal_to_player(sim.world_mut(), npc, KNOW_INNER_HEART);
    let true_names: Vec<String> = sim.profile(npc).unwrap().traits.into_iter().map(|(n, _)| n).collect();
    assert!(
        true_names.contains(&"Smiling Tiger [Unmasked]".to_string()),
        "expected unmasked two_faced: {true_names:?}"
    );
    assert!(
        true_names.contains(&"Devoted to Fault [Unmasked]".to_string()),
        "expected unmasked obsessive: {true_names:?}"
    );
}

#[test]
fn yandere_obsession_bleeds_dialogue_stalks_steals_keepsake_sabotages_rival_and_resolves() {
    // 1. Test active-map & cross-floor stalking, keepsake theft, dialogue bleed & Ride-or-Die on real world.
    let mut sim = Simulation::new(content(), WorldConfig { seed: 42, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let player = sim.player().unwrap();
    let ppos = sim.entity_views().into_iter().find(|v| v.entity == player).unwrap().pos;

    let find_walkable = |sim: &mut Simulation, center: GridPos| -> GridPos {
        let views = sim.entity_views();
        Direction::ALL
            .into_iter()
            .map(|d| center.step(d))
            .find(|p| sim.tile_map().is_walkable(*p) && !views.iter().any(|v| v.pos == *p && v.is_creature))
            .unwrap()
    };
    let s_spot = find_walkable(&mut sim, ppos);
    let stalker = sim.spawn_creature("villager", s_spot, false).unwrap();
    {
        let mut p_p = *sim.world().get::<Persona>(player).unwrap();
        p_p.age = 22;
        *sim.world_mut().get_mut::<Persona>(player).unwrap() = p_p;
        *sim.world_mut().get_mut::<Persona>(stalker).unwrap() = Persona {
            sex: match p_p.sex {
                sim_core::components::Sex::Male => sim_core::components::Sex::Female,
                sim_core::components::Sex::Female => sim_core::components::Sex::Male,
            },
            age: 21,
        };
        sim.world_mut().get_mut::<PersonalityTraits>(stalker).unwrap().0 =
            vec!["obsessive".to_string(), "possessive".to_string()];
    }

    // Court & gift to push obsession >= 60.
    for _ in 0..3 {
        let gift = sim.spawn_item("lingzhi", s_spot).unwrap();
        sim.world_mut().entity_mut(gift).remove::<GridPos>();
        sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(gift);
        act(&mut sim, Action::Give(gift, stalker));
        act(&mut sim, Action::Court(stalker));
    }
    let obs = sim_core::oaths::obsession_toward(sim.world(), stalker, player).expect("obsession tracked");
    assert!(obs.obsession >= 55, "expected high obsession, got {}", obs.obsession);

    // Talking triggers yandere dialogue bleed!
    act(&mut sim, Action::Talk(stalker));
    let log = log_text(&sim);
    assert!(
        log.contains("step") || log.contains("shadow") || log.contains("belong") || log.contains("Only my gaze") || log.contains("lingered too close") || log.contains("watches over you") || log.contains("trinket"),
        "expected yandere dialogue bleed in log:\n{log}"
    );

    // Keepsake theft at tick multiple of 15 when holding a minor trinket/herb.
    let keepsake = sim.spawn_item("lingzhi", ppos).unwrap();
    act(&mut sim, Action::PickUp(keepsake));
    let mut took_keepsake = false;
    for _ in 0..20 {
        act(&mut sim, Action::Wait);
        let entry = sim_core::oaths::obsession_toward(sim.world(), stalker, player).unwrap();
        if !entry.stolen_keepsakes.is_empty() || entry.mask_slipped {
            took_keepsake = true;
            break;
        }
    }
    assert!(took_keepsake, "expected keepsake theft or caught attempt");

    // Cross-floor stalking when descending dungeon stairs.
    if let Some(stairs) = sim.tile_map().find(sim_core::Tile::StairsDown) {
        *sim.world_mut().get_mut::<GridPos>(player).unwrap() = stairs;
        act(&mut sim, Action::Descend);
        let stalker_id = *sim.world().get::<StableId>(stalker).unwrap();
        assert!(sim.entity_by_id(stalker_id).is_some(), "high obsession stalker follows down stairs!");
    }

    // 2. Rival sabotage + EmbraceDevotion + RebukeObsession SealingCage climax on controlled room map.
    let mut rsim = Simulation::with_map(content(), 602, "weeping_jade_caverns", room()).unwrap();
    let p2 = rsim.spawn_creature("wanderer", GridPos::new(4, 3), true).unwrap();
    let yan = rsim.spawn_creature("villager", GridPos::new(3, 3), false).unwrap();
    let rival = rsim.spawn_creature("villager", GridPos::new(5, 3), false).unwrap();
    rsim.advance();
    for e in [p2, yan, rival] {
        rsim.world_mut().get_mut::<Persona>(e).unwrap().age = 22;
    }
    rsim.world_mut().get_mut::<Persona>(p2).unwrap().sex = sim_core::components::Sex::Male;
    rsim.world_mut().get_mut::<Persona>(yan).unwrap().sex = sim_core::components::Sex::Female;
    rsim.world_mut().get_mut::<Persona>(rival).unwrap().sex = sim_core::components::Sex::Female;
    rsim.world_mut().get_mut::<PersonalityTraits>(yan).unwrap().0 =
        vec!["obsessive".to_string(), "possessive".to_string()];

    // Raise obsession to 60 then court rival right in front of yan -> triggers shadow sabotage!
    let pid = rsim.world().get::<StableId>(p2).unwrap().0;
    let yid = rsim.world().get::<StableId>(yan).unwrap().0;
    rsim.world_mut().resource_mut::<ObsessionLedger>().0.insert(
        yid,
        sim_core::oaths::ObsessionEntry {
            holder: yid,
            target: pid,
            obsession: 65,
            concealment: 40,
            mask_slipped: false,
            stolen_keepsakes: Vec::new(),
            last_event_day: 0,
            resolution: None,
        },
    );
    let rival_hp_before = rsim.world().get::<Health>(rival).unwrap().current;
    act(&mut rsim, Action::Court(rival));
    assert!(
        rsim.world().get::<Health>(rival).unwrap().current < rival_hp_before,
        "jealous yandere should strike rival!"
    );

    // Rebuke high obsession (>=80) as weak mortal -> triggers Secluded-Formation SealingCage climax!
    act(&mut rsim, Action::RebukeObsession(yan));
    assert_eq!(
        sim_core::oaths::obsession_toward(rsim.world(), yan, p2).unwrap().resolution,
        Some(sim_core::oaths::ObsessionResolution::SecludedFury)
    );
    assert!(rsim.world().get::<HostileAi>(yan).is_some());

    // Trying to step out of the 2-tile SealingCage radius is blocked for 3 layers!
    *rsim.world_mut().get_mut::<GridPos>(p2).unwrap() = GridPos::new(6, 3);
    let east = Direction::toward(GridPos::new(6, 3), GridPos::new(7, 3)).unwrap();
    act(&mut rsim, Action::Move(east));
    assert_eq!(*rsim.world().get::<GridPos>(p2).unwrap(), GridPos::new(6, 3), "sealing cage must block escape");
    assert!(log_text(&rsim).contains("Crimson barrier threads"));

    // Test Ride-or-Die resolution & Fervor damage buff on a clean pair.
    let mut rsim2 = Simulation::with_map(content(), 603, "weeping_jade_caverns", room()).unwrap();
    let p3 = rsim2.spawn_creature("wanderer", GridPos::new(4, 3), true).unwrap();
    let dev = rsim2.spawn_creature("villager", GridPos::new(3, 3), false).unwrap();
    rsim2.advance();
    let p3_id = rsim2.world().get::<StableId>(p3).unwrap().0;
    let d_id = rsim2.world().get::<StableId>(dev).unwrap().0;
    rsim2.world_mut().resource_mut::<ObsessionLedger>().0.insert(
        d_id,
        sim_core::oaths::ObsessionEntry {
            holder: d_id,
            target: p3_id,
            obsession: 75,
            concealment: 20,
            mask_slipped: true,
            stolen_keepsakes: Vec::new(),
            last_event_day: 0,
            resolution: None,
        },
    );
    act(&mut rsim2, Action::EmbraceDevotion(dev));
    assert!(sim_core::oaths::is_ride_or_die_for(rsim2.world(), dev, p3));
    assert!(rsim2.world().get::<Companion>(dev).is_some());
}

#[test]
fn heart_demon_oaths_enforce_backlash_and_respect_literal_wording_loopholes() {
    let mut sim = Simulation::with_map(content(), 604, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(4, 3), true).unwrap();
    let merchant = sim.spawn_creature("herbalist", GridPos::new(3, 3), false).unwrap();
    let foe = sim.spawn_creature("sect_disciple", GridPos::new(5, 3), false).unwrap();
    sim.advance();

    // Give merchant an item and test BloodTradePact -> 100% par buy & sell pricing!
    let pill = sim.spawn_item("minor_healing_pill", GridPos::new(3, 3)).unwrap();
    sim.world_mut().entity_mut(pill).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(merchant).unwrap().items.push(pill);
    let buy_before = sim_core::interact::buy_price_copper(sim.world(), player, merchant, pill).unwrap();
    let sell_before = sim_core::interact::sell_price_copper(sim.world(), player, merchant, pill).unwrap();
    assert!(buy_before > sell_before, "normal merchant markup should separate buy and sell");
    act(&mut sim, Action::SwearOath(merchant, OathKind::BloodTradePact));
    let buy_pact = sim_core::interact::buy_price_copper(sim.world(), player, merchant, pill).unwrap();
    let sell_pact = sim_core::interact::sell_price_copper(sim.world(), player, merchant, pill).unwrap();
    assert_eq!(buy_pact, sell_pact, "Blood Trade Pact enforces mutual 100% par value");

    // Weaken a hostile foe and parley NonAggression ceasefire -> converts hostile to neutral.
    sim.world_mut().entity_mut(foe).remove::<NeutralAi>().insert(HostileAi);
    sim.world_mut().get_mut::<Health>(foe).unwrap().current = 5;
    act(&mut sim, Action::SwearOath(foe, OathKind::NonAggression));
    assert!(sim.world().get::<HostileAi>(foe).is_none());
    assert!(sim.world().get::<NeutralAi>(foe).is_some());
    let pid = sim.world().get::<StableId>(player).unwrap().0;
    let fid = sim.world().get::<StableId>(foe).unwrap().0;
    assert!(sim.world().resource::<OathLedger>().has_non_aggression(pid, fid, 0));

    // LITERAL LOOPHOLE: Trigger Core Formation Heavenly Tribulation lightning right next to `foe`!
    {
        let mut c = sim.world_mut().get_mut::<Cultivation>(player).unwrap();
        c.realm = "foundation_establishment".into();
        c.stage = 3;
        c.progress = 10_000;
        c.method = Some("azure_cloud_sutra".into());
        c.breakthrough_aid = 100;
        c.heart_demon = 0;
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    sim.world_mut().get_mut::<Health>(player).unwrap().max = 400;
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 400;
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = sim.world().get::<Qi>(player).unwrap().max;
    sim.world_mut().get_mut::<Health>(foe).unwrap().max = 200;
    sim.world_mut().get_mut::<Health>(foe).unwrap().current = 200;

    act(&mut sim, Action::Breakthrough);
    for _ in 0..2 {
        act(&mut sim, Action::Wait);
        if sim.world().get::<Health>(foe).unwrap().current < 200 {
            break;
        }
    }
    assert!(
        sim.world().get::<Health>(foe).unwrap().current < 200,
        "foe must be hit by Trespasser Wrath lightning"
    );
    assert!(
        sim.world().resource::<OathLedger>().has_non_aggression(pid, fid, 0),
        "tribulation lightning is Heaven's hand, not swearer's, so oath remains unbroken"
    );
    assert_eq!(sim.world().get::<Cultivation>(player).unwrap().heart_demon, 0);

    // DIRECT BREACH: Striking by one's own hand triggers sky-thunder backlash & +45 heart demon!
    let foe_pos = *sim.world().get::<GridPos>(foe).unwrap();
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = GridPos::new(foe_pos.x - 1, foe_pos.y);
    let hp_pre_breach = sim.world().get::<Health>(player).unwrap().current;
    act(&mut sim, Action::Attack(foe));
    assert!(
        !sim.world().resource::<OathLedger>().has_non_aggression(pid, fid, 0),
        "direct attack breaks NonAggression oath"
    );
    assert!(sim.world().get::<Cultivation>(player).unwrap().heart_demon >= 45);
    assert!(sim.world().get::<Health>(player).unwrap().current < hp_pre_breach);
    assert!(log_text(&sim).contains("Heart-Demon Oath thunder"));
}

#[test]
fn personal_disciples_cap_at_three_impart_dao_and_ancestral_spirit_tablets_guard_and_counsel() {
    let mut sim = Simulation::with_map(content(), 605, "weeping_jade_caverns", room()).unwrap();
    let master = sim.spawn_creature("wanderer", GridPos::new(5, 3), true).unwrap();
    let d1 = sim.spawn_creature("villager", GridPos::new(4, 3), false).unwrap();
    let d2 = sim.spawn_creature("villager", GridPos::new(6, 3), false).unwrap();
    let d3 = sim.spawn_creature("villager", GridPos::new(5, 2), false).unwrap();
    let d4 = sim.spawn_creature("villager", GridPos::new(5, 4), false).unwrap();
    sim.advance();

    {
        let mut c = sim.world_mut().get_mut::<Cultivation>(master).unwrap();
        c.realm = "core_formation".into();
        c.method = Some("azure_cloud_sutra".into());
        c.heart_demon = 25;
    }
    sim.world_mut().get_mut::<Techniques>(master).unwrap().0 = vec!["iron_palm".into(), "sword_qi".into()];
    sim_core::cultivation::recompute_stats(sim.world_mut(), master);
    sim.world_mut().get_mut::<Qi>(master).unwrap().current = sim.world().get::<Qi>(master).unwrap().max;

    let mid = *sim.world().get::<StableId>(master).unwrap();
    for d in [d1, d2, d3, d4] {
        let did = *sim.world().get::<StableId>(d).unwrap();
        sim.remember(did, mid, "respects master", 45, false);
    }
    for d in [d1, d2, d3] {
        *sim.world_mut().get_mut::<GridPos>(d).unwrap() = GridPos::new(4, 3);
        act(&mut sim, Action::ProposeBond(d, Bond::Disciple));
    }
    assert_eq!(count_personal_disciples(sim.world(), master), 3);
    *sim.world_mut().get_mut::<GridPos>(d4).unwrap() = GridPos::new(4, 3);
    act(&mut sim, Action::ProposeBond(d4, Bond::Disciple));
    assert_eq!(count_personal_disciples(sim.world(), master), 3, "personal disciples capped at 3");
    assert!(log_text(&sim).contains("at most 3 inner disciples"));

    // Impart Dao to d1 at bottleneck triggers breakthrough & passes method + technique!
    *sim.world_mut().get_mut::<GridPos>(d1).unwrap() = GridPos::new(4, 3);
    {
        let mut dc = sim.world_mut().get_mut::<Cultivation>(d1).unwrap();
        dc.stage = 2;
        dc.progress = 80;
        dc.breakthrough_aid = 100;
    }
    act(&mut sim, Action::ImpartDao(d1));
    assert!(
        sim.world().get::<Cultivation>(d1).unwrap().method.as_deref() == Some("azure_cloud_sutra"),
        "master passes superior method to disciple"
    );
    assert!(
        sim.world().get::<Techniques>(d1).unwrap().0.iter().any(|t| t == "iron_palm" || t == "sword_qi"),
        "master passes technique to disciple"
    );
    assert_eq!(sim.world().get::<Cultivation>(d1).unwrap().realm, "body_tempering");

    // Enshrine Ancestral Spirit Tablet, burn Soul-Cleansing Incense -> counsel unmasks nearby two_faced NPC!
    let spy = sim.spawn_creature("villager", GridPos::new(7, 3), false).unwrap();
    sim.world_mut().get_mut::<PersonalityTraits>(spy).unwrap().0 = vec!["two_faced".to_string(), "kind".to_string()];
    let tab_item = sim.spawn_item("ancestral_spirit_tablet", GridPos::new(5, 3)).unwrap();
    let inc_item = sim.spawn_item("soul_cleansing_incense", GridPos::new(5, 3)).unwrap();
    act(&mut sim, Action::PickUp(tab_item));
    act(&mut sim, Action::PickUp(inc_item));
    act(&mut sim, Action::Use(tab_item));
    let tablet_e = sim.world_mut().query::<(sim_core::Entity, &SpiritTablet)>().iter(sim.world()).next().unwrap().0;

    let band = sim.spawn_creature("jackal_bandit", GridPos::new(6, 4), false).unwrap();
    let band_hp_before = sim.world().get::<Health>(band).unwrap().current;
    act(&mut sim, Action::OfferIncense(tablet_e));
    assert_ne!(
        effective_knowledge(sim.world(), Some(master), spy) & KNOW_INNER_HEART,
        0,
        "tablet incense counsel exposes veiled intent nearby"
    );
    for _ in 0..4 {
        if sim.world().get_entity(band).is_err() || sim.world().get::<Dead>(band).is_some() {
            break;
        }
        if sim.world().get::<Health>(band).unwrap().current < band_hp_before {
            break;
        }
        act(&mut sim, Action::Wait);
    }
    let hit_or_slain = sim.world().get_entity(band).is_err()
        || sim.world().get::<Dead>(band).is_some()
        || sim.world().get::<Health>(band).unwrap().current < band_hp_before;
    assert!(hit_or_slain, "Spirit Tablet remnant sword-qi should strike nearby hostile");

    // Save/load preserves OathLedger, ObsessionLedger, and SpiritTablet!
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), sim.state_hash());
}

#[test]
fn oaths_disciples_tablets_studio_actions_and_replay_roundtrip() {
    use sim_core::oaths::{OathClause, OathKind, clause_currently_binds};
    let mut sim = Simulation::with_map(content(), 901, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(5, 3), true).unwrap();
    let disc = sim.spawn_creature("villager", GridPos::new(4, 3), false).unwrap();
    let admirer = sim.spawn_creature("villager", GridPos::new(6, 3), false).unwrap();
    sim.advance();
    let player_sid = sim.world().get::<StableId>(player).unwrap().0;
    let disc_sid = sim.world().get::<StableId>(disc).unwrap().0;
    let adm_sid = sim.world().get::<StableId>(admirer).unwrap().0;

    // Grant Wit, Realm, Qi, offerings, technique, and tablet item.
    sim.world_mut().get_mut::<sim_core::persona_stats::PersonaStats>(player).unwrap().wit = 72;
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "qi_condensation".to_string();
    sim.world_mut().get_mut::<Qi>(player).unwrap().max = 40;
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 40;
    sim.world_mut().get_mut::<sim_core::components::Wallet>(player).unwrap().copper = 100;
    sim.world_mut().get_mut::<Cultivation>(disc).unwrap().realm = "body_tempering".to_string();
    sim.world_mut().get_mut::<Cultivation>(disc).unwrap().last_train_day = 0;
    {
        let mut graph = sim.world_mut().resource_mut::<sim_core::social::SocialGraph>();
        graph.names.insert(player_sid, "Protagonist".to_string());
        graph.names.insert(disc_sid, "Shen Xiao".to_string());
        graph.names.insert(adm_sid, "Su Wan'er".to_string());
        graph.bond(StableId(player_sid), StableId(disc_sid), Bond::Disciple);
    }

    // 1. Swear Oath-Lawyer loophole clause & verify live binding toggle (barefoot vs footwear).
    let sw_msg = sim
        .swear_oath_clause(disc_sid, OathKind::NonAggression, OathClause::WhileWearingFootwear)
        .unwrap();
    assert!(sw_msg.contains("While Wearing Footwear"), "unexpected msg: {sw_msg}");
    // Barefoot player does not bind on WhileWearingFootwear.
    assert!(!clause_currently_binds(sim.world(), player, OathClause::WhileWearingFootwear));
    assert!(clause_currently_binds(sim.world(), player, OathClause::Standard));

    // 2. Impart Dao to personal disciple.
    let imp_msg = sim.impart_dao_to_disciple(disc_sid).unwrap();
    assert!(imp_msg.contains("Imparted Dao"), "unexpected msg: {imp_msg}");
    assert_eq!(sim.world().get::<Cultivation>(disc).unwrap().breakthrough_aid, 20);

    // 3. Enshrine carried tablet and offer incense via studio APIs.
    let tab_it = sim.spawn_item("ancestral_spirit_tablet", GridPos::new(5, 3)).unwrap();
    sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(tab_it);
    let inc_it = sim.spawn_item("soul_cleansing_incense", GridPos::new(5, 3)).unwrap();
    sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(inc_it);
    let en_msg = sim.enshrine_carried_tablet().unwrap();
    assert!(en_msg.contains("Enshrined Ancestral Spirit Tablet"), "unexpected msg: {en_msg}");
    let tab_sid = sim
        .world_mut()
        .query::<(&StableId, &SpiritTablet)>()
        .iter(sim.world())
        .next()
        .unwrap()
        .0
        .0;
    let inc_msg = sim.offer_incense_to_tablet(tab_sid).unwrap();
    assert!(inc_msg.contains("Offered incense"), "unexpected msg: {inc_msg}");

    // 4. Resolve unveiled obsession.
    sim.world_mut().resource_mut::<ObsessionLedger>().0.insert(
        adm_sid,
        sim_core::oaths::ObsessionEntry {
            holder: adm_sid,
            target: player_sid,
            obsession: 60,
            concealment: 10,
            mask_slipped: true,
            stolen_keepsakes: vec!["Silk Ribbon".to_string()],
            last_event_day: 0,
            resolution: None,
        },
    );
    let obs_msg = sim.resolve_obsession_action(adm_sid, true).unwrap();
    assert!(obs_msg.contains("Ride-or-Die"), "unexpected msg: {obs_msg}");

    // 5. Save/load roundtrip preserves exact state hash.
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), sim.state_hash());
}
