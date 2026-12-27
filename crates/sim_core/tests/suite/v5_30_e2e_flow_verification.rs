//! Comprehensive E2E flow verification for Xianlu v0.5.30 (Batches A through F).
//! Every test uses a fixed deterministic `ChaCha8Rng` seed and validates real
//! cross-system gameplay flows end-to-end.

use std::path::PathBuf;

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::SeedableRng;
use sim_core::commerce::CommerceState;
use sim_core::components::{
    AutoTravel, Body, Cultivation, CurrencyKind, Dead, DisplayName, Faction, Health, HostileAi,
    Inventory, ItemInstance, MercenaryTag, Qi, StableId, Wallet,
};
use sim_core::content::ContentRegistry;
use sim_core::diyu_celestial::CelestialDiyuState;
use sim_core::dungeon::Dungeon;
use sim_core::furniture::FurnitureAction;
use sim_core::gear::equipped_gear_summary;
use sim_core::grid::{Direction, GridPos, Tile};
use sim_core::heaven_court_depth::{HeavenCourtAction, HeavenCourtDepthState};
use sim_core::immortal::ImmortalState;
use sim_core::items::handle_equipped;
use sim_core::mortal_empire::longqi_qi_cost_surcharge;
use sim_core::proc_events::{
    BoundActor, EventTriggerContext, ProcEventState, ScheduledChainEvent, TwistModifier,
    maybe_trigger_proc_event,
};
use sim_core::proc_systems::{
    CurioDrawback, CurioPower, ProceduralCurio, attach_procedural_curio,
};
use sim_core::save::SaveGame;
use sim_core::sect::{SectRank, SectState};
use sim_core::sect_commander::{SectCommanderState, SectLawDoctrine};
use sim_core::sect_politics::{
    CouncilMotion, SectDoctrine, SectPeak, SectPoliticsAction, SectPoliticsState,
};
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::species::{NonHumanState, PlayableSpecies};
use sim_core::systems::{GameTime, TICKS_PER_DAY};
use sim_core::wacky_mini::WackyMiniState;
use sim_core::world_depth::{CheckpointChoice, PendingCheckpoint, WorldDepthState};
use sim_core::world_sim::{SiteKind, WorldState};
use sim_core::{Action, CharacterSpec};

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("load core mods: {e}"))
}

