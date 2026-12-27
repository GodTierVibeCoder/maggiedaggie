//! V2.5 Full Integration Suite: Organ Alchemy & Corpse Puppeting, Hybrid Stronghold Captivity
//! & Prison Breaks, Restocking Shops / Sect Merit Exchange / Live Black-Market Auctions, and
//! Nemesis Follow-Ups (Counter-Element Adaptation, Blood-Brother Vengeance, Turned Betrayal).

use sim_core::components::*;
use sim_core::nemesis::{NemesisBoard, NemesisStatus, NemesisVerdict, Promotion, promote};
use sim_core::social::{Bond, SocialGraph};
use sim_core::world_sim::step_background_days;
use sim_core::{Action, AdvanceOutcome, ContentRegistry, GridPos, SaveGame, Simulation, TileMap, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn arena() -> TileMap {
    let mut rows = vec!["####################".to_string()];
    for _ in 0..14 {
        rows.push(format!("#{}#", ".".repeat(18)));
    }
    rows.push("####################".to_string());
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
    TileMap::from_ascii(&refs)
}

fn sandbox(seed: u64) -> Simulation {
    let mut sim = Simulation::with_map(content(), seed, "weeping_jade_caverns", arena()).unwrap();
    sim.enable_nemesis_system();
    sim
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

#[test]
fn organ_alchemy_chimera_root_puppets_and_stolen_qi_feuds() {
    let mut sim = sandbox(19);
    let player = sim.spawn_creature("wanderer", GridPos::new(3, 5), true).unwrap();
    // Ensure player starts with a real non-fire SpiritRoot so grafting a fire root forms a Chimera Root.
    {
        let world = sim.world_mut();
        // Unequip starter sword so unarmed Combat { damage: 100 } applies cleanly, and give a dual_root so fire forms a Chimera Root.
        if let Some(mut body) = world.get_mut::<Body>(player) {
            for p in &mut body.parts {
                if p.kind == "hand" {
                    p.equipped = None;
                }
            }
        }
        world.entity_mut(player).insert((
            SpiritRoot("dual_root".to_string()),
            Combat { damage: sim_core::content::IntRange { min: 250, max: 250 }, accuracy: 100, armor: 10 },
        ));
    }

    // Slay a named Core-Formation sect elder (leaving a persistent Corpse with SpiritRoot + GoldenCore).
    let elder = sim.spawn_creature("sect_elder", GridPos::new(4, 5), false).unwrap();
    let elder_sid = *sim.world().get::<StableId>(elder).unwrap();
    let elder_name = sim.entity_views().into_iter().find(|v| v.entity == elder).unwrap().name;
    let witness = sim.spawn_creature("sect_disciple", GridPos::new(8, 5), false).unwrap();
    let witness_sid = *sim.world().get::<StableId>(witness).unwrap();
    {
        let world = sim.world_mut();
        world.entity_mut(elder).remove::<NeutralAi>().insert((
            HostileAi,
            SpiritRoot("flame_heavenly_root".to_string()),
            Combat { damage: sim_core::content::IntRange { min: 1, max: 1 }, accuracy: 10, armor: 0 },
            Health { current: 1, max: 40 },
        ));
        world.entity_mut(elder).get_mut::<Cultivation>().unwrap().realm = "core_formation".to_string();
        world.entity_mut(elder).get_mut::<Cultivation>().unwrap().golden_core_grade = Some(2);
        world.entity_mut(player).get_mut::<Cultivation>().unwrap().realm = "core_formation".to_string();
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);

    // Disable random Nemesis LeftForDead disappearances for this pure organ-harvest test so the corpse stays put.
    sim.world_mut().resource_mut::<NemesisBoard>().enabled = false;
    sim.advance();
    sim.submit(Action::Attack(elder));
    sim.advance();

    assert!(sim.world().get::<Dead>(elder).is_some(), "elder is dead");
    assert!(sim.world().get::<Corpse>(elder).is_some(), "named cultivator leaves a persistent Corpse");
    assert!(sim.entity_views().iter().any(|v| v.entity == elder && v.dead));

    // Extract Spirit Root & Golden Core from the persistent corpse, and give talisman to refine Corpse Puppet.
    let organs = sim_core::organs::extractable_organs(sim.world(), elder);
    assert!(organs.contains(&OrganKind::SpiritRoot), "{organs:?}");
    assert!(organs.contains(&OrganKind::GoldenCore), "{organs:?}");

    let base_speed = sim_core::cultivation::root_percent(sim.world(), player);
    sim.harvest_organ(elder, OrganKind::SpiritRoot).unwrap();
    sim.harvest_organ(elder, OrganKind::GoldenCore).unwrap();

    // Find harvested root item in player bag & graft it -> Chimera Root!
    let root_item = sim
        .inventory(player)
        .unwrap()
        .carried
        .into_iter()
        .find(|i| i.name.contains("severed spirit root") || i.display_name.contains("severed spirit root"))
        .expect("harvested spirit root in inventory")
        .entity;
    assert!(
        sim.inventory(player).unwrap().carried.iter().any(|i| i.display_name.contains(&elder_name)),
        "organ provenance should display donor name"
    );
    sim.submit(Action::Use(root_item));
    sim.advance();

    let grafted = sim.world().get::<GraftedOrgans>(player).expect("grafted organs component");
    assert_eq!(grafted.chimera_root.as_deref(), Some("flame_heavenly_root"));
    assert!(
        sim_core::cultivation::root_percent(sim.world(), player) > base_speed,
        "chimera root boosts cultivation speed"
    );
    assert!(
        sim.profile(player).unwrap().badges.iter().any(|b| b == "Chimera Root"),
        "profile exposes Chimera Root badge"
    );

    // Refine the harvested corpse into a loyal Corpse Puppet and test Nemesis board reaction too.
    sim.enable_nemesis_system();
    let talisman = sim.spawn_item("corpse_refining_talisman", GridPos::new(1, 1)).unwrap();
    sim.world_mut().entity_mut(talisman).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(talisman);
    let puppet_msg = sim.refine_corpse_puppet(elder).unwrap();
    assert!(puppet_msg.contains("Corpse Puppet"), "{puppet_msg}");
    assert!(sim.world().get::<Dead>(elder).is_none());
    assert!(sim.world().get::<CorpsePuppet>(elder).is_some());
    assert!(sim.world().get::<Companion>(elder).is_some());
    assert!(
        sim.entity_views()
            .into_iter()
            .find(|v| v.entity == elder)
            .is_some_and(|v| v.sprite_tags.iter().any(|t| t == "withered_tint")),
        "corpse puppet gets undead palette tint"
    );

    // Advance 6 turns so stolen-qi sight detection fires against the same-sect witness!
    for _ in 0..8 {
        sim.submit(Action::Wait);
        sim.advance();
    }
    assert!(sim.world().get::<HostileAi>(witness).is_some(), "witness turned hostile upon sensing stolen qi / puppet");
    let rel = sim.world().resource::<SocialGraph>().get(witness_sid, *sim.world().get::<StableId>(player).unwrap()).unwrap();
    assert!(rel.bonds.contains(&Bond::Nemesis), "blood feud Nemesis bond forged: {rel:?}");
    let _ = elder_sid;
}

#[test]
fn hybrid_stronghold_prison_break_and_player_caging() {
    // Part 1: Rank >= 1 Nemesis officer capture places player inside a playable stronghold brig cell.
    let mut escaped = false;
    for seed in 1..30u64 {
        let mut sim = Simulation::new(content(), WorldConfig { seed, ..Default::default() }).unwrap();
        sim.advance_until_input();
        let player = sim.player().unwrap();
        let ppos = sim.player_pos().unwrap();
        let chief_pos = sim_core::grid::Direction::ALL
            .iter()
            .map(|d| ppos.step(*d))
            .find(|p| sim.tile_map().is_walkable(*p))
            .unwrap();
        let chief = sim.spawn_creature("bandit_chief", chief_pos, false).unwrap();
        {
            let world = sim.world_mut();
            world.entity_mut(chief).insert(PersonalityTraits(vec!["greedy".into(), "kind".into()]));
            world.get_mut::<Health>(player).unwrap().current = 1;
            world.get_mut::<Wallet>(player).unwrap().copper = 600;
        }
        promote(sim.world_mut(), chief, Promotion::Fled).unwrap();
        sim.world_mut().resource_mut::<NemesisBoard>().records.last_mut().unwrap().rank = 1;

        for _ in 0..40 {
            if sim.world().get::<MeridianSeal>(player).is_some() {
                break;
            }
            sim.submit(Action::Wait);
            let out = sim.advance();
            if out == AdvanceOutcome::PlayerDead {
                break;
            }
        }
        if sim.world().get::<MeridianSeal>(player).is_none() {
            continue;
        }
        escaped = true;
        // Player is in Black Wind Stronghold cell with PrisonDoor, PrisonWarden, MeridianSeal, and gear at chest_pos!
        assert_eq!(sim.biome().id, "black_wind_stronghold");
        let seal = sim.world().get::<MeridianSeal>(player).cloned().unwrap();
        assert_eq!(seal.layers, 3);
        assert_eq!(sim.world().get::<Qi>(player).unwrap().current, 0);
        let door_pos = {
            let w = sim.world_mut();
            w.query::<(&PrisonDoor, &GridPos)>().iter(w).next().map(|(_, p)| *p).expect("prison door exists")
        };
        assert!(!sim.items_at(seal.chest_pos).is_empty(), "confiscated gear rests at chest_pos");

        // Bumping the locked cell door does NOT allow walking through.
        let p_before = sim.player_pos().unwrap();
        if let Some(dir) = sim_core::grid::Direction::toward(p_before, door_pos)
            && p_before.step(dir) == door_pos
        {
            sim.submit(Action::Move(dir));
            sim.advance();
            assert_eq!(sim.player_pos().unwrap(), p_before);
        }

        // Meditating erodes all 3 sealing needle layers!
        for _ in 0..5 {
            if sim.world().get::<MeridianSeal>(player).is_none() {
                break;
            }
            sim.submit(Action::Meditate);
            sim.advance();
        }
        assert!(sim.world().get::<MeridianSeal>(player).is_none(), "meditation eroded the meridian seal");

        // Paying full ransom opens the cell and restores confiscated gear cleanly.
        let msg = sim.prison_action(PrisonAction::PayRansom).unwrap();
        assert!(msg.contains("ransom") || msg.contains("release"), "{msg}");
        assert!(sim.items_at(seal.chest_pos).is_empty(), "gear returned to pack");
        break;
    }
    assert!(escaped, "Rank >= 1 capture should trigger stronghold brig imprisonment");

    // Part 2: Player shackling & managing a beaten hostile Nemesis as CagedCaptive.
    let mut sim = sandbox(44);
    let player = sim.spawn_creature("wanderer", GridPos::new(4, 5), true).unwrap();
    let foe = sim.spawn_creature("jackal_bandit", GridPos::new(5, 5), false).unwrap();
    let chains = sim.spawn_item("meridian_sealing_chains", GridPos::new(1, 1)).unwrap();
    sim.world_mut().entity_mut(chains).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(chains);
    sim.world_mut().get_mut::<Health>(foe).unwrap().current = 2;
    let nid = promote(sim.world_mut(), foe, Promotion::Fled).unwrap();

    sim.shackle_captive(foe).unwrap();
    assert!(sim.world().get::<CagedCaptive>(foe).is_some());
    assert!(sim.world().get::<HostileAi>(foe).is_none());
    assert_eq!(sim.nemesis_board().get(nid).unwrap().status, NemesisStatus::Captured);

    sim.captive_action(foe, CaptiveAction::Interrogate).unwrap();
    let rec = sim.nemesis_board().get(nid).unwrap();
    assert_eq!(rec.revealed as usize, rec.traits.len(), "interrogation reveals all traits");

    let save_hash = sim.state_hash();
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), save_hash);

    let ransom_msg = sim.captive_action(foe, CaptiveAction::Ransom).unwrap();
    assert!(ransom_msg.contains("copper"), "{ransom_msg}");
    assert_eq!(sim.nemesis_board().get(nid).unwrap().status, NemesisStatus::Active);
}

