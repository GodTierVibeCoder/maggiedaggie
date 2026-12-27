use sim_core::commerce::{BidderId, CommerceState};
use sim_core::components::*;
use sim_core::content::ContentRegistry;
use sim_core::furniture::FurnitureAction;
use sim_core::grid::{Direction, GridPos, Tile};
use sim_core::persona_stats::ply_npc_with_wine;
use sim_core::poi_directory::ArrivalUiTrigger;
use sim_core::save::SaveGame;
use sim_core::surfaces::{SurfaceKind, SurfaceMap};
use sim_core::world_sim::{SiteKind, WorldState};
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

fn travel_to_market(sim: &mut Simulation) -> u16 {
    let site_id = sim
        .world()
        .resource::<WorldState>()
        .sites
        .iter()
        .position(|s| s.kind == SiteKind::MarketTown)
        .expect("world should contain a MarketTown") as u16;
    sim.travel_to_site(site_id).unwrap();
    site_id
}

fn move_player_next_to(sim: &mut Simulation, target: GridPos) {
    let player = sim.player().unwrap();
    let spot = Direction::ALL
        .into_iter()
        .map(|d| target.step(d))
        .find(|p| sim.tile_map().in_bounds(*p) && sim.tile_map().is_walkable(*p))
        .unwrap_or(target);
    sim.world_mut().get_mut::<GridPos>(player).unwrap().clone_from(&spot);
}

#[test]
fn market_town_and_capital_generate_physical_auction_pavilion_with_curtain_and_broker() {
    let mut sim = new_sim(23001);
    sim.advance_until_input();
    travel_to_market(&mut sim);
    assert_eq!(sim.biome().id, "market_town");

    let curtain_pos = sim
        .world()
        .iter_entities()
        .find_map(|er| {
            er.get::<PlacedFurniture>()
                .is_some_and(|pf| pf.def_id == "auction_velvet_curtain")
                .then(|| er.get::<GridPos>().copied())
                .flatten()
        })
        .expect("MarketTown must contain a physical auction_velvet_curtain");

    let broker_pos = sim
        .world()
        .iter_entities()
        .find_map(|er| {
            (er.get::<Dead>().is_none()
                && er.get::<CreatureKind>().is_some_and(|k| k.0 == "shadow_broker"))
            .then(|| er.get::<GridPos>().copied())
            .flatten()
        })
        .expect("MarketTown must spawn a living shadow_broker");
    assert!(
        broker_pos.chebyshev(curtain_pos) <= 4 || sim.in_auction_hub(),
        "broker should spawn near the Auction Pavilion curtain"
    );

    let cap_id = sim
        .world()
        .resource::<WorldState>()
        .sites
        .iter()
        .position(|s| s.kind == SiteKind::ImperialCapital)
        .expect("world should contain an ImperialCapital") as u16;
    sim.travel_to_site(cap_id).unwrap();
    assert_eq!(sim.biome().id, "jade_imperial_capital");
    let cap_has_curtain = sim.world().iter_entities().any(|er| {
        er.get::<PlacedFurniture>()
            .is_some_and(|pf| pf.def_id == "auction_velvet_curtain")
    });
    assert!(cap_has_curtain, "Imperial Capital must contain a physical auction_velvet_curtain");
}

