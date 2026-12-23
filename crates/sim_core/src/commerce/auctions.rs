use super::*;

/// Identity of a participant in a black-market auction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BidderId {
    Player,
    BackgroundNpc(u64),
    Nemesis(u64),
}

/// One rival cultivator or nemesis bidding inside an [`AuctionSession`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuctionBidder {
    pub id: BidderId,
    pub name: String,
    pub faction: String,
    pub rank_note: String,
    pub max_budget: u64,
    pub aggression: i32,
    pub folded: bool,
}

/// A single lot on the black-market auction block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuctionLot {
    pub title: String,
    pub category_note: String,
    pub item: EntitySave,
    pub reserve_copper: u64,
    pub contraband: bool,
    pub consigned_by_player: bool,
}

/// A house lot claimed by an NPC or Nemesis buyer (eligible for post-auction stalking).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WonLotRecord {
    pub winner_id: BidderId,
    pub winner_name: String,
    pub winner_faction: String,
    pub item: EntitySave,
    pub price_paid: u64,
    pub stalked: bool,
}

/// Armed ambush waiting for the player to step out onto the road or dungeon stairs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingAuctionRobbery {
    pub site_biome: String,
    pub nemesis_id: Option<u64>,
    pub target_item_name: String,
}

/// Active or concluded multi-round black-market auction session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuctionSession {
    pub rng: RngState,
    pub session_day: u32,
    pub site_id: u16,
    pub lots: Vec<AuctionLot>,
    pub active_lot: usize,
    pub round: u8,
    pub high_bid: u64,
    pub high_bidder: Option<BidderId>,
    pub bidders: Vec<AuctionBidder>,
    pub won_by_npcs: Vec<WonLotRecord>,
    pub finished: bool,
}

/// Read-only UI projection of the current black-market auction for frontends.
#[derive(Debug, Clone, PartialEq)]
pub struct AuctionView {
    pub session_day: u32,
    pub lot_title: String,
    pub category_note: String,
    pub reserve_copper: u64,
    pub contraband: bool,
    pub consigned_by_player: bool,
    pub round: u8,
    pub high_bid: u64,
    pub high_bidder: Option<BidderId>,
    pub high_bidder_label: String,
    pub min_raise: u64,
    pub jump_bid: u64,
    pub active_lot: usize,
    pub total_lots: usize,
    pub finished: bool,
    pub player_copper: u64,
    pub consigned_count: usize,
    pub bidders: Vec<AuctionBidder>,
    pub won_by_npcs: Vec<WonLotRecord>,
    pub status_line: String,
}


// ---------------------------------------------------------------------------
// 5. Live Multi-Round Black-Market Auction
// ---------------------------------------------------------------------------

fn compute_lot_bids(high_bid: u64, has_bidder: bool, reserve_copper: u64) -> (u64, u64) {
    if !has_bidder {
        let min_raise = reserve_copper.max(10);
        let jump_bid = (min_raise * 140).div_ceil(100).max(min_raise + 15);
        (min_raise, jump_bid)
    } else {
        let min_raise = (high_bid * 115).div_ceil(100).max(high_bid + 5);
        let jump_bid = (high_bid * 140).div_ceil(100).max(high_bid + 15);
        (min_raise, jump_bid)
    }
}

fn bidder_label(session: &AuctionSession, id: Option<BidderId>) -> String {
    match id {
        None => "Opening Reserve".to_string(),
        Some(BidderId::Player) => "You".to_string(),
        Some(other) => session
            .bidders
            .iter()
            .find(|b| b.id == other)
            .map_or_else(|| "Unknown Bidder".to_string(), |b| b.name.clone()),
    }
}

fn make_lot_from_item(
    world: &mut World,
    item_id: &str,
    title: String,
    category_note: String,
    reserve_copper: u64,
    contraband: bool,
    organ: Option<OrganSpecimen>,
    quality_override: Option<&str>,
) -> Option<AuctionLot> {
    let item_e = spawn_standard_item(world, item_id)?;
    if let Some(mut inst) = world.get_mut::<ItemInstance>(item_e) {
        if let Some(org) = organ {
            inst.organ = Some(org);
        }
        if let Some(q) = quality_override {
            inst.quality = q.to_string();
            inst.sub_grade = 1;
        }
    }
    let sid = world.get::<StableId>(item_e).map_or(0, |s| s.0);
    let mut save = save_entity(world, sid, item_e);
    save.pos = None;
    world.despawn(item_e);
    Some(AuctionLot {
        title,
        category_note,
        item: save,
        reserve_copper,
        contraband,
        consigned_by_player: false,
    })
}