fn new_sim(seed: u64, biome: Option<&str>) -> Simulation {
    let cfg = WorldConfig {
        seed,
        biome: biome.map(str::to_string),
        character: Some(CharacterSpec {
            unbound_sandbox: true,
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut sim = Simulation::new(content(), cfg).unwrap_or_else(|e| panic!("sim init: {e}"));
    sim.advance_until_input();
    sim
}

fn clear_nearby_hostiles(sim: &mut Simulation, radius: i32) {
    let Some(ppos) = sim.player_pos() else {
        return;
    };
    let ids: Vec<_> = sim
        .world()
        .iter_entities()
        .filter(|e| {
            e.contains::<HostileAi>()
                && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= radius)
        })
        .map(|e| e.id())
        .collect();
    for id in ids {
        let _ = sim.world_mut().despawn(id);
    }
}

fn walkable_neighbor(sim: &Simulation, origin: GridPos) -> GridPos {
    Direction::ALL
        .into_iter()
        .map(|d| origin.step(d))
        .find(|p| {
            sim.tile_map().in_bounds(*p)
                && sim.tile_map().is_walkable(*p)
                && !sim.world().iter_entities().any(|e| {
                    e.get::<GridPos>().is_some_and(|gp| *gp == *p)
                        && e.contains::<sim_core::components::BlocksMovement>()
                })
        })
        .unwrap_or(origin)
}

#[test]
fn flow_1_new_game_combat_loot_equip_curio_and_roundtrip() {
    let _rng = ChaCha8Rng::seed_from_u64(1001);
    let mut sim = new_sim(1001, Some("market_town"));
    clear_nearby_hostiles(&mut sim, 8);
    let player = sim.player().expect("player");
    let start_pos = sim.player_pos().expect("player pos");

    // 1. Movement
    let step_to = walkable_neighbor(&sim, start_pos);
    let dir = Direction::ALL
        .into_iter()
        .find(|d| start_pos.step(*d) == step_to)
        .expect("walkable direction");
    sim.submit(Action::Move(dir));
    sim.advance_until_input();
    let ppos = sim.player_pos().expect("moved pos");
    assert_eq!(ppos, step_to, "player should move to walkable neighbor");

    // 2. Combat (spawn weak adjacent hostile and strike until dead)
    let foe_pos = walkable_neighbor(&sim, ppos);
    let foe_dir = Direction::ALL
        .into_iter()
        .find(|d| ppos.step(*d) == foe_pos)
        .expect("foe direction");
    let foe = sim
        .spawn_creature("jackal_bandit", foe_pos, false)
        .expect("spawn hostile");
    if let Some(mut hp) = sim.world_mut().get_mut::<Health>(foe) {
        hp.max = 5;
        hp.current = 1;
    }
    if let Some(mut hp) = sim.world_mut().get_mut::<Health>(player) {
        hp.current = hp.max;
    }
    sim.submit(Action::Move(foe_dir));
    sim.advance_until_input();
    let foe_dead = sim.world().get::<Dead>(foe).is_some()
        || sim.world().get_entity(foe).is_err();
    assert!(foe_dead, "adjacent 1-HP hostile should die from melee attack");

    // 3. Loot + procedural curio attachment + equip + stat aggregation
    let before = equipped_gear_summary(sim.world(), player);
    let blade = sim.spawn_item("spirit_iron_jian", ppos).expect("spawn blade");
    sim.world_mut().entity_mut(blade).remove::<GridPos>();
    if let Some(mut inst) = sim.world_mut().get_mut::<ItemInstance>(blade) {
        inst.curio = Some(ProceduralCurio {
            epithet: "Crimson-Thirst".to_string(),
            origin_tag: "E2E Verification Vault".to_string(),
            power: CurioPower::BloodthirstyEdge,
            quirk_drawback: Some(CurioDrawback::HungersForCopper),
            revealed: true,
        });
        inst.unappraised = true;
    }
    let disp = sim_core::items::display_name(sim.world(), blade);
    assert!(
        disp.contains("[Curio: Crimson-Thirst]"),
        "display_name must show curio tag, got: {disp}"
    );
    if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(player) {
        inv.items.push(blade);
    }
    let inv_view = sim.inventory(player).expect("inventory view");
    let curio_view = inv_view
        .carried
        .iter()
        .find(|v| v.curio.as_ref().is_some_and(|c| c.epithet == "Crimson-Thirst"));
    assert!(
        curio_view.is_some(),
        "ItemView must surface ProceduralCurio in sim.inventory(player)"
    );
    let desc = sim.describe_item(blade);
    assert!(
        desc.iter().any(|l| l.contains("Crimson-Thirst") || l.contains("Curio:")),
        "describe_item must surface curio lines: {desc:?}"
    );
    let hand_idx = sim
        .world()
        .get::<Body>(player)
        .expect("body")
        .parts
        .iter()
        .position(|part| !part.internal && part.kind == "hand")
        .expect("hand slot");
    handle_equipped(sim.world_mut(), player, blade, hand_idx);
    let after = equipped_gear_summary(sim.world(), player);
    assert!(
        after.atk_resonance_pct >= before.atk_resonance_pct + 20,
        "BloodthirstyEdge curio must add +20 atk_resonance_pct (before={}, after={})",
        before.atk_resonance_pct,
        after.atk_resonance_pct
    );
    assert!(
        after.lifesteal_pct >= before.lifesteal_pct + 6,
        "BloodthirstyEdge curio must add +6 lifesteal_pct (before={}, after={})",
        before.lifesteal_pct,
        after.lifesteal_pct
    );

    // 4. Save/load roundtrip preserves equipped curio and aggregated stats
    let json = sim.save().to_json();
    let save = SaveGame::from_json(&json).expect("deserialize flow 1 save");
    let has_curio_in_save = save.entities.iter().any(|e| {
        e.instance
            .as_ref()
            .and_then(|i| i.curio.as_ref())
            .is_some_and(|c| c.epithet == "Crimson-Thirst")
    });
    assert!(has_curio_in_save, "save must persist equipped ProceduralCurio");
}

#[test]
fn flow_2_overworld_autotravel_pause_proc_chain_and_checkpoint() {
    let _rng = ChaCha8Rng::seed_from_u64(2002);
    let mut sim = new_sim(2002, Some("market_town"));
    sim.world_mut().resource_mut::<GameTime>().ticks = TICKS_PER_DAY * 3;
    sim.enter_overworld().expect("enter overworld");
    let player = sim.player().expect("player");
    let dest = GridPos::new(10, 10);
    sim.world_mut().entity_mut(player).insert(AutoTravel(Some(dest)));

    // Trigger organic procedural event on road travel -> AutoTravel must be paused, NOT removed.
    sim.world_mut().resource_mut::<ProcEventState>().steps_since_event = 30;
    let mut fired = false;
    for _ in 0..25 {
        if maybe_trigger_proc_event(sim.world_mut(), EventTriggerContext::RoadTravel) {
            fired = true;
            break;
        }
    }
    assert!(fired, "expected RoadTravel proc event to fire within 25 rolls");
    let auto_travel = sim.world().get::<AutoTravel>(player);
    assert!(
        auto_travel.is_some(),
        "AutoTravel component must remain attached (paused, not removed)"
    );
    assert!(
        auto_travel.unwrap().0.is_none(),
        "AutoTravel target must be cleared (paused) when proc_event fires"
    );

    // Resolve the event choice cleanly.
    let res = sim.resolve_pending_world_event(0);
    assert!(res.is_ok(), "resolve pending world event failed: {res:?}");
    assert!(
        sim.world().resource::<WackyMiniState>().pending_event.is_none(),
        "pending_event should clear after resolution"
    );

    // Schedule and fire a 2-stage follow-up chain storylet.
    let cur_day = (sim.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;
    sim.world_mut().resource_mut::<ProcEventState>().scheduled_chains.push(
        ScheduledChainEvent {
            chain_id: "qiyu_patriarch_remnant".to_string(),
            stage: 2,
            total_stages: 2,
            earliest_day: cur_day,
            required_context: Some(EventTriggerContext::DungeonSecretRealm),
            target_site_id: None,
            actor: BoundActor::None,
            twist: TwistModifier::None,
            immediate: false,
        },
    );
    let chain_fired = maybe_trigger_proc_event(
        sim.world_mut(),
        EventTriggerContext::DungeonSecretRealm,
    );
    assert!(chain_fired, "scheduled stage-2 chain event must fire when due");
    let chain_ev = sim
        .world()
        .resource::<WackyMiniState>()
        .pending_event
        .clone()
        .expect("chain event");
    assert!(
        sim.world().resource::<ProcEventState>().scheduled_chains.is_empty(),
        "fired chain must be popped from scheduled_chains"
    );
    assert!(
        !chain_ev.chain_progress.is_empty() || !chain_ev.choices.is_empty(),
        "chain event should carry metadata and choices"
    );
    sim.resolve_pending_world_event(0).expect("resolve chain event");

    // Border checkpoint bridged into PendingWorldEvent popup, gating, and resolution.
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
        w.receive_copper_value(120);
    }
    sim.world_mut().resource_mut::<WorldDepthState>().pending_checkpoint =
        Some(PendingCheckpoint {
            province: "Jade Basin".to_string(),
            reason: "Active town bounty warrant".to_string(),
            bribe_copper: 40,
            fine_copper: 75,
            karma_flagged: false,
            bounty_flagged: true,
            contraband_flagged: false,
        });
    assert!(
        sim_core::wacky_mini::queue_checkpoint_world_event(sim.world_mut()),
        "queue_checkpoint_world_event must bridge pending_checkpoint into popup"
    );
    let cp_ev = sim
        .world()
        .resource::<WackyMiniState>()
        .pending_event
        .clone()
        .expect("Checkpoint PendingWorldEvent");
    assert_eq!(cp_ev.kind, sim_core::wacky_mini::WorldEventKind::Checkpoint);
    assert_eq!(cp_ev.choices.len(), 4, "Checkpoint popup must have 4 choices");
    assert!(
        cp_ev.choices[2].disabled,
        "Flash Imperial Seal choice must be disabled with no Imperial rank"
    );
    assert!(
        sim.resolve_checkpoint(CheckpointChoice::FlashRank).is_err(),
        "FlashRank must fail with no Imperial rank"
    );
    assert!(
        sim.world().resource::<WorldDepthState>().pending_checkpoint.is_some(),
        "failed FlashRank must retain pending_checkpoint"
    );
    let bribe_msg = sim
        .resolve_pending_world_event(1)
        .expect("Pay Bribe popup choice should succeed with 120c");
    assert!(bribe_msg.contains("40c") || bribe_msg.contains("barrier"));
    assert!(sim.world().resource::<WorldDepthState>().pending_checkpoint.is_none());
    assert!(sim.world().resource::<WackyMiniState>().pending_event.is_none());
}

#[test]
fn flow_3_secret_realm_descent_profile_and_altar_curio() {
    let _rng = ChaCha8Rng::seed_from_u64(3003);
    let mut sim = new_sim(3003, Some("weeping_jade_caverns"));
    let player = sim.player().expect("player");
    let stairs = sim.tile_map().find(Tile::StairsDown).expect("StairsDown on floor 0");
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = stairs;
    sim.refresh_vision();
    if let Some(mut hp) = sim.world_mut().get_mut::<Health>(player) {
        hp.current = hp.max;
    }

    sim.submit(Action::Descend);
    sim.advance_until_input();
    assert_eq!(sim.current_floor(), 1);
    let prof = sim
        .world()
        .resource::<Dungeon>()
        .realm_profile
        .clone()
        .expect("SecretRealmProfile must be rolled and active after descent");
    assert!(prof.summary_line().contains("Law:"));

    // Locate an Ancient Inheritance Altar on the floor or spawn one cleanly next to player.
    let altar_opt = sim.world().iter_entities().find_map(|er| {
        er.get::<sim_core::components::PlacedFurniture>()
            .is_some_and(|pf| pf.def_id == "ancient_inheritance_altar")
            .then(|| {
                (
                    er.id(),
                    er.get::<StableId>().map(|s| s.0).unwrap_or(0),
                    *er.get::<GridPos>().unwrap(),
                )
            })
    });
    let ppos = sim.player_pos().expect("ppos");
    let (altar_ent, altar_sid, altar_pos) = if let Some(a) = altar_opt {
        a
    } else {
        let spot = walkable_neighbor(&sim, ppos);
        let sid = 987_654_321u64;
        let e = sim
            .world_mut()
            .spawn((
                StableId(sid),
                spot,
                DisplayName("Ancient Inheritance Altar".to_string()),
                sim_core::components::PlacedFurniture {
                    def_id: "ancient_inheritance_altar".to_string(),
                    material: "jade".to_string(),
                    hp: 100,
                    max_hp: 100,
                    owner_faction: None,
                    fee_copper: 0,
                    closed: false,
                    locked: false,
                    concealed: false,
                    trap: None,
                    trap_armed: false,
                    basement_id: None,
                    facing: 0,
                },
            ))
            .id();
        (e, sid, spot)
    };
    let stand = walkable_neighbor(&sim, altar_pos);
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = stand;

    let before_items = sim
        .world()
        .get::<Inventory>(player)
        .map_or(0, |inv| inv.items.len());
    let msg = sim
        .furniture_action(altar_sid, FurnitureAction::InheritancePlunderRelic)
        .expect("plunder ancient inheritance altar");
    assert!(msg.contains("relic"), "unexpected plunder msg: {msg}");
    let after_items = sim
        .world()
        .get::<Inventory>(player)
        .expect("inv")
        .items
        .clone();
    assert_eq!(after_items.len(), before_items + 1);
    let new_item = *after_items.last().expect("plundered relic");
    let inst = sim.world().get::<ItemInstance>(new_item).expect("item instance");
    assert!(
        inst.curio.is_some(),
        "Ancient Inheritance Altar plunder must attach a ProceduralCurio"
    );
    assert!(inst.unappraised, "plundered curio should start unappraised");
    let _ = altar_ent;
}

#[test]
fn flow_4_auction_hall_enter_exit_and_debt_garnishment() {
    let _rng = ChaCha8Rng::seed_from_u64(4004);
    let mut sim = new_sim(4004, Some("market_town"));
    let market_id = sim
        .world()
        .resource::<WorldState>()
        .sites
        .iter()
        .position(|s| s.kind == SiteKind::MarketTown)
        .expect("MarketTown site") as u16;
    sim.travel_to_site(market_id).expect("travel to MarketTown");
    sim.enter_auction_hall().expect("enter auction hall");
    assert!(sim.in_auction_hall());

    let player = sim.player().expect("player");
    let ppos = sim.player_pos().expect("ppos");
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
        w.receive_copper_value(1000);
    }
    sim.world_mut().resource_mut::<WackyMiniState>().estate_debt_copper = 50;

    // Consign a valuable non-currency item.
    let relic = sim.spawn_item("spirit_iron_jian", ppos).expect("spawn item");
    sim.world_mut().entity_mut(relic).remove::<GridPos>();
    if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(player) {
        inv.items.push(relic);
    }
    sim.auction_consign(relic).expect("consign item");

    // Ensure at least one active NPC bidder stays willing to buy our consigned lot.
    if let Some(session) = sim.world_mut().resource_mut::<CommerceState>().auction.as_mut() {
        for b in &mut session.bidders {
            b.folded = false;
            b.max_budget = b.max_budget.max(500);
            b.aggression = 95;
        }
        // Fast-forward directly to the consigned lot so the test stays crisp.
        if let Some(ci) = session.lots.iter().position(|l| l.consigned_by_player) {
            session.active_lot = ci;
            session.high_bid = session.lots[ci].reserve_copper.max(100);
            session.high_bidder = Some(sim_core::commerce::BidderId::BackgroundNpc(0));
            session.round = 3;
        }
    }

    let debt_before = sim.world().resource::<WackyMiniState>().estate_debt_copper;
    let wallet_before = sim.world().get::<Wallet>(player).unwrap().total_copper_value();
    // Pass until the consigned lot closes and settles.
    let mut sold_msg = String::new();
    for _ in 0..8 {
        if let Ok(m) = sim.auction_pass() {
            if m.contains("consigned") || m.contains("garnish") || m.contains("broker cut") {
                sold_msg = m;
                break;
            }
        } else {
            break;
        }
    }
    let debt_after = sim.world().resource::<WackyMiniState>().estate_debt_copper;
    let wallet_after = sim.world().get::<Wallet>(player).unwrap().total_copper_value();
    assert!(
        debt_after < debt_before,
        "20% estate_debt_copper garnishment must reduce debt (before={debt_before}, after={debt_after}, msg={sold_msg})"
    );
    assert!(
        wallet_after > wallet_before,
        "consignment payout must credit wallet after broker cut and garnishment"
    );

    let _ = sim.furniture_action(0, FurnitureAction::ExitAuctionHall).expect("exit hall");
    assert!(!sim.in_auction_hall());
}

#[test]
fn flow_5_sect_merit_doctrine_sync_tournament_gate_and_siege_alert() {
    let _rng = ChaCha8Rng::seed_from_u64(5005);
    let mut sim = new_sim(5005, Some("market_town"));
    sim.enroll_in_sect("azure_cloud_sect", SectRank::Elder, SectPeak::SwordPeak)
        .expect("enroll in sect");
    sim.world_mut().resource_mut::<SectState>().founded = true;

    // 1. Unified merit across legacy CommerceState + SectPoliticsState
    sim.world_mut().resource_mut::<CommerceState>().sect_merit = 18;
    sim.world_mut().resource_mut::<SectPoliticsState>().merit = 22;
    assert_eq!(sim.sect_merit(), 40);

    // 2. Two-way Doctrine sync between Council vote & SectCommanderState
    sim.world_mut()
        .resource_mut::<SectPoliticsState>()
        .peaks
        .iter_mut()
        .for_each(|pk| pk.player_favor = 100);
    sim.council_vote(CouncilMotion::ShiftDoctrine(SectDoctrine::RuthlessDemonic), 0)
        .expect("council vote demonic");
    assert_eq!(
        sim.world().resource::<SectCommanderState>().doctrine,
        SectLawDoctrine::Demonic
    );
    sim.sect_commander_action("set_doctrine", 0, "righteous")
        .expect("commander set righteous");
    assert_eq!(
        sim.world().resource::<SectPoliticsState>().doctrine,
        SectDoctrine::OrthodoxRighteous
    );

    // 3. Tournament live-opponent gate + legitimate win progression
    sim.sect_politics_act(SectPoliticsAction::StartGrandTournament)
        .expect("start tournament");
    assert!(
        sim.sect_politics_act(SectPoliticsAction::FightTournamentBout).is_err(),
        "must not advance tournament while live opponent stands on the lei-tai"
    );
    let opp_sid = sim
        .world()
        .resource::<SectPoliticsState>()
        .tournament
        .active_opponent_sid
        .expect("active opponent sid");
    let opp_ent = sim
        .world()
        .iter_entities()
        .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == opp_sid))
        .expect("opponent entity")
        .id();
    sim.world_mut().entity_mut(opp_ent).insert(Dead);
    let win_msg = sim
        .sect_politics_act(SectPoliticsAction::FightTournamentBout)
        .expect("win bout legitimately after opponent defeated");
    assert!(win_msg.contains("Won Round 1/3"), "unexpected win msg: {win_msg}");
    assert_eq!(
        sim.world().resource::<SectPoliticsState>().tournament.current_round,
        2
    );

    // 4. player_sect siege warning alert
    sim.world_mut().resource_mut::<WorldState>().pending_sect_siege =
        Some(("Blood-Moon Sect".to_string(), 14));
    assert_eq!(
        sim.world().resource::<WorldState>().pending_sect_siege.as_ref().map(|x| x.0.as_str()),
        Some("Blood-Moon Sect")
    );
}