#[test]
fn enter_and_exit_auction_hall_preserves_outer_town_state_and_companions() {
    let mut sim = new_sim(23002);
    sim.advance_until_input();
    travel_to_market(&mut sim);

    let player = sim.player().unwrap();
    let p_sid = sim.world().get::<StableId>(player).unwrap().0;
    let outside_pos = sim.player_pos().unwrap();
    let outside_zone = sim.zone_name().to_string();
    let outside_furn_count = sim
        .world()
        .iter_entities()
        .filter(|er| er.get::<PlacedFurniture>().is_some())
        .count();

    // Add a live companion to ensure travellers enter and exit together.
    let comp_pos = Direction::ALL
        .into_iter()
        .map(|d| outside_pos.step(d))
        .find(|p| sim.tile_map().in_bounds(*p) && sim.tile_map().is_walkable(*p))
        .unwrap();
    let comp = sim.spawn_creature("wanderer", comp_pos, false).unwrap();
    let comp_sid = sim.world().get::<StableId>(comp).unwrap().0;
    sim.world_mut().entity_mut(comp).insert(Companion {
        leader: p_sid,
    });

    // Enter via curtain StableId.
    let (curtain_sid, curtain_pos) = sim
        .world()
        .iter_entities()
        .find_map(|er| {
            er.get::<PlacedFurniture>()
                .is_some_and(|pf| pf.def_id == "auction_velvet_curtain")
                .then(|| (er.get::<StableId>().unwrap().0, *er.get::<GridPos>().unwrap()))
        })
        .unwrap();
    move_player_next_to(&mut sim, curtain_pos);
    let return_spot = sim.player_pos().unwrap();

    let enter_msg = sim.furniture_action(curtain_sid, FurnitureAction::EnterAuctionHall).unwrap();
    assert!(enter_msg.contains("Grand Velvet Auction Hall"));
    assert!(sim.in_auction_hall());
    assert_eq!(sim.tile_map().width(), 30);
    assert_eq!(sim.tile_map().height(), 22);
    assert_eq!(sim.tile_map().get(GridPos::new(15, 19)), Tile::StairsUp);

    let guest_count = sim
        .world()
        .iter_entities()
        .filter(|er| er.get::<AuctionGuest>().is_some())
        .count();
    let expected_bidders = sim
        .world()
        .resource::<CommerceState>()
        .auction
        .as_ref()
        .unwrap()
        .bidders
        .len()
        .min(6);
    assert_eq!(guest_count, expected_bidders);
    assert!(guest_count >= 1);

    // Companion came inside.
    let comp_inside = sim
        .world()
        .iter_entities()
        .any(|er| er.get::<StableId>().is_some_and(|s| s.0 == comp_sid));
    assert!(comp_inside, "companion must travel into the Auction Hall");

    // Fixtures inside the hall are protected from theft/ticket packing.
    let podium_sid = sim
        .world()
        .iter_entities()
        .find_map(|er| {
            er.get::<PlacedFurniture>()
                .is_some_and(|pf| pf.def_id == "auction_gavel_podium")
                .then(|| er.get::<StableId>().unwrap().0)
        })
        .unwrap();
    move_player_next_to(&mut sim, GridPos::new(14, 4));
    assert!(sim.furniture_action(podium_sid, FurnitureAction::StealOrSmash).is_err());

    // Step back outside via exit curtain.
    let exit_msg = sim.furniture_action(0, FurnitureAction::ExitAuctionHall).unwrap();
    assert!(exit_msg.contains("market street"));
    assert!(!sim.in_auction_hall());
    assert_eq!(sim.zone_name(), outside_zone);
    assert_eq!(sim.player_pos().unwrap(), return_spot);
    let restored_furn_count = sim
        .world()
        .iter_entities()
        .filter(|er| er.get::<PlacedFurniture>().is_some())
        .count();
    assert_eq!(restored_furn_count, outside_furn_count);
    let comp_outside = sim
        .world()
        .iter_entities()
        .any(|er| er.get::<StableId>().is_some_and(|s| s.0 == comp_sid));
    assert!(comp_outside, "companion must exit back to town with the player");
}