fn build_auction_lots(world: &mut World, rng: &mut SimRng) -> Vec<AuctionLot> {
    let mut lots = Vec::new();
    let pool = world.resource::<ContentRegistry>().name_pools.get("jianghu_person").cloned();
    let donor_name = |rng: &mut SimRng| -> String {
        pool.as_ref()
            .map_or_else(|| "Unfortunate Genius".to_string(), |p| names::generate(p, rng))
    };

    // Lot 1: Harvested Heavenly Spirit Root specimen.
    let heavenly_roots = [
        ("heavenly_root", "Heavenly Metal Root"),
        ("flame_heavenly_root", "Heavenly Fire Root"),
        ("azure_heavenly_root", "Heavenly Wood Root"),
    ];
    let (root_id, root_name) = heavenly_roots[rng.below(heavenly_roots.len() as u32) as usize];
    let org_root = OrganSpecimen {
        kind: OrganKind::SpiritRoot,
        payload: root_id.to_string(),
        grade: 4,
        donor_id: 990_000 + rng.below(10_000) as u64,
        donor_name: donor_name(rng),
        donor_faction: "azure_cloud_sect".to_string(),
    };
    let root_reserve = 140 + rng.range_inclusive(0, 45) as u64;
    if let Some(lot) = make_lot_from_item(
        world,
        "harvested_spirit_root",
        format!("Severed {root_name}"),
        "Contraband Organ".to_string(),
        root_reserve,
        true,
        Some(org_root),
        None,
    ) {
        lots.push(lot);
    }

    // Lot 2: Forbidden manual or Harvested Golden Core.
    if rng.chance(55) {
        let core_grade = rng.range_inclusive(1, 3) as u8;
        let org_core = OrganSpecimen {
            kind: OrganKind::GoldenCore,
            payload: format!("grade_{core_grade}"),
            grade: core_grade,
            donor_id: 990_000 + rng.below(10_000) as u64,
            donor_name: donor_name(rng),
            donor_faction: "jianghu".to_string(),
        };
        if let Some(lot) = make_lot_from_item(
            world,
            "harvested_golden_core",
            format!("Plundered Grade-{core_grade} Golden Core"),
            "Contraband Core".to_string(),
            220 + rng.range_inclusive(0, 60) as u64,
            true,
            Some(org_core),
            None,
        ) {
            lots.push(lot);
        }
    } else {
        let manual_id = if rng.chance(50) { "crimson_slaughter_manual" } else { "blood_furnace_manual" };
        let m_title = if manual_id == "crimson_slaughter_manual" {
            "Crimson-Lotus Slaughter Canon"
        } else {
            "Blood Furnace Art Manual"
        };
        if let Some(lot) = make_lot_from_item(
            world,
            manual_id,
            m_title.to_string(),
            "Forbidden Manual".to_string(),
            110 + rng.range_inclusive(0, 40) as u64,
            true,
            None,
            None,
        ) {
            lots.push(lot);
        }
    }

    // Lot 3: Contraband elixir or puppet talisman.
    let illicit = [
        ("forbidden_marrow_pill", "Forbidden Marrow-Tempering Pill", "Forbidden Pill", 160u64, true),
        ("corpse_refining_talisman", "Corpse-Refining Puppet Talisman", "Demonic Talisman", 90u64, true),
        ("crimson_core_elixir", "Crimson Nine-Turn Core Elixir", "Forbidden Elixir", 240u64, true),
    ];
    let (id3, t3, cat3, base3, contra3) = illicit[rng.below(illicit.len() as u32) as usize];
    if let Some(lot) = make_lot_from_item(
        world,
        id3,
        t3.to_string(),
        cat3.to_string(),
        base3 + rng.range_inclusive(0, 35) as u64,
        contra3,
        None,
        None,
    ) {
        lots.push(lot);
    }

    // Optional Lot 4: Spirit/Earth treasure or manual.
    if rng.chance(70) {
        let rare = [
            ("spirit_iron_jian", "Fine Spirit-Iron Jian", "Spirit Weapon", 140u64, false, Some("fine")),
            ("jade_storage_ring", "Azure Jade Spatial Ring", "Spatial Relic", 320u64, false, None),
            ("blood_furnace_manual", "Blood Furnace Art Manual", "Forbidden Manual", 95u64, true, None),
            ("heavy_iron_halberd", "Fine Spirit-Iron Halberd", "Spirit Polearm", 105u64, false, Some("fine")),
            ("frost_jade_jian", "Earth-Grade Frost-Jade Jian", "Earth Weapon", 420u64, false, Some("fine")),
            ("crimson_tiger_dao", "Crimson Tiger Saber", "Earth Weapon", 440u64, false, Some("fine")),
            ("imperial_dragon_spear", "Imperial Dragon Spear", "Earth Polearm", 460u64, false, Some("fine")),
            ("sword_heart_jade_ring", "Sword-Heart Jade Ring", "Earth Accessory", 380u64, false, None),
            ("starfall_heaven_jian", "Starfall Heaven Jian", "Heaven Weapon", 920u64, false, Some("exquisite")),
            ("dragon_scale_war_robe", "Dragon-Scale War Robe", "Heaven Armor", 980u64, false, Some("exquisite")),
            ("thunder_marrow_ring", "Thunder-Marrow Ring", "Heaven Accessory", 860u64, false, None),
            ("nine_heavens_immortal_jian", "Nine-Heavens Immortal Jian", "Immortal Relic", 2100u64, false, Some("masterwork")),
        ];
        let (id4, t4, cat4, base4, contra4, q4) = rare[rng.below(rare.len() as u32) as usize];
        if let Some(lot) = make_lot_from_item(
            world,
            id4,
            t4.to_string(),
            cat4.to_string(),
            base4 + rng.range_inclusive(0, 30) as u64,
            contra4,
            None,
            q4,
        ) {
            lots.push(lot);
        }
    }

    lots
}

fn build_auction_bidders(world: &World, rng: &mut SimRng) -> Vec<AuctionBidder> {
    let mut bidders = Vec::new();
    let reg = world.resource::<ContentRegistry>();
    let mortal_realms: Vec<&str> = reg
        .realm_ladder()
        .into_iter()
        .filter(|r| r.tier == Tier::Mortal)
        .map(|r| r.name.as_str())
        .collect();

    // Up to 2 active Nemeses first.
    let mut nemeses = world.resource::<NemesisBoard>().ranked();
    nemeses.retain(|r| r.is_active());
    nemeses.sort_by(|a, b| b.knows_player.cmp(&a.knows_player).then(b.grudge.cmp(&a.grudge)).then(a.id.cmp(&b.id)));
    for rec in nemeses.into_iter().take(2) {
        bidders.push(AuctionBidder {
            id: BidderId::Nemesis(rec.id),
            name: rec.title(),
            faction: rec.faction.clone(),
            rank_note: format!("Nemesis Lv {} (Grudge {})", rec.level, rec.grudge),
            max_budget: 230 + rec.rank as u64 * 120 + rec.level as u64 * 25 + rng.range_inclusive(25, 110) as u64,
            aggression: 5 + rec.rank as i32 + if rec.knows_player { 2 } else { 0 },
            folded: false,
        });
    }

    // Fill to 3-4 bidders from living WorldState.npcs.
    let target_total = rng.range_inclusive(3, 4) as usize;
    let mut living_npcs: Vec<_> = world
        .resource::<WorldState>()
        .npcs
        .iter()
        .filter(|n| n.alive)
        .cloned()
        .collect();
    living_npcs.sort_by_key(|n| n.id);
    while bidders.len() < target_total && !living_npcs.is_empty() {
        let idx = rng.below(living_npcs.len() as u32) as usize;
        let npc = living_npcs.remove(idx);
        let rname = mortal_realms.get(npc.realm_idx).copied().unwrap_or("Cultivator");
        let wealth_bonus = world
            .resource::<WorldState>()
            .factions
            .get(&npc.faction)
            .map_or(20, |f| f.wealth.max(0) as u64);
        bidders.push(AuctionBidder {
            id: BidderId::BackgroundNpc(npc.id),
            name: npc.name,
            faction: npc.faction,
            rank_note: format!("{rname} (Age {})", npc.age),
            max_budget: 170 + npc.realm_idx as u64 * 105 + wealth_bonus + rng.range_inclusive(20, 100) as u64,
            aggression: rng.range_inclusive(2, 8),
            folded: false,
        });
    }

    // Fallback synthetic rogue bidders if a hand-built sandbox has empty WorldState.npcs.
    let mut synth_idx = 0u64;
    let pool = reg.name_pools.get("jianghu_person");
    while bidders.len() < 3 {
        synth_idx += 1;
        let name = pool.map_or_else(|| format!("Masked Guest #{synth_idx}"), |p| names::generate(p, rng));
        bidders.push(AuctionBidder {
            id: BidderId::BackgroundNpc(900_000 + synth_idx),
            name,
            faction: "jianghu".to_string(),
            rank_note: "Veiled Rogue Cultivator".to_string(),
            max_budget: 220 + rng.range_inclusive(30, 160) as u64,
            aggression: rng.range_inclusive(3, 7),
            folded: false,
        });
    }

    bidders
}