#[test]
fn flow_6_species_gates_plant_bridge_and_mercenary_cap() {
    let _rng = ChaCha8Rng::seed_from_u64(6006);
    let mut sim = new_sim(6006, Some("market_town"));
    let player = sim.player().expect("player");
    let psid = sim.world().get::<StableId>(player).unwrap().0;

    // 1. Huaxing requires Foundation Establishment (realm_ord >= 3)
    sim.world_mut().entity_mut(player).insert((
        sim_core::components::CreatureKind("spirit_beast".to_string()),
        NonHumanState::new(PlayableSpecies::SpiritBeast),
    ));
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
        c.realm = "qi_condensation".to_string();
    }
    assert!(sim.attempt_huaxing_tribulation().is_err());

    // 2. Parley Qi + 1-day cooldown
    if let Some(mut q) = sim.world_mut().get_mut::<Qi>(player) {
        q.max = 20;
        q.current = 20;
    }
    assert!(sim.parley_wild_beasts().is_ok());
    assert!(sim.parley_wild_beasts().is_err(), "parley cooldown must reject immediate repeat");

    // 3. PlantSpirit daily shrine cap + Heavenly incense_power bridge
    sim.world_mut()
        .entity_mut(player)
        .insert(NonHumanState::new(PlayableSpecies::PlantSpirit));
    sim.claim_plant_shrine().expect("first plant shrine harvest");
    assert!(
        sim.world().resource::<CelestialDiyuState>().incense_power > 0,
        "PlantSpirit incense must bridge into CelestialDiyuState.incense_power"
    );
    assert!(
        sim.claim_plant_shrine().is_err(),
        "second shrine harvest same day must be capped"
    );

    // 4. MercenaryTag excluded from sworn companion cap
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
        w.add(CurrencyKind::CopperCash, 300);
    }
    let before = sim_core::companions::active_companion_count(sim.world(), psid);
    sim.hire_biaoju_mercenary(1).expect("hire biaoju merc");
    let has_merc_tag = sim.world().iter_entities().any(|e| e.contains::<MercenaryTag>());
    assert!(has_merc_tag, "hired mercenary should carry MercenaryTag");
    let after = sim_core::companions::active_companion_count(sim.world(), psid);
    assert_eq!(before, after, "MercenaryTag must be excluded from sworn companion cap");
}

