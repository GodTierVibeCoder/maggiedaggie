//! Physical Grand Velvet Auction Hall interior (`30x22`), live seated rival bidders,
//! and real-time spatial sync between the auction ledger and the in-world floor.

use super::*;
use crate::fov::TileSet;
use crate::furniture::spawn_furniture;
use crate::grid::{Direction, Tile};
use crate::scene_popups::{ScenePopupQueue, VfxEvent};
use crate::sim::ZoneName;
use crate::surfaces::{SurfaceKind, SurfaceMap, place_surface};
use crate::systems::{PlayerVision, invalidate_all_viewsheds, push_log};

const HALL_WIDTH: i32 = 30;
const HALL_HEIGHT: i32 = 22;
const HALL_PLAYER_ENTRY: GridPos = GridPos::new(15, 11);
const HALL_EXIT_POS: GridPos = GridPos::new(15, 19);

/// Fixed VIP booth and audience seat coordinates inside the `30x22` Grand Velvet Auction Hall.
const GUEST_SEATS: [GridPos; 6] = [
    GridPos::new(4, 10),
    GridPos::new(25, 10),
    GridPos::new(11, 10),
    GridPos::new(18, 10),
    GridPos::new(4, 14),
    GridPos::new(25, 14),
];

/// Build the `30x22` Grand Velvet Auction Hall layout with raised Jade Dais,
/// red-carpet central aisle, West/East VIP booths, and south Exit Curtain (`StairsUp`).
pub(crate) fn build_auction_hall_map() -> TileMap {
    let mut map = TileMap::new(HALL_WIDTH, HALL_HEIGHT, Tile::Wall);
    for y in 1..(HALL_HEIGHT - 1) {
        for x in 1..(HALL_WIDTH - 1) {
            map.set(GridPos::new(x, y), Tile::WoodFloor);
        }
    }
    // Raised Northern Jade Auction Dais.
    for y in 2..7 {
        for x in 6..24 {
            map.set(GridPos::new(x, y), Tile::JadeFloor);
        }
    }
    // Central carpet aisle running from exit curtain to the dais steps.
    for y in 7..=19 {
        map.set(GridPos::new(14, y), Tile::PavedRoad);
        map.set(GridPos::new(15, y), Tile::PavedRoad);
    }
    // West & East VIP Velvet Boxes.
    for y in 9..17 {
        for x in 2..6 {
            map.set(GridPos::new(x, y), Tile::JadeFloor);
        }
        for x in 24..28 {
            map.set(GridPos::new(x, y), Tile::JadeFloor);
        }
    }
    map.set(HALL_EXIT_POS, Tile::StairsUp);
    map
}

fn hall_spawn_kind(reg: &ContentRegistry, bidder: &AuctionBidder, idx: usize) -> String {
    let preferred: &[&str] = match bidder.id {
        BidderId::Nemesis(_) => &["sect_elder", "merchant", "wanderer"],
        BidderId::BackgroundNpc(_) => match idx % 3 {
            0 => &["sect_elder", "merchant"],
            1 => &["merchant", "sect_disciple"],
            _ => &["sect_disciple", "wanderer", "merchant"],
        },
        BidderId::Player => &["wanderer"],
    };
    preferred
        .iter()
        .find(|k| reg.creatures.contains_key(**k))
        .copied()
        .unwrap_or("merchant")
        .to_string()
}