/// Run one NPC/Nemesis counter-bidding step. Returns an optional log line describing any rival bid.
fn advance_auction_round(session: &mut AuctionSession, jump_shock: bool) -> Option<String> {
    if session.finished || session.active_lot >= session.lots.len() {
        return None;
    }
    let mut rng = SimRng::from_state(session.rng);
    let reserve = session.lots[session.active_lot].reserve_copper;

    if jump_shock {
        let cur_high = session.high_bid;
        for b in &mut session.bidders {
            if b.folded {
                continue;
            }
            if b.max_budget < cur_high
                || (b.aggression <= 4 && b.max_budget < (cur_high * 130) / 100)
                || (b.aggression <= 3 && rng.chance(55))
            {
                b.folded = true;
            }
        }
    }

    let (min_next, jump_next) = compute_lot_bids(session.high_bid, session.high_bidder.is_some(), reserve);

    let mut chosen_idx: Option<usize> = None;
    let mut best_score = -1i64;
    for (idx, b) in session.bidders.iter_mut().enumerate() {
        if b.folded || session.high_bidder == Some(b.id) {
            continue;
        }
        if b.max_budget < min_next {
            b.folded = true;
            continue;
        }
        let will_bid = if session.high_bidder.is_none() {
            true
        } else {
            let pct = (35 + b.aggression * 8).clamp(25, 95) as u32;
            rng.chance(pct)
        };
        if will_bid {
            let score = (b.max_budget as i64) + (b.aggression as i64 * 25) + rng.range_inclusive(0, 40) as i64;
            if score > best_score {
                best_score = score;
                chosen_idx = Some(idx);
            }
        }
    }

    let msg = if let Some(idx) = chosen_idx {
        let b = &session.bidders[idx];
        let bid = if b.aggression >= 7 && b.max_budget >= jump_next && rng.chance(25) {
            jump_next
        } else {
            min_next
        };
        let b_id = b.id;
        let b_name = b.name.clone();
        session.high_bid = bid;
        session.high_bidder = Some(b_id);
        for other in &mut session.bidders {
            if other.id != b_id && other.max_budget < bid {
                other.folded = true;
            }
        }
        Some(format!("{b_name} raises a jade plaque: {bid}c!"))
    } else {
        None
    };

    session.rng = rng.state();
    msg
}

impl Simulation {
    /// Whether the player is in a black-market hub (`market_town` / `black_wind_stronghold` surface)
    /// or standing adjacent (`<= 1`) to a living neutral `"shadow_broker"`.
    pub fn in_auction_hub(&mut self) -> bool {
        let biome_ok = matches!(self.world().resource::<ActiveBiome>().0.as_str(), "market_town" | "black_wind_stronghold")
            && self.current_floor() == 0;
        if biome_ok {
            return true;
        }
        let Some(ppos) = self.player_pos() else {
            return false;
        };
        let world = self.world_mut();
        let mut q = world.query_filtered::<(&GridPos, &CreatureKind), (Without<Dead>, Without<HostileAi>)>();
        q.iter(world).any(|(pos, k)| k.0 == "shadow_broker" && pos.chebyshev(ppos) <= 1)
    }

    /// UI projection of the active or concluded black-market auction, if any.
    pub fn auction_view(&mut self) -> Option<AuctionView> {
        let player_copper = player_entity(self.world_mut())
            .and_then(|p| self.world().get::<Wallet>(p).map(|w| w.total_copper_value()))
            .unwrap_or(0);
        let session = self.world().get_resource::<CommerceState>()?.auction.as_ref()?;
        let total_lots = session.lots.len();
        let consigned_count = session.lots.iter().filter(|l| l.consigned_by_player).count();
        if session.finished || session.active_lot >= total_lots {
            return Some(AuctionView {
                session_day: session.session_day,
                lot_title: "Auction Concluded".to_string(),
                category_note: String::new(),
                reserve_copper: 0,
                contraband: false,
                consigned_by_player: false,
                round: session.round,
                high_bid: 0,
                high_bidder: None,
                high_bidder_label: "Gavel Fallen".to_string(),
                min_raise: 0,
                jump_bid: 0,
                active_lot: total_lots,
                total_lots,
                finished: true,
                player_copper,
                consigned_count,
                bidders: session.bidders.clone(),
                won_by_npcs: session.won_by_npcs.clone(),
                status_line: format!(
                    "Today's auction is finished ({} NPC-won lot(s) eligible to track).",
                    session.won_by_npcs.iter().filter(|w| !w.stalked).count()
                ),
            });
        }

        let lot = &session.lots[session.active_lot];
        let (min_raise, jump_bid) = compute_lot_bids(session.high_bid, session.high_bidder.is_some(), lot.reserve_copper);
        let high_bidder_label = bidder_label(session, session.high_bidder);
        let active_rivals = session.bidders.iter().filter(|b| !b.folded).count();
        let status_line = match session.high_bidder {
            None => format!("Reserve {}c · {active_rivals} rival bidder(s) watching.", lot.reserve_copper),
            Some(BidderId::Player) => format!("You lead at {}c! Pass to settle or await challenges.", session.high_bid),
            Some(_) => format!("{high_bidder_label} leads at {}c · {active_rivals} rival(s) active.", session.high_bid),
        };
        Some(AuctionView {
            session_day: session.session_day,
            lot_title: lot.title.clone(),
            category_note: lot.category_note.clone(),
            reserve_copper: lot.reserve_copper,
            contraband: lot.contraband,
            consigned_by_player: lot.consigned_by_player,
            round: session.round,
            high_bid: session.high_bid,
            high_bidder: session.high_bidder,
            high_bidder_label,
            min_raise,
            jump_bid,
            active_lot: session.active_lot,
            total_lots,
            finished: false,
            player_copper,
            consigned_count,
            bidders: session.bidders.clone(),
            won_by_npcs: session.won_by_npcs.clone(),
            status_line,
        })
    }