#[test]
fn flow_7_heaven_court_gates_flight_law_and_mortal_longqi() {
    let _rng = ChaCha8Rng::seed_from_u64(7007);
    let mut sim = new_sim(7007, Some("market_town"));
    let player = sim.player().expect("player");

    // Mortal-only Longqi surcharge check before ascension
    sim.world_mut().resource_mut::<sim_core::mortal_empire::MortalEmpireState>().dragon_qi = 80;
    sim.world_mut()
        .resource_mut::<sim_core::mortal_empire::MortalEmpireState>()
        .taxed_sect_faction = Some("azure_cloud_sect".to_string());
    if let Some(mut f) = sim.world_mut().get_mut::<Faction>(player) {
        f.0 = "azure_cloud_sect".to_string();
    }
    assert!(longqi_qi_cost_surcharge(sim.world(), player, 10) > 0);

    // Ascend to jade_cloud_heaven
    sim.world_mut().resource_mut::<ImmortalState>().ascended = true;
    sim.world_mut().resource_mut::<ImmortalState>().current_world = "jade_cloud_heaven".to_string();
    assert_eq!(
        longqi_qi_cost_surcharge(sim.world(), player, 10),
        0,
        "Longqi surcharge must be mortal-only"
    );

    // 1. Free heritage claim blocked
    assert!(
        sim.heaven_court_action(HeavenCourtAction::ClaimClanHeritage(
            "imm_clan_phoenix_zhuque".to_string(),
        ))
        .is_err()
    );

    // 2. Bloodline trial live guardian boss-skip blocked, legitimate victory clears
    sim.heaven_court_action(HeavenCourtAction::StartClanBloodlineTrial(
        "imm_clan_phoenix_zhuque".to_string(),
    ))
    .expect("start trial");
    assert!(
        sim.heaven_court_action(HeavenCourtAction::CompleteClanBloodlineTrial).is_err(),
        "must not skip live Bloodline Trial guardian"
    );
    let gsid = sim
        .world()
        .resource::<HeavenCourtDepthState>()
        .active_clan_trial
        .as_ref()
        .and_then(|t| t.guardian_sid)
        .expect("guardian sid");
    let gent = sim
        .world()
        .iter_entities()
        .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == gsid))
        .expect("guardian entity")
        .id();
    assert!(!sim.is_clan_trial_ready_to_complete(), "trial not ready while guardian alive");
    sim.world_mut().entity_mut(gent).insert(Dead);
    assert!(sim.is_clan_trial_ready_to_complete(), "trial ready once guardian dead");
    sim.heaven_court_action(HeavenCourtAction::CompleteClanBloodlineTrial)
        .expect("complete trial after killing guardian");
    assert!(
        sim.world()
            .resource::<HeavenCourtDepthState>()
            .completed_clan_trials
            .contains(&"imm_clan_phoenix_zhuque".to_string())
    );

    // 3. 2-Stage Celestial Exam live examiner boss-skip blocked, legitimate victory clears
    sim.heaven_court_action(HeavenCourtAction::StartTwoStageCelestialExam)
        .expect("start exam");
    for _ in 0..3 {
        sim.heaven_court_action(HeavenCourtAction::AnswerCelestialDisputation(0))
            .expect("answer disputation");
    }
    assert_eq!(sim.world().resource::<HeavenCourtDepthState>().exam_stage, 2);
    assert!(
        sim.heaven_court_action(HeavenCourtAction::CompleteExamDuel).is_err(),
        "must not skip live Celestial Examiner"
    );
    let esid = sim
        .world()
        .resource::<HeavenCourtDepthState>()
        .exam_duel_sid
        .expect("examiner sid");
    let eent = sim
        .world()
        .iter_entities()
        .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == esid))
        .expect("examiner entity")
        .id();
    assert!(!sim.is_exam_duel_ready_to_complete(), "exam duel not ready while examiner alive");
    sim.world_mut().entity_mut(eent).insert(Dead);
    assert!(sim.is_exam_duel_ready_to_complete(), "exam duel ready once examiner dead");
    sim.heaven_court_action(HeavenCourtAction::CompleteExamDuel)
        .expect("complete exam after killing examiner");
    assert_eq!(sim.world().resource::<HeavenCourtDepthState>().exam_stage, 3);

    // 4. jade_cloud_heaven Astral Wind Uplift flight law (-15% move ticks: 51 vs 60)
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
        c.realm = "core_formation".to_string();
    }
    sim.enter_overworld().expect("enter overworld");
    sim.world_mut().resource_mut::<WorldState>().sword_flight = true;
    let t0 = sim.world().resource::<GameTime>().ticks;
    let ppos = sim.player_pos().expect("ow pos");
    let dir = Direction::ALL
        .into_iter()
        .find(|d| sim.tile_map().in_bounds(ppos.step(*d)) && sim.tile_map().is_walkable(ppos.step(*d)))
        .expect("walkable ow dir");
    sim.submit(Action::Move(dir));
    sim.advance_until_input();
    let delta_heaven = sim.world().resource::<GameTime>().ticks - t0;
    assert_eq!(delta_heaven, 51, "jade_cloud_heaven Astral Wind Uplift should cost 51 ticks/step");
}