/// Apply Auction-Hall consequence when a player pours spirit wine for a seated rival bidder.
pub fn on_auction_guest_plied_wine(world: &mut World, npc: Entity) -> String {
    let Some(guest) = world.get::<AuctionGuest>(npc).copied() else {
        return String::new();
    };
    let next_drinks = guest.drinks_plied.saturating_add(1);
    if let Some(mut g) = world.get_mut::<AuctionGuest>(npc) {
        g.drinks_plied = next_drinks;
    }
    let Some(mut cs) = world.get_resource_mut::<CommerceState>() else {
        return String::new();
    };
    let Some(session) = cs.auction.as_mut() else {
        return String::new();
    };
    let Some(bidder) = session.bidders.iter_mut().find(|b| b.id == guest.bidder_id) else {
        return String::new();
    };
    if next_drinks == 1 {
        bidder.aggression = bidder.aggression.saturating_add(2);
        " [Auction: Tipsy, bids recklessly!]".to_string()
    } else {
        bidder.folded = true;
        let bname = bidder.name.clone();
        if let Some(mut dn) = world.get_mut::<DisplayName>(npc)
            && !dn.0.ends_with("(Folded)")
        {
            dn.0 = format!("{bname} (Folded)");
        }
        " [Auction: Too drunk to raise their bidding paddle, FOLDED!]".to_string()
    }
}

/// Apply Auction-Hall consequence when the player pickpockets a seated rival bidder.
pub fn on_auction_guest_pickpocketed(world: &mut World, npc: Entity, stolen_value_copper: u64) -> String {
    let Some(guest) = world.get::<AuctionGuest>(npc).copied() else {
        return String::new();
    };
    let loss = stolen_value_copper.max(40);
    let Some(mut cs) = world.get_resource_mut::<CommerceState>() else {
        return String::new();
    };
    let Some(session) = cs.auction.as_mut() else {
        return String::new();
    };
    let Some(bidder) = session.bidders.iter_mut().find(|b| b.id == guest.bidder_id) else {
        return String::new();
    };
    bidder.max_budget = bidder.max_budget.saturating_sub(loss);
    let rem = bidder.max_budget;
    if rem < 20 {
        bidder.folded = true;
        let bname = bidder.name.clone();
        if let Some(mut dn) = world.get_mut::<DisplayName>(npc)
            && !dn.0.ends_with("(Folded)")
        {
            dn.0 = format!("{bname} (Folded)");
        }
        format!(" [Auction: Purse ruined ({rem}c left), FOLDED!]")
    } else {
        format!(" [Auction: Budget drained -{loss}c -> {rem}c left!]")
    }
}

/// Handle death of a seated Auction Guest: mark them folded and alert Pavilion Enforcers.
pub fn on_auction_guest_death(world: &mut World, entity: Entity) {
    let Some(guest) = world.get::<AuctionGuest>(entity).copied() else {
        return;
    };
    if let Some(mut cs) = world.get_resource_mut::<CommerceState>()
        && let Some(session) = cs.auction.as_mut()
        && let Some(b) = session.bidders.iter_mut().find(|b| b.id == guest.bidder_id)
    {
        b.folded = true;
    }
    let in_hall = world
        .get_resource::<WorldState>()
        .is_some_and(|ws| ws.auction_hall_return.is_some());
    if !in_hall {
        return;
    }
    let enforcers: Vec<Entity> = world
        .iter_entities()
        .filter_map(|er| {
            let dn = er.get::<DisplayName>()?;
            (dn.0.contains("Pavilion Velvet Enforcer") && er.get::<Dead>().is_none()).then_some(er.id())
        })
        .collect();
    let mut turned = false;
    for e in enforcers {
        if let Ok(mut em) = world.get_entity_mut(e) {
            em.remove::<NeutralAi>();
            em.insert(HostileAi);
            turned = true;
        }
    }
    if turned {
        push_log(world, "Pavilion Enforcers draw steel over the auction-floor bloodshed!");
    }
}

impl Simulation {
    /// True while the player is physically standing inside the `30x22` Grand Velvet Auction Hall.
    pub fn in_auction_hall(&self) -> bool {
        self.world()
            .get_resource::<WorldState>()
            .is_some_and(|ws| ws.auction_hall_return.is_some())
    }

    /// Enter the physical `30x22` Grand Velvet Auction Hall from an auction hub.
    pub fn enter_auction_hall(&mut self) -> Result<String, String> {
        self.enter_auction_hall_inner(true)
    }