#[test]
fn restocking_shops_sect_merit_exchange_and_live_black_market_auction() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 77, ..Default::default() }).unwrap();
    sim.advance_until_input();
    // Travel to Green Bamboo Market (site 1, market_town).
    sim.travel_to_site(1).unwrap();
    assert_eq!(sim.biome().id, "market_town");

    let broker_exists = sim.entity_views().iter().any(|v| v.kind.as_deref() == Some("shadow_broker") && !v.dead);
    assert!(broker_exists, "market town guarantees a Black-Market Broker");
    let merchant_copper = {
        let m = sim.entity_views().into_iter().find(|v| v.kind.as_deref() == Some("merchant")).unwrap().entity;
        sim.wallet(m).unwrap().total_copper_value()
    };
    assert!(merchant_copper >= 100, "market merchant purse fixed (>= 100c, got {merchant_copper})");

    // Pick up market ground coins & test clean ReplayLog determinism on auction commands (no raw world_mut cheats yet!).
    let market_coins = sim.player_pos().map(|pp| sim.items_at(pp)).unwrap_or_default();
    for item in market_coins {
        sim.submit(Action::PickUp(item.entity));
        sim.advance();
    }
    sim.found_sect(None).unwrap();
    sim.open_auction().unwrap();
    sim.auction_pass().unwrap();
    sim.auction_intimidate().unwrap();

    let clean_hash = sim.state_hash();
    let mut replayed = Simulation::replay(content(), sim.replay_log().unwrap()).unwrap();
    assert_eq!(replayed.state_hash(), clean_hash, "commerce + multi-round auction must replay identically");

    // Now test full restock, sect merit stones donation + exchange, organ consignment, and high-stakes bidding + robbery!
    step_background_days(sim.world_mut(), 4);
    assert!(!sim.world().resource::<sim_core::commerce::CommerceState>().last_restock_day.is_empty());

    let player = sim.player().unwrap();
    sim.world_mut().get_mut::<Wallet>(player).unwrap().copper = 2000;
    sim.world_mut().get_mut::<Wallet>(player).unwrap().low_stones = 10;
    sim.sect_merit_donate_stones(2).unwrap();
    assert!(sim.sect_merit() >= 10);
    sim.sect_merit_exchange(0).unwrap();

    let organ = sim.spawn_item("harvested_spirit_root", GridPos::new(1, 1)).unwrap();
    sim.world_mut().entity_mut(organ).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(organ);
    sim.auction_consign(organ).unwrap();
    let view1 = sim.auction_view().unwrap();
    assert!(view1.total_lots >= 3);
    sim.auction_bid(true).unwrap();
    sim.auction_pass().unwrap();

    let loaded_hash = sim.state_hash();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&sim.save().to_json()).unwrap()).unwrap();
    assert_eq!(loaded.biome().id, sim.biome().id);
    assert_eq!(loaded.state_hash(), loaded_hash, "save/load preserves commerce, auction, and merit");

    // Ensure pending robbery triggers when leaving Market Town onto an adjacent wilderness cell!
    sim.world_mut().resource_mut::<sim_core::commerce::CommerceState>().pending_robbery = Some(sim_core::commerce::PendingAuctionRobbery {
        site_biome: "market_town".into(),
        nemesis_id: None,
        target_item_name: "severed spirit root".into(),
    });
    sim.walk_overland(1, 0).unwrap();
    let log = log_text(&sim);
    assert!(log.contains("Hand over") || sim.entity_views().iter().any(|v| v.kind.as_deref() == Some("masked_cutthroat")), "{log}");
}