#[test]
fn auction_podium_triggers_open_auction_ui_and_live_pedestal_updates() {
    let mut sim = new_sim(23003);
    sim.advance_until_input();
    travel_to_market(&mut sim);
    sim.enter_auction_hall().unwrap();

    let player = sim.player().unwrap();
    sim.world_mut().get_mut::<Wallet>(player).unwrap().receive_copper_value(5000);

    let (podium_sid, podium_pos) = sim
        .world()
        .iter_entities()
        .find_map(|er| {
            er.get::<PlacedFurniture>()
                .is_some_and(|pf| pf.def_id == "auction_gavel_podium")
                .then(|| (er.get::<StableId>().unwrap().0, *er.get::<GridPos>().unwrap()))
        })
        .unwrap();
    move_player_next_to(&mut sim, podium_pos);
    let _ = sim.furniture_action(podium_sid, FurnitureAction::OpenAuctionPodium).unwrap();
    let trig = sim.drain_arrival_ui_trigger();
    assert!(matches!(trig, Some(ArrivalUiTrigger::OpenAuction(_))));

    let before_ped = sim
        .world()
        .iter_entities()
        .find_map(|er| {
            er.get::<PlacedFurniture>()
                .is_some_and(|pf| pf.def_id == "auction_lot_pedestal")
                .then(|| er.get::<DisplayName>().unwrap().0.clone())
        })
        .unwrap();
    assert!(before_ped.contains("Lot 1/"));

    sim.auction_bid(true).unwrap();
    let after_ped = sim
        .world()
        .iter_entities()
        .find_map(|er| {
            er.get::<PlacedFurniture>()
                .is_some_and(|pf| pf.def_id == "auction_lot_pedestal")
                .then(|| er.get::<DisplayName>().unwrap().0.clone())
        })
        .unwrap();
    assert_ne!(before_ped, after_ped, "pedestal label should reflect updated bid");
}

#[test]
fn weiya_and_gross_out_stench_fold_physical_seated_guests_and_spawn_mist() {
    let mut sim = new_sim(23004);
    sim.advance_until_input();
    travel_to_market(&mut sim);
    sim.enter_auction_hall().unwrap();

    let player = sim.player().unwrap();
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
        c.realm = "core_formation".to_string();
        c.stage = 3;
        c.karma = -50;
    }
    if let Some(mut ps) = sim.world_mut().get_mut::<sim_core::persona_stats::PersonaStats>(player) {
        ps.hygiene = 5;
        ps.beauty = -60;
    }

    // Ensure at least one low-aggression background bidder exists.
    if let Some(session) = sim.world_mut().resource_mut::<CommerceState>().auction.as_mut()
        && let Some(first) = session.bidders.first_mut()
    {
        first.aggression = 1;
        first.folded = false;
    }

    let before_folded_guests = sim
        .world()
        .iter_entities()
        .filter(|er| {
            er.get::<AuctionGuest>().is_some()
                && er.get::<DisplayName>().is_some_and(|d| d.0.ends_with("(Folded)"))
        })
        .count();

    let _ = sim.auction_unmask_stench().unwrap();
    let mist_count = sim
        .world()
        .resource::<SurfaceMap>()
        .0
        .values()
        .filter(|c| c.kind == SurfaceKind::PoisonMist)
        .count();
    assert!(mist_count >= 1, "gross-out stench inside the hall should spread PoisonMist");

    let after_folded_guests = sim
        .world()
        .iter_entities()
        .filter(|er| {
            er.get::<AuctionGuest>().is_some()
                && er.get::<DisplayName>().is_some_and(|d| d.0.ends_with("(Folded)"))
        })
        .count();
    assert!(after_folded_guests >= before_folded_guests);

    // Also verify Weiya runs cleanly without panic and marks any newly folded guests.
    let _ = sim.auction_intimidate().unwrap();
    let any_folded_in_ledger = sim
        .world()
        .resource::<CommerceState>()
        .auction
        .as_ref()
        .unwrap()
        .bidders
        .iter()
        .any(|b| b.folded);
    assert!(any_folded_in_ledger);
}