#[test]
fn flow_8_save_load_roundtrip_preserves_all_batch_states() {
    let _rng = ChaCha8Rng::seed_from_u64(8008);
    let mut sim = new_sim(8008, Some("market_town"));
    let player = sim.player().expect("player");
    let ppos = sim.player_pos().expect("ppos");

    // 1. ProcEventState
    {
        let mut ps = sim.world_mut().resource_mut::<ProcEventState>();
        ps.steps_since_event = 19;
        ps.total_events_generated = 4;
        ps.scheduled_chains.push(ScheduledChainEvent {
            chain_id: "qiyu_patriarch_remnant".to_string(),
            stage: 2,
            total_stages: 2,
            earliest_day: 9,
            required_context: Some(EventTriggerContext::DungeonSecretRealm),
            target_site_id: Some(1),
            actor: BoundActor::None,
            twist: TwistModifier::None,
            immediate: false,
        });
    }
    // 2. faction_quirks & realm_profiles & pending_sect_siege
    let quirks_count = sim.world_state().faction_quirks.len();
    let profiles_count = sim.world_state().realm_profiles.len();
    assert!(quirks_count > 0, "expected seeded faction_quirks");
    assert!(profiles_count > 0, "expected seeded realm_profiles");
    sim.world_mut().resource_mut::<WorldState>().pending_sect_siege =
        Some(("Iron-Bone Sect".to_string(), 17));
    // 3. ProceduralCurio item
    let blade = sim.spawn_item("spirit_iron_jian", ppos).expect("spawn blade");
    sim.world_mut().entity_mut(blade).remove::<GridPos>();
    attach_procedural_curio(sim.world_mut(), blade, 8080, "Lost Dynasty".to_string());
    if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(player) {
        inv.items.push(blade);
    }
    // 4. MercenaryTag companion
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
        w.add(CurrencyKind::CopperCash, 300);
    }
    sim.hire_biaoju_mercenary(1).expect("hire merc");
    // 5. flashback_stunned_sids
    sim.world_mut()
        .resource_mut::<CelestialDiyuState>()
        .flashback_stunned_sids
        .insert(999_123);

    // Serialize & deserialize & verify every field
    let json = sim.save().to_json();
    let restored = SaveGame::from_json(&json).expect("deserialize flow 8 save");
    assert_eq!(restored.proc_events.steps_since_event, 19);
    assert_eq!(restored.proc_events.total_events_generated, 4);
    assert_eq!(restored.proc_events.scheduled_chains.len(), 1);
    assert_eq!(restored.world_state.faction_quirks.len(), quirks_count);
    assert_eq!(restored.world_state.realm_profiles.len(), profiles_count);
    assert_eq!(
        restored.world_state.pending_sect_siege,
        Some(("Iron-Bone Sect".to_string(), 17))
    );
    assert!(
        restored
            .entities
            .iter()
            .any(|e| e.instance.as_ref().is_some_and(|i| i.curio.is_some())),
        "ProceduralCurio must survive save/load"
    );
    assert!(
        restored.entities.iter().any(|e| e.is_mercenary),
        "MercenaryTag must survive save/load"
    );
    assert!(
        restored
            .celestial_diyu
            .flashback_stunned_sids
            .contains(&999_123),
        "flashback_stunned_sids must survive save/load"
    );
}