#[test]
fn nemesis_followups_adaptation_blood_brother_vengeance_and_betrayal() {
    let mut sim = sandbox(88);
    let player = sim.spawn_creature("wanderer", GridPos::new(3, 5), true).unwrap();
    let a = sim.spawn_creature("jackal_bandit", GridPos::new(4, 5), false).unwrap();
    let b = sim.spawn_creature("jackal_bandit", GridPos::new(15, 5), false).unwrap();
    {
        let world = sim.world_mut();
        world.entity_mut(player).insert((
            Cultivation {
                realm: "foundation_establishment".into(),
                stage: 0,
                progress: 0,
                method: Some("rustic_breathing".into()),
                breakthrough_aid: 0,
                heart_demon: 0,
                karma: 0,
                golden_core_grade: None,
                pill_repeats: Default::default(),
                last_spar_day: 0,
                last_train_day: 0,
            },
            Qi { current: 50, max: 50 },
            Techniques(vec!["crimson_palm".into()]),
        ));
    }

    let id_a = promote(sim.world_mut(), a, Promotion::Fled).unwrap();
    let id_b = promote(sim.world_mut(), b, Promotion::Fled).unwrap();
    {
        let mut board = sim.world_mut().resource_mut::<NemesisBoard>();
        board.get_mut(id_a).unwrap().blood_brother = Some(id_b);
        board.get_mut(id_b).unwrap().blood_brother = Some(id_a);
        board.get_mut(id_a).unwrap().cheated_death = 99;
    }

    // 1. Fire damage + fleeing adapts counter-element ("fire") -> future fire attacks suffer -50% resistance!
    {
        let mut track = std::collections::BTreeMap::new();
        track.insert("fire".to_string(), 18);
        sim.world_mut().entity_mut(a).insert(ElementalDamageTaken(track));
    }
    promote(sim.world_mut(), a, Promotion::Fled).unwrap();
    assert_eq!(sim.nemesis_board().get(id_a).unwrap().adapted_element.as_deref(), Some("fire"));

    // 2. Slaying Nemesis A immediately rouses blood-brother B for vengeance!
    sim.world_mut().get_mut::<Health>(a).unwrap().current = 1;
    sim.world_mut().get_mut::<Combat>(player).unwrap().accuracy = 100;
    sim.world_mut().get_mut::<Combat>(player).unwrap().damage = sim_core::content::IntRange { min: 40, max: 40 };
    sim.submit(Action::Attack(a));
    sim.advance();
    assert!(sim.nemesis_board().get(id_b).unwrap().epithet.contains("Avenger"), "{:?}", sim.nemesis_board().get(id_b));

    // 3. Turned follower Subjugate sets player faction, then heavy mistreatment triggers "the Oathbreaker" betrayal!
    let c = sim.spawn_creature("jackal_bandit", GridPos::new(5, 5), false).unwrap();
    sim_core::weiya::set_aura_stance(sim.world_mut(), player, sim_core::components::AuraStance::Restrained);
    let id_c = promote(sim.world_mut(), c, Promotion::Fled).unwrap();
    for _ in 0..10 {
        if sim.nemesis_board().get(id_c).unwrap().status == NemesisStatus::Turned {
            break;
        }
        sim.world_mut().get_mut::<Health>(c).unwrap().current = 1;
        let _ = sim.nemesis_verdict(c, NemesisVerdict::Subjugate);
        // Advance 1 tick/turn so event_rng advances if Subjugate was resisted.
        if sim.nemesis_board().get(id_c).unwrap().status != NemesisStatus::Turned {
            sim.submit(Action::Wait);
            sim.advance();
        }
    }
    assert_eq!(sim.nemesis_board().get(id_c).unwrap().status, NemesisStatus::Turned);
    assert_eq!(
        sim.world().get::<Faction>(c).unwrap().0,
        sim.world().get::<Faction>(player).unwrap().0,
        "Subjugate must update follower Faction"
    );

    // Mistreat follower via Insult & Threaten -> grudge spikes and triggers "the Oathbreaker" betrayal!
    let p_cur = *sim.world().get::<GridPos>(player).unwrap();
    *sim.world_mut().get_mut::<GridPos>(c).unwrap() = GridPos::new(p_cur.x + 1, p_cur.y);
    sim.submit(Action::Insult(c));
    sim.advance();
    let p_cur = *sim.world().get::<GridPos>(player).unwrap();
    *sim.world_mut().get_mut::<GridPos>(c).unwrap() = GridPos::new(p_cur.x + 1, p_cur.y);
    sim.submit(Action::Threaten(c));
    sim.advance();
    sim.submit(Action::Wait);
    sim.advance();
    let rec_c = sim.nemesis_board().get(id_c).unwrap();
    assert_eq!(rec_c.status, NemesisStatus::Active);
    assert_eq!(rec_c.epithet, "the Oathbreaker");
    assert!(sim.world().get::<HostileAi>(c).is_some());
    assert!(sim.world().get::<Companion>(c).is_none());
}