    /// Open or resume today's multi-round black-market auction.
    pub fn open_auction(&mut self) -> Result<String, String> {
        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) before attending the black-market auction.".to_string());
        }
        if !self.in_auction_hub() {
            return Err("Visit Green Bamboo Market, Black Wind Stronghold, or a Black-Market Broker to open an auction.".to_string());
        }
        ensure_commerce_resource(self.world_mut());
        let cur_day = self.world().resource::<GameTime>().day() as u32;
        let site_id = self.world().resource::<WorldState>().current_site;

        if let Some(existing) = self.world().resource::<CommerceState>().auction.as_ref()
            && existing.session_day == cur_day
            && existing.site_id == site_id
        {
            let msg = if existing.finished {
                "Today's black-market gavel has fallen; inspect the buyers' ledger or consign an item.".to_string()
            } else {
                format!(
                    "You slip back behind the black curtain (Lot {}/{}: {}).",
                    existing.active_lot + 1,
                    existing.lots.len(),
                    existing.lots[existing.active_lot].title
                )
            };
            self.push_replay(ReplayCommand::OpenAuction);
            return Ok(msg);
        }

        let seed = self.seed();
        let mut rng = SimRng::derive(
            seed ^ (cur_day as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (site_id as u64 + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9),
            streams::COMMERCE,
        );
        let lots = build_auction_lots(self.world_mut(), &mut rng);
        let bidders = build_auction_bidders(self.world(), &mut rng);
        let first_reserve = lots.first().map_or(0, |l| l.reserve_copper);
        let first_title = lots.first().map_or_else(|| "None".to_string(), |l| l.title.clone());
        let lot_count = lots.len();
        let bidder_count = bidders.len();

        let session = AuctionSession {
            rng: rng.state(),
            session_day: cur_day,
            site_id,
            lots,
            active_lot: 0,
            round: 1,
            high_bid: first_reserve,
            high_bidder: None,
            bidders,
            won_by_npcs: Vec::new(),
            finished: lot_count == 0,
        };
        self.world_mut().resource_mut::<CommerceState>().auction = Some(session);
        self.push_replay(ReplayCommand::OpenAuction);
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_AUCTION_BID);
        let msg = format!(
            "A masked auctioneer parts the velvet curtain: {lot_count} rare lot(s), {bidder_count} rival guest(s). Lot 1: {first_title} (reserve {first_reserve}c)."
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Place a player bid (`min_raise` = +15%, or `jump` = +40% shock bid) and let rivals respond once.
    pub fn auction_bid(&mut self, jump: bool) -> Result<String, String> {
        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) to bid.".to_string());
        }
        let player = player_entity(self.world_mut()).ok_or("No embodied bidder.")?;
        let player_copper = self.world().get::<Wallet>(player).map_or(0, |w| w.total_copper_value());

        ensure_commerce_resource(self.world_mut());
        let bid_amount = {
            let cs = self.world().resource::<CommerceState>();
            let session = cs.auction.as_ref().ok_or("No active auction session.")?;
            if session.finished || session.active_lot >= session.lots.len() {
                return Err("Today's auction has already concluded.".to_string());
            }
            if session.high_bidder == Some(BidderId::Player) {
                return Err("You already hold the highest bid, Pass to close or let rivals act.".to_string());
            }
            let lot = &session.lots[session.active_lot];
            let (min_raise, jump_bid) = compute_lot_bids(session.high_bid, session.high_bidder.is_some(), lot.reserve_copper);
            if jump { jump_bid } else { min_raise }
        };

        if player_copper < bid_amount {
            return Err(format!("Need {bid_amount}c worth of coin or stones to bid (you carry {player_copper}c)."));
        }

        let response = {
            let mut cs = self.world_mut().resource_mut::<CommerceState>();
            let session = cs.auction.as_mut().expect("validated");
            session.high_bid = bid_amount;
            session.high_bidder = Some(BidderId::Player);
            session.round = session.round.saturating_add(1);
            advance_auction_round(session, jump)
        };

        self.push_replay(ReplayCommand::AuctionBid { jump });
        let mut msg = if jump {
            format!("You slam down a jump bid of {bid_amount}c!")
        } else {
            format!("You bid {bid_amount}c.")
        };
        if let Some(rival_line) = response {
            msg.push(' ');
            msg.push_str(&rival_line);
        } else {
            msg.push_str(" The hall falls quiet, Pass to claim the hammer.");
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Release cultivation aura to force weaker rival bidders to fold (-5 karma, +15 grudge on Nemeses).
    pub fn auction_intimidate(&mut self) -> Result<String, String> {
        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) first.".to_string());
        }
        let player = player_entity(self.world_mut()).ok_or("No embodied cultivator.")?;
        ensure_commerce_resource(self.world_mut());

        let (aura_power, nemesis_ids) = {
            let world = self.world();
            let cs = world.resource::<CommerceState>();
            let session = cs.auction.as_ref().ok_or("No active auction session.")?;
            if session.finished || session.active_lot >= session.lots.len() {
                return Err("Today's auction has already concluded.".to_string());
            }
            let order = realm_order_of(world, player) as i32;
            let soul_stage = world.get::<ThreePaths>(player).map_or(0, |p| p.soul_stage as i32);
            let demonic_bonus = world.get::<Cultivation>(player).map_or(0, |c| {
                let mut bonus = 0;
                if c.karma < 0 {
                    bonus += 1;
                }
                if c.heart_demon >= 20 {
                    bonus += 1;
                }
                if c.method.as_deref().is_some_and(|m| m.contains("blood") || m.contains("crimson")) {
                    bonus += 1;
                }
                bonus
            });
            let aura = order * 3 + soul_stage * 2 + demonic_bonus;
            let nids: Vec<u64> = session
                .bidders
                .iter()
                .filter_map(|b| match b.id {
                    BidderId::Nemesis(nid) => Some(nid),
                    _ => None,
                })
                .collect();
            (aura, nids)
        };

        crate::cultivation::add_heart_demon(self.world_mut(), player, 0, -5);
        for nid in &nemesis_ids {
            if let Some(rec) = self.world_mut().resource_mut::<NemesisBoard>().get_mut(*nid) {
                rec.grudge = (rec.grudge + 15).min(100);
                rec.knows_player = true;
            }
        }

        // Snapshot bidder resistance thresholds from WorldState / NemesisBoard before mutating CommerceState.
        let resistances: BTreeMap<BidderId, i32> = {
            let world = self.world();
            let session = world.resource::<CommerceState>().auction.as_ref().expect("validated");
            let ws = world.resource::<WorldState>();
            let nb = world.resource::<NemesisBoard>();
            session
                .bidders
                .iter()
                .map(|b| {
                    let res = match b.id {
                        BidderId::Player => i32::MAX,
                        BidderId::BackgroundNpc(id) => {
                            let r_idx = ws.npcs.iter().find(|n| n.id == id).map_or(1, |n| n.realm_idx) as i32;
                            r_idx * 3 + b.aggression / 2
                        }
                        BidderId::Nemesis(id) => {
                            let (rank, lvl) = nb.get(id).map_or((1, 5), |r| (r.rank as i32, r.level as i32));
                            rank * 3 + lvl / 5 + b.aggression / 2
                        }
                    };
                    (b.id, res)
                })
                .collect()
        };

        let mut folded_names = Vec::new();
        {
            let mut cs = self.world_mut().resource_mut::<CommerceState>();
            let session = cs.auction.as_mut().expect("validated");
            for b in &mut session.bidders {
                if !b.folded {
                    let res = resistances.get(&b.id).copied().unwrap_or(4);
                    if aura_power >= res {
                        b.folded = true;
                        folded_names.push(b.name.clone());
                    }
                }
            }
            session.round = session.round.saturating_add(1);
        }

        self.push_replay(ReplayCommand::AuctionIntimidate);
        let msg = if folded_names.is_empty() {
            "You unleash your cultivation pressure (-5 karma), but the hardened guests hold their seats!".to_string()
        } else {
            format!(
                "Your spiritual pressure sweeps the hall (-5 karma)! {} lower their plaques and fold.",
                folded_names.join(", ")
            )
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Pass on further bidding, letting active NPCs settle any contested lot, then resolve the hammer.
    pub fn auction_pass(&mut self) -> Result<String, String> {
        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) first.".to_string());
        }
        let player = player_entity(self.world_mut()).ok_or("No embodied participant.")?;
        ensure_commerce_resource(self.world_mut());

        // 1. Validate & let remaining NPC/Nemesis bidders finalize if player does not lead.
        let (lot, high_bid, high_bidder, runner_up, nemesis_rival) = {
            let mut cs = self.world_mut().resource_mut::<CommerceState>();
            let session = cs.auction.as_mut().ok_or("No active auction session.")?;
            if session.finished || session.active_lot >= session.lots.len() {
                return Err("Today's auction has already concluded.".to_string());
            }
            if session.high_bidder != Some(BidderId::Player) {
                for _ in 0..8 {
                    if advance_auction_round(session, false).is_none() {
                        break;
                    }
                }
            }
            let lot = session.lots[session.active_lot].clone();
            let high_bid = session.high_bid;
            let high_bidder = session.high_bidder;
            let runner_up = session
                .bidders
                .iter()
                .filter(|b| Some(b.id) != high_bidder)
                .max_by_key(|b| (!b.folded, b.max_budget, std::cmp::Reverse(b.id)))
                .cloned();
            let nemesis_rival = session.bidders.iter().find_map(|b| match b.id {
                BidderId::Nemesis(nid) if Some(b.id) != high_bidder => Some(nid),
                _ => None,
            });
            (lot, high_bid, high_bidder, runner_up, nemesis_rival)
        };

        // 2. Settle hammer on ECS World.
        let mut outcome_note: String;
        match high_bidder {
            Some(BidderId::Player) => {
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(high_bid));
                if paid {
                    let ids = spawn_entities(self.world_mut(), &[lot.item]);
                    let item_e = ids.values().copied().next();
                    let placed_in_bag = item_e.is_some_and(|e| give_item_to_inventory_or_ground(self.world_mut(), player, e));
                    let place_note = if placed_in_bag { "into your pack" } else { "at your feet" };

                    if lot.contraband || high_bid >= 150 {
                        let site_biome = self.world().resource::<ActiveBiome>().0.clone();
                        self.world_mut().resource_mut::<CommerceState>().pending_robbery = Some(PendingAuctionRobbery {
                            site_biome,
                            nemesis_id: nemesis_rival,
                            target_item_name: lot.title.clone(),
                        });
                    }
                    outcome_note = format!("Hammer falls! You win {} for {high_bid}c ({place_note}).", lot.title);
                } else {
                    add_reputation(self.world_mut(), "emerald_market", -20);
                    if lot.consigned_by_player {
                        let ids = spawn_entities(self.world_mut(), &[lot.item]);
                        if let Some(e) = ids.values().copied().next() {
                            give_item_to_inventory_or_ground(self.world_mut(), player, e);
                        }
                        outcome_note = format!(
                            "You default on {}! The Emerald Guild docks -20 reputation and returns your consigned lot.",
                            lot.title
                        );
                    } else if let Some(ru) = runner_up {
                        let ru_price = lot.reserve_copper.min(ru.max_budget).max(1);
                        let mut cs = self.world_mut().resource_mut::<CommerceState>();
                        if let Some(session) = cs.auction.as_mut() {
                            if let Some(b) = session.bidders.iter_mut().find(|b| b.id == ru.id) {
                                b.max_budget = b.max_budget.saturating_sub(ru_price);
                            }
                            session.won_by_npcs.push(WonLotRecord {
                                winner_id: ru.id,
                                winner_name: ru.name.clone(),
                                winner_faction: ru.faction.clone(),
                                item: lot.item,
                                price_paid: ru_price,
                                stalked: false,
                            });
                        }
                        outcome_note = format!(
                            "You cannot cover {high_bid}c! Broker imposes -20 Emerald Guild rep and sells {} to {} for {ru_price}c.",
                            lot.title, ru.name
                        );
                    } else {
                        outcome_note = format!(
                            "You cannot cover {high_bid}c! The broker voids the sale and imposes -20 Emerald Guild reputation."
                        );
                    }
                }
            }
            Some(winner_id) => {
                let (w_name, w_fac) = {
                    let mut cs = self.world_mut().resource_mut::<CommerceState>();
                    let session = cs.auction.as_mut().expect("validated");
                    if let Some(b) = session.bidders.iter_mut().find(|b| b.id == winner_id) {
                        b.max_budget = b.max_budget.saturating_sub(high_bid);
                        (b.name.clone(), b.faction.clone())
                    } else {
                        ("Unknown Buyer".to_string(), "jianghu".to_string())
                    }
                };
                if lot.consigned_by_player {
                    let payout = (high_bid * 90 / 100).max(1);
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                        w.receive_copper_value(payout);
                    }
                    outcome_note = format!(
                        "{w_name} buys your consigned {} for {high_bid}c! You receive {payout}c (after 10% broker cut).",
                        lot.title
                    );
                } else {
                    let mut cs = self.world_mut().resource_mut::<CommerceState>();
                    if let Some(session) = cs.auction.as_mut() {
                        session.won_by_npcs.push(WonLotRecord {
                            winner_id,
                            winner_name: w_name.clone(),
                            winner_faction: w_fac,
                            item: lot.item,
                            price_paid: high_bid,
                            stalked: false,
                        });
                    }
                    outcome_note = format!("Sold! {w_name} claims {} for {high_bid}c.", lot.title);
                }
            }
            None => {
                if lot.consigned_by_player {
                    let ids = spawn_entities(self.world_mut(), &[lot.item]);
                    if let Some(e) = ids.values().copied().next() {
                        give_item_to_inventory_or_ground(self.world_mut(), player, e);
                    }
                    outcome_note = format!("No bidder met your reserve; {} is returned to you.", lot.title);
                } else {
                    outcome_note = format!("{} goes unsold, reserve unmet.", lot.title);
                }
            }
        }

        // 3. Advance to next lot or mark auction finished.
        {
            let mut cs = self.world_mut().resource_mut::<CommerceState>();
            let session = cs.auction.as_mut().expect("validated");
            session.active_lot += 1;
            if session.active_lot >= session.lots.len() {
                session.finished = true;
                session.high_bid = 0;
                session.high_bidder = None;
                outcome_note.push_str(" The auction concludes.");
            } else {
                session.round = 1;
                session.high_bid = session.lots[session.active_lot].reserve_copper;
                session.high_bidder = None;
                for b in &mut session.bidders {
                    b.folded = false;
                }
                let next_title = &session.lots[session.active_lot].title;
                let next_res = session.lots[session.active_lot].reserve_copper;
                outcome_note.push_str(&format!(" Next up: {next_title} (reserve {next_res}c)."));
            }
        }

        self.push_replay(ReplayCommand::AuctionPass);
        push_log(self.world_mut(), outcome_note.clone());
        Ok(outcome_note)
    }

    /// Consign an unequipped contraband, harvested organ, or valuable item from the player's pack
    /// as a live lot in the current [`AuctionSession`].
    pub fn auction_consign(&mut self, item: Entity) -> Result<String, String> {
        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) first.".to_string());
        }
        if !self.in_auction_hub() {
            return Err("Visit the black-market auction hub to consign items.".to_string());
        }
        ensure_commerce_resource(self.world_mut());
        let cur_day = self.world().resource::<GameTime>().day() as u32;
        if self
            .world()
            .resource::<CommerceState>()
            .auction
            .as_ref()
            .is_none_or(|a| a.session_day != cur_day)
        {
            return Err("Open today's black-market auction first before consigning wares.".to_string());
        }

        let player = player_entity(self.world_mut()).ok_or("No embodied consignor.")?;
        if !self.world().get::<Inventory>(player).is_some_and(|inv| inv.items.contains(&item)) {
            return Err("You can only consign unequipped carried items.".to_string());
        }
        if currency_kind_of(self.world(), item).is_some() {
            return Err("Currency cannot be consigned as an auction lot.".to_string());
        }
        let item_sid = self.world().get::<StableId>(item).map_or(0, |s| s.0);
        if self.world().resource::<crate::family::ClanState>().heirlooms.contains(&item_sid) {
            return Err("Clan heirlooms cannot be pawned at the black market.".to_string());
        }
        if self.world().get::<ItemInstance>(item).is_some_and(|i| i.bound_to.is_some()) {
            return Err("Blood-bound treasures refuse to leave your soul.".to_string());
        }

        let has_organ = self.world().get::<ItemInstance>(item).is_some_and(|i| i.organ.is_some());
        let base_val = item_base_value(self.world(), item);
        if base_val.unwrap_or(0) == 0 && !has_organ {
            return Err("The broker turns up his nose, that item has no auction value.".to_string());
        }
        let reserve = ((base_val.unwrap_or(120) * 80) / 100).max(10);
        let title = display_name(self.world(), item);
        let (category_note, contraband) = {
            let def = item_def(self.world(), item);
            let cat = def.map_or_else(|| "contraband".to_string(), |d| d.category.label().to_string());
            let contra = has_organ || def.is_some_and(|d| d.tags.iter().any(|t| t == "demonic" || t == "contraband"));
            (cat, contra)
        };

        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.retain(|&e| e != item);
        }
        let mut save = save_entity(self.world(), item_sid, item);
        save.pos = None;
        if let Ok(ent) = self.world_mut().get_entity_mut(item) {
            ent.despawn();
        }

        let lot = AuctionLot {
            title: title.clone(),
            category_note,
            item: save,
            reserve_copper: reserve,
            contraband,
            consigned_by_player: true,
        };
        {
            let mut cs = self.world_mut().resource_mut::<CommerceState>();
            let session = cs.auction.as_mut().expect("validated");
            session.lots.push(lot);
            if session.finished {
                session.finished = false;
                session.active_lot = session.lots.len() - 1;
                session.round = 1;
                session.high_bid = reserve;
                session.high_bidder = None;
                for b in &mut session.bidders {
                    b.folded = false;
                }
            }
        }

        self.push_replay(ReplayCommand::AuctionConsign(item_sid));
        let msg = format!("You consign {title} to the black-market block (reserve {reserve}c).");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Track an NPC/Nemesis buyer outside the market crowd (-10 karma) to ambush them for their won lot.
    pub fn auction_stalk_winner(&mut self, won_idx: u8) -> Result<String, String> {
        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) before hunting auction buyers.".to_string());
        }
        ensure_commerce_resource(self.world_mut());
        let record = {
            let cs = self.world().resource::<CommerceState>();
            let session = cs.auction.as_ref().ok_or("No auction ledger to track.")?;
            let rec = session
                .won_by_npcs
                .get(won_idx as usize)
                .ok_or("No such auction buyer record.")?;
            if rec.stalked {
                return Err("You have already tracked down that buyer.".to_string());
            }
            rec.clone()
        };

        let player = player_entity(self.world_mut()).ok_or("No embodied stalker.")?;
        if let Some(session) = self.world_mut().resource_mut::<CommerceState>().auction.as_mut()
            && let Some(rec) = session.won_by_npcs.get_mut(won_idx as usize)
        {
            rec.stalked = true;
        }

        crate::cultivation::add_heart_demon(self.world_mut(), player, 0, -10);

        // Step onto an adjacent wilderness cell when leaving a settled overland town cleanly.
        let overland_step = {
            let ws = self.world().resource::<WorldState>();
            if ws.overland_active && ws.overworld_pos.is_none() && self.current_floor() == 0 && !ws.sites.is_empty() {
                [(0, -1), (0, 1), (-1, 0), (1, 0)]
                    .into_iter()
                    .find(|&(dx, dy)| {
                        let (nx, ny) = ws.step_past_current_site(dx, dy);
                        let (ow_w, ow_h) = (ws.grid.width(), ws.grid.height());
                        (0..ow_w).contains(&nx) && (0..ow_h).contains(&ny) && ws.site_at(nx, ny).is_none()
                    })
            } else {
                None
            }
        };
        if let Some((dx, dy)) = overland_step {
            let _ = self.step_overland(dx, dy, None, false);
        }

        // Locate an isolated edge tile >= 8 tiles from any peaceful shopkeepers (and move player nearby if needed).
        let shopkeepers: Vec<GridPos> = {
            let world = self.world_mut();
            let mut q = world.query_filtered::<(&GridPos, &CreatureKind), (With<NeutralAi>, Without<Dead>)>();
            q.iter(world)
                .filter(|(_, k)| matches!(k.0.as_str(), "merchant" | "herbalist" | "blacksmith" | "shadow_broker"))
                .map(|(p, _)| *p)
                .collect()
        };
        let ppos = self.player_pos().unwrap_or_default();
        let near_crowd = shopkeepers.iter().any(|sp| sp.chebyshev(ppos) < 8);
        let far_from_shops = |p: GridPos| shopkeepers.iter().all(|sp| sp.chebyshev(p) >= 8);

        let occupied = occupied_positions(self.world_mut());
        let (w, h) = (self.tile_map().width(), self.tile_map().height());
        let edge_candidates: Vec<GridPos> = self
            .tile_map()
            .iter()
            .filter(|(p, t)| t.is_walkable() && !occupied.contains(p) && far_from_shops(*p))
            .map(|(p, _)| p)
            .collect();

        let isolated_spot = edge_candidates
            .iter()
            .copied()
            .filter(|p| (p.x <= 4 || p.x + 5 >= w || p.y <= 4 || p.y + 5 >= h) && (4..=8).contains(&p.chebyshev(ppos)))
            .min_by_key(|p| (p.chebyshev(ppos), p.y, p.x))
            .or_else(|| {
                edge_candidates
                    .iter()
                    .copied()
                    .filter(|p| p.x <= 6 || p.x + 7 >= w || p.y <= 6 || p.y + 7 >= h)
                    .max_by_key(|p| {
                        let min_shop = shopkeepers.iter().map(|s| s.chebyshev(*p)).min().unwrap_or(99);
                        (min_shop, std::cmp::Reverse(p.chebyshev(ppos)))
                    })
            })
            .or_else(|| {
                edge_candidates
                    .iter()
                    .copied()
                    .filter(|p| *p != ppos)
                    .min_by_key(|p| (p.chebyshev(ppos).abs_diff(5), p.y, p.x))
            });

        let mut target_pos = isolated_spot.unwrap_or(ppos);
        if near_crowd && let Some(iso) = isolated_spot {
            let player_spot = edge_candidates
                .iter()
                .copied()
                .filter(|p| *p != iso && (3..=5).contains(&p.chebyshev(iso)))
                .min_by_key(|p| (p.chebyshev(iso), p.y, p.x))
                .or_else(|| self.nearest_free_cell_except(iso, &[player]));
            if let Some(ps) = player_spot
                && ps != iso
                && let Ok(mut em) = self.world_mut().get_entity_mut(player)
            {
                em.insert((ps, AutoTravel(None), Intent(None)));
            }
            target_pos = iso;
        }
        let target_pos = self.nearest_free_cell_except(target_pos, &[]).unwrap_or(target_pos);

        let seed = self.seed();
        let mut rng = SimRng::derive(
            seed ^ (won_idx as u64 + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93) ^ self.time().ticks,
            streams::COMMERCE,
        );
        let buyer_entity = match record.winner_id {
            BidderId::Nemesis(nid) => {
                if let Some(rec) = self.world_mut().resource_mut::<NemesisBoard>().get_mut(nid) {
                    rec.grudge = (rec.grudge + 15).min(100);
                    rec.knows_player = true;
                }
                self.spawn_nemesis(nid, target_pos).or_else(|| {
                    let e = spawn_world_creature(self.world_mut(), "jackal_bandit", target_pos, &mut rng, true)?;
                    self.world_mut().entity_mut(e).insert((
                        DisplayName(record.winner_name.clone()),
                        ProperName,
                        Faction(record.winner_faction.clone()),
                    ));
                    Some(e)
                })
            }
            BidderId::BackgroundNpc(npc_id) => {
                let npc_info = self
                    .world()
                    .resource::<WorldState>()
                    .npcs
                    .iter()
                    .find(|n| n.id == npc_id)
                    .cloned();
                let creature_id = if record.winner_faction == "black_wind_bandits" {
                    "jackal_bandit"
                } else {
                    "sect_disciple"
                };
                let e = spawn_world_creature(self.world_mut(), creature_id, target_pos, &mut rng, true);
                if let Some(ent) = e {
                    let realm_id = npc_info.and_then(|n| {
                        let reg = self.content();
                        let ladder: Vec<_> = reg.realm_ladder().into_iter().filter(|r| r.tier == Tier::Mortal).collect();
                        ladder.get(n.realm_idx).map(|r| r.id.clone())
                    });
                    {
                        let world = self.world_mut();
                        let mut em = world.entity_mut(ent);
                        em.remove::<(NeutralAi, Home)>().insert((
                            DisplayName(record.winner_name.clone()),
                            ProperName,
                            Faction(record.winner_faction.clone()),
                            HostileAi,
                        ));
                        if let Some(rid) = realm_id
                            && let Some(mut cult) = em.get_mut::<Cultivation>()
                        {
                            cult.realm = rid;
                        }
                    }
                    crate::skills::sync_npc_skills_to_realm(self.world_mut(), ent);
                    crate::cultivation::recompute_stats(self.world_mut(), ent);
                    if let Some(mut hp) = self.world_mut().get_mut::<Health>(ent) {
                        hp.current = hp.max;
                    }
                    if let Some(mut qi) = self.world_mut().get_mut::<Qi>(ent) {
                        qi.current = qi.max;
                    }
                }
                e
            }
            BidderId::Player => None,
        };

        let lot_label = record.item.name.clone().unwrap_or_else(|| "auction prize".to_string());
        if let Some(buyer) = buyer_entity {
            let spawned = spawn_entities(self.world_mut(), &[record.item]);
            for item_e in spawned.into_values() {
                if let Ok(mut em) = self.world_mut().get_entity_mut(item_e) {
                    em.remove::<GridPos>();
                }
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(buyer) {
                    inv.items.push(item_e);
                }
            }
        }

        self.push_replay(ReplayCommand::AuctionStalkWinner(won_idx));
        self.refresh_vision();
        let msg = format!(
            "You trail {} away from the market lanterns (-10 karma), they clutch their {lot_label} and draw steel!",
            record.winner_name
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Trigger a post-auction road or cavern ambush if [`CommerceState::pending_robbery`] is armed.
    /// Never fires inside the `market_town` surface.
    pub(crate) fn maybe_trigger_auction_robbery(&mut self) {
        if self.is_sect_mode() {
            return;
        }
        let in_market_surface =
            self.world().resource::<ActiveBiome>().0 == "market_town" && self.current_floor() == 0;
        if in_market_surface {
            return;
        }
        let Some(robbery) = self
            .world_mut()
            .get_resource_mut::<CommerceState>()
            .and_then(|mut c| c.pending_robbery.take())
        else {
            return;
        };
        let Some(ppos) = self.player_pos() else {
            self.world_mut().resource_mut::<CommerceState>().pending_robbery = Some(robbery);
            return;
        };

        let occupied = occupied_positions(self.world_mut());
        let mut ring: Vec<GridPos> = self
            .tile_map()
            .iter()
            .filter(|(p, t)| t.is_walkable() && !occupied.contains(p) && (4..=7).contains(&p.chebyshev(ppos)))
            .map(|(p, _)| p)
            .collect();
        if ring.is_empty() {
            ring = self
                .tile_map()
                .iter()
                .filter(|(p, t)| t.is_walkable() && !occupied.contains(p) && (3..=9).contains(&p.chebyshev(ppos)))
                .map(|(p, _)| p)
                .collect();
        }
        if ring.is_empty() {
            self.world_mut().resource_mut::<CommerceState>().pending_robbery = Some(robbery);
            return;
        }

        let seed = self.seed();
        let tick = self.time().ticks;
        let mut rng = SimRng::derive(seed ^ tick ^ 0xA0C7_10B8_5511_2233, streams::COMMERCE);

        // Check if an outbid active Nemesis is available to lead the ambush personally.
        let present_nemeses: BTreeSet<u64> = {
            let world = self.world_mut();
            let mut q = world.query_filtered::<&NemesisMark, Without<Dead>>();
            q.iter(world).map(|m| m.0).collect()
        };
        let nemesis_ready = robbery.nemesis_id.filter(|nid| {
            !present_nemeses.contains(nid)
                && self.nemesis_board().get(*nid).is_some_and(|r| r.is_active())
        });

        if let Some(nid) = nemesis_ready {
            let pick = ring.remove(rng.below(ring.len() as u32) as usize);
            if let Some(nem_e) = self.spawn_nemesis(nid, pick) {
                let title = {
                    let mut board = self.world_mut().resource_mut::<NemesisBoard>();
                    if let Some(rec) = board.get_mut(nid) {
                        rec.grudge = (rec.grudge + 10).min(100);
                        rec.title()
                    } else {
                        "Your outbid rival".to_string()
                    }
                };
                if let Some(loot) = spawn_standard_item(self.world_mut(), "mid_spirit_stone")
                    && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(nem_e)
                {
                    inv.items.push(loot);
                }
                push_log(
                    self.world_mut(),
                    format!(
                        "AMBUSH! {title} steps across your path: \"Outbid me at {}, thief? That {} is mine!\"",
                        robbery.site_biome, robbery.target_item_name
                    ),
                );
                self.refresh_vision();
                return;
            }
        }

        let count = rng.range_inclusive(1, 2).min(ring.len() as i32) as usize;
        let mut spawned_any = false;
        for i in 0..count {
            let idx = rng.below(ring.len() as u32) as usize;
            let spot = ring.remove(idx);
            let fallback_spot = self.nearest_free_cell_except(spot, &[]).unwrap_or(spot);
            if let Some(thug) = spawn_world_creature(self.world_mut(), "masked_cutthroat", fallback_spot, &mut rng, true) {
                spawned_any = true;
                if i == 0
                    && let Some(extra) = spawn_standard_item(self.world_mut(), "spirit_stone")
                    && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(thug)
                {
                    inv.items.push(extra);
                }
            }
        }
        if spawned_any {
            push_log(
                self.world_mut(),
                format!(
                    "Masked auction cutthroats block the road! \"Hand over the {} and nobody bleeds!\"",
                    robbery.target_item_name
                ),
            );
            self.refresh_vision();
        }
    }
}