#[test]
fn ply_spirit_wine_and_pickpocket_on_seated_auction_guest_affects_live_auction() {
    let mut sim = new_sim(23005);
    sim.advance_until_input();
    travel_to_market(&mut sim);
    sim.enter_auction_hall().unwrap();

    let player = sim.player().unwrap();
    let (guest_e, guest_bid, guest_pos) = sim
        .world()
        .iter_entities()
        .find_map(|er| {
            let g = er.get::<AuctionGuest>()?;
            Some((er.id(), g.bidder_id, *er.get::<GridPos>()?))
        })
        .expect("hall must have a seated AuctionGuest");
    move_player_next_to(&mut sim, guest_pos);

    let init_agg = sim
        .world()
        .resource::<CommerceState>()
        .auction
        .as_ref()
        .unwrap()
        .bidders
        .iter()
        .find(|b| b.id == guest_bid)
        .unwrap()
        .aggression;

    // Give player 2 bottles of aged_spirit_wine.
    for _ in 0..2 {
        let wine = sim.spawn_item("aged_spirit_wine", guest_pos).unwrap();
        sim.world_mut().entity_mut(wine).remove::<GridPos>();
        sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(wine);
    }

    let msg1 = ply_npc_with_wine(sim.world_mut(), player, guest_e).unwrap();
    assert!(msg1.contains("Tipsy"));
    let agg_after = sim
        .world()
        .resource::<CommerceState>()
        .auction
        .as_ref()
        .unwrap()
        .bidders
        .iter()
        .find(|b| b.id == guest_bid)
        .unwrap()
        .aggression;
    assert!(agg_after > init_agg);

    let msg2 = ply_npc_with_wine(sim.world_mut(), player, guest_e).unwrap();
    assert!(msg2.contains("FOLDED"));
    let folded_after = sim
        .world()
        .resource::<CommerceState>()
        .auction
        .as_ref()
        .unwrap()
        .bidders
        .iter()
        .find(|b| b.id == guest_bid)
        .unwrap()
        .folded;
    assert!(folded_after);

    // Direct pickpocket drain helper reduces bidder max_budget.
    let budget_before = sim
        .world()
        .resource::<CommerceState>()
        .auction
        .as_ref()
        .unwrap()
        .bidders
        .iter()
        .find(|b| b.id == guest_bid)
        .unwrap()
        .max_budget;
    let pp_note = sim_core::commerce::auction_hall::on_auction_guest_pickpocketed(
        sim.world_mut(),
        guest_e,
        100,
    );
    assert!(pp_note.contains("Auction:"));
    let budget_after = sim
        .world()
        .resource::<CommerceState>()
        .auction
        .as_ref()
        .unwrap()
        .bidders
        .iter()
        .find(|b| b.id == guest_bid)
        .unwrap()
        .max_budget;
    assert!(budget_after < budget_before);
}

#[test]
fn save_load_and_replay_determinism_inside_auction_hall() {
    let mut sim = new_sim(23006);
    sim.advance_until_input();
    travel_to_market(&mut sim);
    sim.enter_auction_hall().unwrap();

    let h_before = sim.state_hash();
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert!(loaded.in_auction_hall());
    assert_eq!(loaded.state_hash(), h_before);

    // Verify replay preserves entry into the hall identically.
    let mut replayed = Simulation::replay(content(), sim.replay_log().unwrap()).unwrap();
    assert!(replayed.in_auction_hall());
    assert_eq!(replayed.state_hash(), h_before);
}

#[test]
fn stalking_winner_from_inside_auction_hall_exits_hall_cleanly_before_ambush() {
    let mut sim = new_sim(23007);
    sim.advance_until_input();
    travel_to_market(&mut sim);
    sim.enter_auction_hall().unwrap();
    assert!(sim.in_auction_hall());

    // Push a synthetic won lot record by cloning the first live auction lot item.
    if let Some(session) = sim.world_mut().resource_mut::<CommerceState>().auction.as_mut() {
        let saved_item = session.lots[0].item.clone();
        session.won_by_npcs.push(sim_core::commerce::WonLotRecord {
            winner_id: BidderId::BackgroundNpc(999),
            winner_name: "Elder Song".to_string(),
            winner_faction: "emerald_market".to_string(),
            item: saved_item,
            price_paid: 150,
            stalked: false,
            counterfeit: false,
        });
    }

    let _ = sim.auction_stalk_winner(0).unwrap();
    assert!(!sim.in_auction_hall(), "stalking a winner must exit the Auction Hall first");
}