#[test]
fn captives_shackle_interrogate_ransom_mercy_and_replay_roundtrip() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 91, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let msg = sim.dev_sandbox_action("demo_captives_cells", "").unwrap();
    assert!(msg.contains("captive_sid="), "unexpected msg: {msg}");

    let player = sim.player().unwrap();
    let (cap_e, cap_sid) = sim
        .world()
        .iter_entities()
        .find(|er| er.contains::<sim_core::components::CagedCaptive>())
        .map(|er| (er.id(), er.get::<sim_core::components::StableId>().unwrap().0))
        .unwrap();
    let wk_sid = sim
        .world()
        .iter_entities()
        .find(|er| {
            er.contains::<HostileAi>()
                && er
                    .get::<sim_core::components::DisplayName>()
                    .is_some_and(|n| n.0 == "Iron-Blade Scout")
        })
        .map(|er| er.get::<sim_core::components::StableId>().unwrap().0)
        .unwrap();

    // 1. Shackle weakened scout.
    sim.shackle_captive_by_sid(wk_sid).unwrap();
    let wk_e = sim.entity_by_id(sim_core::components::StableId(wk_sid)).unwrap();
    assert!(sim.world().get::<sim_core::components::CagedCaptive>(wk_e).is_some());

    // 2. Interrogate boosts indoctrination odds.
    let pct_before = sim_core::captivity::estimate_indoctrinate_chance(sim.world(), player, cap_e, 0);
    sim.captive_action_by_sid(cap_sid, sim_core::components::CaptiveAction::Interrogate).unwrap();
    let pct_after = sim_core::captivity::estimate_indoctrinate_chance(sim.world(), player, cap_e, 1);
    assert!(pct_after >= pct_before);

    // 3. Release in mercy restores NeutralAi & grants +5 Karma.
    let karma_before = sim.world().get::<Cultivation>(player).unwrap().karma;
    let rel_msg = sim.captive_action_by_sid(cap_sid, sim_core::components::CaptiveAction::ReleaseMercy).unwrap();
    assert!(rel_msg.contains("mercy"), "{rel_msg}");
    assert!(sim.world().get::<sim_core::components::CagedCaptive>(cap_e).is_none());
    assert!(sim.world().get::<NeutralAi>(cap_e).is_some());
    assert_eq!(sim.world().get::<Cultivation>(player).unwrap().karma, karma_before + 5);

    // 4. Ransom pays exact estimated copper.
    let ransom_est = sim_core::captivity::estimate_ransom_copper(sim.world(), wk_e);
    let copper_before = sim.world().get::<Wallet>(player).unwrap().total_copper_value();
    sim.captive_action_by_sid(wk_sid, sim_core::components::CaptiveAction::Ransom).unwrap();
    let copper_after = sim.world().get::<Wallet>(player).unwrap().total_copper_value();
    assert_eq!(copper_after - copper_before, ransom_est);

    // 5. Save/load parity.
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());
}