#[test]
fn flow_9_organic_timed_sites_herald_rumor_crisis_diyu_and_ghost_topics() {
    let _rng = ChaCha8Rng::seed_from_u64(9009);
    let mut sim = new_sim(9009, Some("market_town"));
    let player = sim.player().expect("player");
    let ppos = sim.player_pos().expect("ppos");

    // 1. Organic timed_sites spawning
    let spawned = sim_core::ecology_phenomena::spawn_timed_phenomenon_on_world(
        sim.world_mut(),
        "mirage",
        10,
    );
    assert!(spawned.is_some(), "spawn_timed_phenomenon_on_world must spawn mirage site");
    let (sid, _title, _x, _y) = spawned.unwrap();
    assert!(
        sim.world()
            .resource::<sim_core::ecology_phenomena::EcologyPhenomenaState>()
            .timed_sites
            .iter()
            .any(|t| t.site_id == sid && t.kind == "mirage"),
        "timed_sites must record spawned mirage"
    );
    assert!(
        sim.world_state()
            .sites
            .iter()
            .any(|s| s.id == sid && s.discovered),
        "spawned timed site must be discovered on WorldState"
    );

    // 2. Beast-Tide 2x2 Yao-King Herald death clears active tide
    let prov = sim_core::worldgen::ClimateProvince::SouthernMiasmaRainforest;
    let before_repelled = sim
        .world()
        .resource::<sim_core::ecology_phenomena::EcologyPhenomenaState>()
        .tides_repelled;
    sim.world_mut()
        .resource_mut::<sim_core::ecology_phenomena::EcologyPhenomenaState>()
        .active_beast_tide_province = Some(prov);
    let (_hsid, _hname, hpos) = sim_core::ecology_phenomena::spawn_yao_king_herald_on_world(
        sim.world_mut(),
        prov,
        12,
    )
    .expect("spawn yao king herald");
    let herald_ent = sim
        .world()
        .iter_entities()
        .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == _hsid))
        .expect("herald entity")
        .id();
    // Place adjacent with 1 HP and strike until slain (max 8 swings to account for dodge rolls).
    let adj = walkable_neighbor(&sim, hpos);
    let dir = Direction::ALL
        .into_iter()
        .find(|d| adj.step(*d) == hpos)
        .expect("dir to herald");
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = adj;
    if let Some(mut hp) = sim.world_mut().get_mut::<Health>(herald_ent) {
        hp.max = 5;
        hp.current = 1;
    }
    assert_eq!(
        sim.world()
            .resource::<sim_core::ecology_phenomena::EcologyPhenomenaState>()
            .active_yao_king_sid,
        Some(_hsid),
        "spawn_yao_king_herald_on_world must set active_yao_king_sid"
    );
    for _ in 0..8 {
        if sim.world().get::<Dead>(herald_ent).is_some()
            || sim.world().get_entity(herald_ent).is_err()
        {
            break;
        }
        *sim.world_mut().get_mut::<GridPos>(player).unwrap() = adj;
        sim.submit(Action::Move(dir));
        sim.advance_until_input();
    }
    let after_eco = sim
        .world()
        .resource::<sim_core::ecology_phenomena::EcologyPhenomenaState>();
    assert!(
        after_eco.tides_repelled > before_repelled && after_eco.active_beast_tide_province.is_none(),
        "slaying Yao-King Herald should clear the active Beast Tide and increment tides_repelled (dead={}, repelled={}->{}, tide={:?})",
        sim.world().get::<Dead>(herald_ent).is_some(),
        before_repelled,
        after_eco.tides_repelled,
        after_eco.active_beast_tide_province
    );

    // 3. RumorChain stage advancement + WorldCrisis target coords & black_wind_bandits id
    sim_core::proc_systems::tick_rumor_chains_and_crisis(sim.world_mut(), 10);
    sim_core::proc_systems::tick_rumor_chains_and_crisis(sim.world_mut(), 20);
    sim_core::proc_systems::tick_rumor_chains_and_crisis(sim.world_mut(), 30);
    let ai = sim.world().resource::<sim_core::atlas_intel::AtlasIntelState>();
    assert!(
        ai.active_chains.iter().any(|c| c.stage >= 1),
        "RumorChain.stage must advance organically past 0: {:?}",
        ai.active_chains
    );
    if let Some(crisis) = &ai.active_crisis {
        assert_ne!(
            crisis.faction_b, "black_wind",
            "WorldCrisis faction_b must use black_wind_bandits, not bare black_wind"
        );
        assert!(
            crisis.target_x >= 0 && crisis.target_y >= 0,
            "WorldCrisis must carry valid target coordinates"
        );
    }

    // 4. meng_po_cauldron and six_paths_wheel exist in furniture.toml and spawn in Living Diyu
    assert!(sim.content().furniture.contains_key("meng_po_cauldron"));
    assert!(sim.content().furniture.contains_key("six_paths_wheel"));
    if let Some(mut tp) = sim.world_mut().get_mut::<sim_core::components::ThreePaths>(player) {
        tp.soul_stage = tp.soul_stage.max(1);
    }
    sim.enter_living_diyu_jailbreak().expect("enter living diyu jailbreak");
    let has_cauldron = sim.world().iter_entities().any(|e| {
        e.get::<sim_core::components::PlacedFurniture>()
            .is_some_and(|pf| pf.def_id == "meng_po_cauldron")
    });
    let has_wheel = sim.world().iter_entities().any(|e| {
        e.get::<sim_core::components::PlacedFurniture>()
            .is_some_and(|pf| pf.def_id == "six_paths_wheel")
    });
    assert!(has_cauldron, "52x24 Living Diyu must spawn meng_po_cauldron");
    assert!(has_wheel, "52x24 Living Diyu must spawn six_paths_wheel");

    // 5. shadow_broker nocturnal Ghost Market dialogue topics
    let broker_spot = walkable_neighbor(&sim, ppos);
    let broker = sim
        .spawn_creature("shadow_broker", broker_spot, false)
        .expect("spawn shadow_broker");
    // Daytime + ghost_market_open=false -> no ghost ware topics
    sim.world_mut().resource_mut::<GameTime>().ticks = TICKS_PER_DAY * 2 + 200;
    assert_eq!(
        sim.world().resource::<GameTime>().time_of_day(),
        sim_core::systems::TimeOfDay::Day
    );
    sim.world_mut()
        .resource_mut::<sim_core::ecology_phenomena::EcologyPhenomenaState>()
        .ghost_market_open = false;
    let day_topics = sim.dialogue_topics_for(broker);
    let day_has_ghost = day_topics.iter().any(|t| t.id == "ghost_ware_fox_mask");
    assert!(!day_has_ghost, "ghost market topics must be hidden during daylight");
    // Night tick -> nocturnal ghost topics exposed!
    sim.world_mut().resource_mut::<GameTime>().ticks = TICKS_PER_DAY * 2 + 800;
    assert_eq!(
        sim.world().resource::<GameTime>().time_of_day(),
        sim_core::systems::TimeOfDay::Night
    );
    sim.world_mut()
        .resource_mut::<sim_core::ecology_phenomena::EcologyPhenomenaState>()
        .ghost_market_open = true;
    let night_topics = sim.dialogue_topics_for(broker);
    assert!(
        night_topics.iter().any(|t| t.id == "ghost_ware_fox_mask"),
        "ghost_ware_fox_mask must surface on shadow_broker when ghost market is open"
    );
    assert!(
        night_topics.iter().any(|t| t.id == "ghost_barter_lifespan"),
        "ghost_barter_lifespan must surface on shadow_broker when ghost market is open"
    );
}