    pub(crate) fn enter_auction_hall_inner(&mut self, record: bool) -> Result<String, String> {
        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) before entering the Grand Velvet Auction Hall.".to_string());
        }
        if self.in_auction_hall() {
            return Err("You are already inside the Grand Velvet Auction Hall.".to_string());
        }
        if self.in_overworld_map() {
            return Err("Enter a market settlement before stepping into the Auction Hall.".to_string());
        }
        if self.world().resource::<WorldState>().basement_return.is_some() {
            return Err("Climb out of the cellar before entering the Auction Hall.".to_string());
        }
        if !self.in_auction_hub() {
            return Err("Visit Green Bamboo Market, Jade Imperial Capital, Black Wind Stronghold, or a Shadow Broker to enter the Auction Hall.".to_string());
        }

        // Seed or resume today's live AuctionSession while still anchored to the outer site.
        let _ = self.open_auction_inner(false)?;

        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let _outer_zone = self.world().resource::<ZoneName>().0.clone();

        let (travellers, surface_snap) = self.capture_and_despawn_non_travellers(player);
        let hall_map = build_auction_hall_map();
        let companions: Vec<Entity> = travellers
            .iter()
            .copied()
            .filter(|&e| e != player && self.world().get::<Companion>(e).is_some())
            .collect();
        let comp_spots = [
            GridPos::new(14, 11),
            GridPos::new(16, 11),
            GridPos::new(15, 12),
        ];

        {
            let w = self.world_mut();
            w.resource_mut::<WorldState>().auction_hall_return = Some((ppos, surface_snap));
            w.insert_resource(ZoneName("Grand Velvet Auction Hall".to_string()));
            w.insert_resource(hall_map.clone());
            w.insert_resource(SurfaceMap::default());
            w.resource_mut::<PlayerVision>().explored = TileSet::for_map(&hall_map);
            if let Some(mut gp) = w.get_mut::<GridPos>(player) {
                *gp = HALL_PLAYER_ENTRY;
            }
            for (idx, ce) in companions.into_iter().enumerate() {
                let spot = comp_spots[idx % comp_spots.len()];
                if let Some(mut gp) = w.get_mut::<GridPos>(ce) {
                    *gp = spot;
                }
            }
        }

        // Permanent hall architecture & fixtures.
        let fac = Some("emerald_market");
        if let Some(pe) = spawn_furniture(self.world_mut(), "auction_gavel_podium", Some("ironwood"), GridPos::new(14, 4), fac, false, None)
            && let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(pe)
        {
            dn.0 = "Jade-Gavel Auction Podium [ Open Bidding ]".to_string();
        }
        let _ = spawn_furniture(self.world_mut(), "auction_lot_pedestal", Some("spirit_jade"), GridPos::new(12, 4), fac, false, None);
        let _ = spawn_furniture(self.world_mut(), "relic_display_rack", Some("ironwood"), GridPos::new(18, 4), fac, false, None);
        for lp in [
            GridPos::new(7, 3),
            GridPos::new(22, 3),
            GridPos::new(13, 18),
            GridPos::new(17, 18),
        ] {
            let _ = spawn_furniture(self.world_mut(), "street_lantern", None, lp, fac, false, None);
        }
        for sp in [GridPos::new(6, 7), GridPos::new(23, 7)] {
            let _ = spawn_furniture(self.world_mut(), "stone_guardian_lion", Some("limestone"), sp, fac, false, None);
        }
        for bp in [GridPos::new(10, 2), GridPos::new(19, 2)] {
            let _ = spawn_furniture(self.world_mut(), "spirit_bonsai", None, bp, fac, false, None);
        }
        // VIP box dividers with wide open doors at y=10 and y=14.
        for y in [9, 11, 12, 13, 15, 16] {
            let _ = spawn_furniture(self.world_mut(), "folding_screen", Some("spirit_silk"), GridPos::new(6, y), fac, false, None);
            let _ = spawn_furniture(self.world_mut(), "folding_screen", Some("spirit_silk"), GridPos::new(23, y), fac, false, None);
        }
        // VIP & gallery tea tables.
        for tp in [
            GridPos::new(3, 11),
            GridPos::new(3, 15),
            GridPos::new(26, 11),
            GridPos::new(26, 15),
            GridPos::new(10, 11),
            GridPos::new(19, 11),
            GridPos::new(10, 14),
            GridPos::new(19, 14),
        ] {
            let _ = spawn_furniture(self.world_mut(), "tea_table", Some("bamboo"), tp, fac, false, None);
        }
        if let Some(ee) = spawn_furniture(self.world_mut(), "auction_exit_curtain", Some("spirit_silk"), HALL_EXIT_POS, fac, false, None)
            && let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(ee)
        {
            dn.0 = "Pavilion Exit Curtain (Return Outside)".to_string();
        }

        // Hall Staff: Masked Auctioneer & 2 Velvet Enforcers.
        if let Ok(auc_e) = self.spawn_creature("shadow_broker", GridPos::new(15, 3), false)
            && let Ok(mut em) = self.world_mut().get_entity_mut(auc_e)
        {
            em.remove::<HostileAi>();
            em.insert(NeutralAi);
            em.insert(DisplayName("Velvet-Mask Auctioneer".to_string()));
            em.insert(Faction("emerald_market".to_string()));
        }
        let enforcer_kind = if self.content().creatures.contains_key("six_doors_catcher") {
            "six_doors_catcher"
        } else {
            "sect_disciple"
        };
        for ep in [GridPos::new(11, 18), GridPos::new(18, 18)] {
            if let Ok(ee) = self.spawn_creature(enforcer_kind, ep, false)
                && let Ok(mut em) = self.world_mut().get_entity_mut(ee)
            {
                em.remove::<HostileAi>();
                em.insert(NeutralAi);
                em.insert(DisplayName("Pavilion Velvet Enforcer".to_string()));
                em.insert(Faction("emerald_market".to_string()));
            }
        }

        // Spawn physical seated rival bidders & Nemeses matching CommerceState.auction.bidders.
        self.spawn_seated_auction_bidders();

        crate::poi_directory::reset_floor_directory(self.world_mut());
        invalidate_all_viewsheds(self.world_mut());
        self.refresh_vision();
        self.sync_auction_hall_visuals(&[], None, None);
        let _ = crate::main_saga::trigger_companion_setpiece_banter(self.world_mut(), "auction_hall");

        if record {
            self.push_replay(ReplayCommand::FurnitureAct {
                target: 0,
                act: crate::furniture::FurnitureAction::EnterAuctionHall,
            });
        }
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_AUCTION_BID);
        let msg = "You part the crimson velvet curtain and step into the Grand Velvet Auction Hall! Rival bidders occupy the booths ahead; approach the Jade-Gavel Podium or mingle with guests.".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    fn spawn_seated_auction_bidders(&mut self) {
        let bidders: Vec<AuctionBidder> = self
            .world()
            .get_resource::<CommerceState>()
            .and_then(|cs| cs.auction.as_ref())
            .map(|s| s.bidders.clone())
            .unwrap_or_default();
        let reg = self.content().clone();
        for (idx, bidder) in bidders.into_iter().take(GUEST_SEATS.len()).enumerate() {
            let seat = GUEST_SEATS[idx];
            let kind = hall_spawn_kind(&reg, &bidder, idx);
            let Ok(ge) = self.spawn_creature(&kind, seat, false) else {
                continue;
            };
            let label_name = if bidder.folded {
                format!("{} (Folded)", bidder.name)
            } else {
                bidder.name.clone()
            };
            {
                let mut em = self.world_mut().entity_mut(ge);
                em.remove::<HostileAi>();
                em.insert(NeutralAi);
                em.insert(DisplayName(label_name));
                em.insert(Faction(bidder.faction.clone()));
                em.insert(AuctionGuest {
                    bidder_id: bidder.id,
                    drinks_plied: 0,
                });
                if let BidderId::Nemesis(nid) = bidder.id {
                    em.insert(NemesisMark(nid));
                }
            }
            if let Some(mut w) = self.world_mut().get_mut::<Wallet>(ge) {
                *w = Wallet::default();
                w.receive_copper_value(bidder.max_budget);
            } else {
                let mut w = Wallet::default();
                w.receive_copper_value(bidder.max_budget);
                self.world_mut().entity_mut(ge).insert(w);
            }
            // Seed 1-2 pocket items so Case Pockets / Pickpocketing guests feels worthwhile.
            for item_id in ["spirit_stone", "minor_healing_pill"] {
                if !self.content().items.contains_key(item_id) {
                    continue;
                }
                if let Ok(ie) = self.spawn_item(item_id, seat) {
                    self.world_mut().entity_mut(ie).remove::<GridPos>();
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(ge) {
                        inv.items.push(ie);
                    } else {
                        self.world_mut().entity_mut(ge).insert(Inventory { items: vec![ie], capacity: 40.0 });
                    }
                }
            }
        }
    }

    /// Step back through the Pavilion Exit Curtain to the exact outer settlement tile.
    pub fn exit_auction_hall(&mut self) -> Result<String, String> {
        self.exit_auction_hall_inner(true)
    }

    pub(crate) fn exit_auction_hall_inner(&mut self, record: bool) -> Result<String, String> {
        let Some((return_pos, surface_snap)) = self
            .world_mut()
            .get_resource_mut::<WorldState>()
            .and_then(|mut ws| ws.auction_hall_return.take())
        else {
            return Err("You are not inside an Auction Hall.".to_string());
        };
        let player = self.player().ok_or("No active protagonist.")?;
        let (travellers, _hall_snap) = self.capture_and_despawn_non_travellers(player);
        self.restore_site_snapshot(surface_snap, &travellers, return_pos);
        crate::poi_directory::reset_floor_directory(self.world_mut());
        invalidate_all_viewsheds(self.world_mut());
        self.refresh_vision();
        if record {
            self.push_replay(ReplayCommand::FurnitureAct {
                target: 0,
                act: crate::furniture::FurnitureAction::ExitAuctionHall,
            });
        }
        let msg = "You step back past the velvet curtain onto the market street.".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Keep the physical Grand Velvet Auction Hall synchronized with live auction state:
    /// updates the Lot Display Pedestal, marks dead/caged guests folded, plays VFX waves,
    /// and pulls newly folded rival bidders south toward the exit aisle.
    pub(crate) fn sync_auction_hall_visuals(
        &mut self,
        newly_folded: &[BidderId],
        raised_by: Option<(BidderId, u64)>,
        wave_kind: Option<&str>,
    ) {
        if !self.in_auction_hall() {
            return;
        }
        // 1. Update Current Lot Display Pedestal name & detect dead/caged guests.
        let dead_or_caged: Vec<BidderId> = self
            .world()
            .iter_entities()
            .filter_map(|er| {
                let g = er.get::<AuctionGuest>()?;
                if er.get::<Dead>().is_some() || er.get::<CagedCaptive>().is_some() {
                    Some(g.bidder_id)
                } else {
                    None
                }
            })
            .collect();
        let pedestal_label = {
            let mut cs = self.world_mut().resource_mut::<CommerceState>();
            if let Some(session) = cs.auction.as_mut() {
                for dead_bid in &dead_or_caged {
                    if let Some(b) = session.bidders.iter_mut().find(|b| b.id == *dead_bid) {
                        b.folded = true;
                    }
                }
                if session.finished || session.active_lot >= session.lots.len() {
                    "Lot Pedestal: Today's Gavel Has Fallen".to_string()
                } else {
                    let lot = &session.lots[session.active_lot];
                    format!(
                        "Lot {}/{}: {} ({}c)",
                        session.active_lot + 1,
                        session.lots.len(),
                        lot.title,
                        session.high_bid
                    )
                }
            } else {
                "Lot Pedestal: Awaiting Opening Gavel".to_string()
            }
        };
        let ped_ent = self.world().iter_entities().find_map(|er| {
            er.get::<PlacedFurniture>()
                .is_some_and(|pf| pf.def_id == "auction_lot_pedestal")
                .then_some(er.id())
        });
        if let Some(pe) = ped_ent
            && let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(pe)
        {
            dn.0 = pedestal_label;
        }

        // Collect guest entity metadata for floating text, stench mist, and folded stepping.
        let guests: Vec<(Entity, BidderId, GridPos, String)> = self
            .world()
            .iter_entities()
            .filter_map(|er| {
                if er.get::<Dead>().is_some() {
                    return None;
                }
                let g = er.get::<AuctionGuest>()?;
                let pos = er.get::<GridPos>().copied()?;
                let dn = er.get::<DisplayName>().map_or_else(String::new, |d| d.0.clone());
                Some((er.id(), g.bidder_id, pos, dn))
            })
            .collect();

        // 2. Floating bid callout when a seated rival raises.
        if let Some((bid, amt)) = raised_by
            && let Some((_, _, pos, _)) = guests.iter().find(|(_, id, _, _)| *id == bid)
            && let Some(mut q) = self.world_mut().get_resource_mut::<ScenePopupQueue>()
        {
            q.push_floating(*pos, format!("{amt}c!"), "gold");
        }

        // 3. Wave VFX (Weiya intimidation shockwave or Gross-Out stench mist).
        let ppos = self.player_pos().unwrap_or(HALL_PLAYER_ENTRY);
        if wave_kind == Some("weiya") {
            let cells: Vec<(i32, i32)> = (-2..=2)
                .flat_map(|dy| (-2..=2).map(move |dx| (ppos.x + dx, ppos.y + dy)))
                .collect();
            if let Some(mut q) = self.world_mut().get_resource_mut::<ScenePopupQueue>() {
                q.push_vfx(VfxEvent::CellBurst {
                    cx: ppos.x,
                    cy: ppos.y,
                    cells,
                    motif: "qi_burst".to_string(),
                    color_slot: 2,
                    shockwave: true,
                });
            }
        } else if wave_kind == Some("stench") {
            place_surface(self.world_mut(), ppos.step(Direction::N), SurfaceKind::PoisonMist, Some(4));
            for (_, _, gpos, _) in guests.iter().take(2) {
                place_surface(self.world_mut(), gpos.step(Direction::S), SurfaceKind::PoisonMist, Some(3));
            }
        }

        // 4. Visually label & pull newly folded guests toward the exit aisle.
        let mut occupied: BTreeSet<GridPos> = self
            .world()
            .iter_entities()
            .filter_map(|er| {
                (er.get::<Dead>().is_none() && er.get::<BlocksMovement>().is_some())
                    .then(|| er.get::<GridPos>().copied())
                    .flatten()
            })
            .collect();
        for (ge, bid, pos, name) in guests {
            if !newly_folded.contains(&bid) {
                continue;
            }
            if !name.ends_with("(Folded)")
                && let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(ge)
            {
                dn.0 = format!("{name} (Folded)");
            }
            if let Some(mut q) = self.world_mut().get_resource_mut::<ScenePopupQueue>() {
                let txt = if wave_kind == Some("stench") { "*Gags!* FOLDED!" } else { "FOLDED!" };
                q.push_floating(pos, txt, "warn");
            }
            let mut cur = pos;
            for _ in 0..2 {
                let next = GridPos::new(cur.x, (cur.y + 1).min(HALL_HEIGHT - 2));
                if self.tile_map().in_bounds(next)
                    && self.tile_map().is_walkable(next)
                    && !occupied.contains(&next)
                {
                    occupied.remove(&cur);
                    occupied.insert(next);
                    cur = next;
                } else {
                    break;
                }
            }
            if cur != pos
                && let Some(mut gp) = self.world_mut().get_mut::<GridPos>(ge)
            {
                *gp = cur;
            }
        }
    }
}