#[test]
fn forbidden_organs_harvest_graft_thrall_veil_and_save_roundtrip() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 92, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let msg = sim.dev_sandbox_action("demo_forbidden_organs", "").unwrap();
    assert!(msg.contains("corpse_sid="), "unexpected msg: {msg}");

    let parse_sid = |key: &str| -> u64 {
        let marker = format!("{key}=");
        let rest = msg.split(&marker).nth(1).expect("missing sid marker");
        rest.split_whitespace().next().unwrap().parse::<u64>().unwrap()
    };
    let corpse_sid = parse_sid("corpse_sid");
    let core_item_sid = parse_sid("core_item_sid");
    let player = sim.player().unwrap();

    // 1. Aura veil detects the nearby Azure Cloud Patrol Elder watching Elder Lei Zhen's stolen qi.
    let veil = sim_core::organs::aura_veil_snapshot(sim.world(), player);
    assert!(
        veil.watchers
            .iter()
            .any(|w| w.name.contains("Azure Cloud Patrol Elder") && w.donor_name == "Elder Lei Zhen"),
        "expected Azure Cloud watcher for Elder Lei Zhen, got: {:?}",
        veil.watchers
    );

    // 2. Harvest Spirit Root from the adjacent Fallen Core Disciple corpse.
    let corpse_e = sim.entity_by_id(sim_core::components::StableId(corpse_sid)).unwrap();
    assert!(sim_core::organs::extractable_organs(sim.world(), corpse_e).contains(&OrganKind::SpiritRoot));
    let inv_before = sim.world().get::<Inventory>(player).unwrap().items.len();
    let hmsg = sim.harvest_organ_by_sid(corpse_sid, OrganKind::SpiritRoot).unwrap();
    assert!(hmsg.contains("Spirit Root"), "unexpected harvest msg: {hmsg}");
    assert_eq!(sim.world().get::<Inventory>(player).unwrap().items.len(), inv_before + 1);
    assert!(!sim_core::organs::extractable_organs(sim.world(), corpse_e).contains(&OrganKind::SpiritRoot));

    // 3. Graft the carried Golden Core specimen and verify item consumption + provenance record.
    let grafted_before = sim.world().get::<GraftedOrgans>(player).unwrap().records.len();
    let gmsg = sim.graft_carried_organ_by_sid(core_item_sid).unwrap();
    assert!(gmsg.contains("Golden Core"), "unexpected graft msg: {gmsg}");
    assert_eq!(sim.world().get::<GraftedOrgans>(player).unwrap().records.len(), grafted_before + 1);
    assert!(sim.entity_by_id(sim_core::components::StableId(core_item_sid)).is_none());

    // 4. Raise the corpse into a living CorpsePuppet companion using a talisman.
    let talismans_before = sim
        .world()
        .get::<Inventory>(player)
        .unwrap()
        .items
        .iter()
        .filter(|&&e| sim.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "corpse_refining_talisman"))
        .count();
    let rmsg = sim.refine_corpse_puppet_by_sid(corpse_sid).unwrap();
    assert!(rmsg.contains("Corpse Puppet"), "unexpected refine msg: {rmsg}");
    assert!(sim.world().get::<Dead>(corpse_e).is_none());
    assert!(sim.world().get::<Corpse>(corpse_e).is_none());
    assert!(sim.world().get::<CorpsePuppet>(corpse_e).is_some());
    assert!(sim.world().get::<Companion>(corpse_e).is_some());
    let talismans_after = sim
        .world()
        .get::<Inventory>(player)
        .unwrap()
        .items
        .iter()
        .filter(|&&e| sim.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "corpse_refining_talisman"))
        .count();
    assert_eq!(talismans_after, talismans_before - 1);

    // 5. Save/load parity.
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(sim.state_hash(), loaded.state_hash());
}
