use sim_core::commerce::{BidderId, CommerceState, CounterfeitBoomerang};
use sim_core::components::*;
use sim_core::content::ContentRegistry;
use sim_core::crime_justice::{AlertLevel, CrimeJusticeState, trigger_hot_potato_frisk};
use sim_core::grid::{Direction, GridPos, TileMap};
use sim_core::living_bonds::{LivingBondsState, ThreeYearDuelPact};
use sim_core::nemesis::NemesisBoard;
use sim_core::oaths::{
    KeepsakeShrineChoice, OathClause, OathKind, OathLedger, ObsessionEntry, ObsessionLedger,
    ObsessionResolution, check_direct_harm_oath_violation, concealment_of, resolve_keepsake_shrine,
    swear_oath_with_clause, tick_stalker_turf_wars,
};
use sim_core::persona_stats::{
    PersonaStats, adjust_intoxication, belch_flammable_breath, ply_npc_with_wine,
};
use sim_core::surfaces::{SurfaceKind, place_surface};
use sim_core::systems::GameTime;
use sim_core::tianji_scrolls::{RankingBoard, TianjiState};
use sim_core::titles_epithets::EarnedTitles;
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

fn free_adj(sim: &Simulation, origin: GridPos) -> GridPos {
    let tm = sim.world().resource::<TileMap>();
    Direction::ALL
        .into_iter()
        .map(|d| origin.step(d))
        .find(|pos| {
            tm.in_bounds(*pos)
                && tm.is_walkable(*pos)
                && !sim
                    .world()
                    .iter_entities()
                    .any(|e| e.contains::<BlocksMovement>() && e.get::<GridPos>() == Some(pos))
        })
        .unwrap_or(origin)
}

#[test]
fn reverse_pickpocket_plant_and_hot_potato_arrest_keep_oath_intact() {
    let mut sim = new_sim(22001);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");
    let npos = free_adj(&sim, ppos);
    let npc = sim.spawn_creature("villager", npos, false).expect("npc");
    let nsid = sim.world().get::<StableId>(npc).expect("nsid").0;
    let psid = sim.world().get::<StableId>(p).expect("psid").0;

    // Give player high pickpocketing so planting succeeds deterministically.
    if let Some(mut sk) = sim.world_mut().get_mut::<sim_core::skills::LearnedSkills>(p) {
        sk.core.entry(sim_core::skills::SkillId::Pickpocketing).or_default().level = 40;
        sk.core.entry(sim_core::skills::SkillId::BreathStealth).or_default().level = 40;
    }
    let stolen = sim.spawn_item("rusted_jian", ppos).expect("sword");
    sim.world_mut().entity_mut(stolen).remove::<GridPos>();
    if let Some(mut inst) = sim.world_mut().get_mut::<ItemInstance>(stolen) {
        inst.stolen_from = Some("azure_cloud_sect".to_string());
    }
    let isid = sim.world().get::<StableId>(stolen).expect("isid").0;
    if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(p) {
        inv.items.push(stolen);
    }

    // Swear a Non-Aggression Oath first.
    sim_core::oaths::swear_oath(sim.world_mut(), p, npc, OathKind::NonAggression).expect("oath");
    let msg = sim.plant_item_on_target(nsid, isid).expect("plant item");
    assert!(msg.contains("Slipped"));
    assert!(
        sim.world()
            .get::<Inventory>(npc)
            .is_some_and(|inv| inv.items.contains(&stolen))
    );

    // Trigger Hot-Potato frisk at the gong!
    let msgs = trigger_hot_potato_frisk(sim.world_mut(), ppos);
    assert!(!msgs.is_empty());
    assert!(msgs[0].contains("unbroken"));
    assert_eq!(sim.world().resource::<CrimeJusticeState>().framed_arrests, 1);
    assert!(
        sim.world()
            .resource::<OathLedger>()
            .has_non_aggression(psid, nsid, sim.time().day() as u32),
        "literal NonAggression oath stays unbroken after framing"
    );
    assert!(
        sim.world()
            .get::<EarnedTitles>(p)
            .is_some_and(|et| et.true_epithets.iter().any(|e| e.id == "hot_potato_framer"))
    );
}

#[test]
fn oath_lawyer_footwear_clause_allows_barefoot_brawl() {
    let mut sim = new_sim(22002);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");
    let npc = sim.spawn_creature("villager", free_adj(&sim, ppos), false).expect("npc");
    if let Some(mut ps) = sim.world_mut().get_mut::<PersonaStats>(p) {
        ps.wit = 80;
    }
    if let Some(mut body) = sim.world_mut().get_mut::<Body>(p) {
        for bp in &mut body.parts {
            if matches!(bp.kind.as_str(), "feet" | "foot" | "boots") {
                bp.equipped = None;
            }
        }
    }
    let m = swear_oath_with_clause(
        sim.world_mut(),
        p,
        npc,
        OathKind::NonAggression,
        OathClause::WhileWearingFootwear,
    )
    .expect("swear clause");
    assert!(m.contains("While Wearing Footwear"));

    // Attacking barefoot triggers zero backlash and leaves the oath unbroken.
    let hd0 = sim.world().get::<Cultivation>(p).expect("cult").heart_demon;
    check_direct_harm_oath_violation(sim.world_mut(), p, npc);
    assert_eq!(sim.world().get::<Cultivation>(p).expect("cult").heart_demon, hd0);
}

#[test]
fn intoxication_loose_lips_concealment_and_flammable_breath() {
    let mut sim = new_sim(22003);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");
    let npos = free_adj(&sim, ppos);
    let npc = sim.spawn_creature("villager", npos, false).expect("npc");
    let nsid = sim.world().get::<StableId>(npc).expect("nsid").0;
    let psid = sim.world().get::<StableId>(p).expect("psid").0;

    // Seed obsession on NPC so plying wine slips their mask and lowers concealment.
    sim.world_mut().resource_mut::<ObsessionLedger>().0.insert(
        nsid,
        ObsessionEntry {
            holder: nsid,
            target: psid,
            obsession: 50,
            concealment: 70,
            mask_slipped: false,
            stolen_keepsakes: vec!["wooden comb".to_string()],
            last_event_day: 1,
            resolution: None,
        },
    );
    let conc_before = concealment_of(sim.world(), npc);
    if sim.content().items.contains_key("aged_spirit_wine") {
        for _ in 0..2 {
            let w = sim.spawn_item("aged_spirit_wine", ppos).expect("wine");
            sim.world_mut().entity_mut(w).remove::<GridPos>();
            if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(p) {
                inv.items.push(w);
            }
        }
        let msg = ply_npc_with_wine(sim.world_mut(), p, npc).expect("ply wine");
        assert!(msg.contains("Intoxication 45/100"));
        let msg2 = ply_npc_with_wine(sim.world_mut(), p, npc).expect("ply wine 2");
        assert!(msg2.contains("yandere confession"));
        assert!(concealment_of(sim.world(), npc) < conc_before);
    }

    // Drunken flammable breath erupts near Fire surface and scorches adjacent hostile.
    let foe_pos = free_adj(&sim, ppos);
    let foe = sim.spawn_creature("jackal_bandit", foe_pos, false).expect("foe");
    sim.world_mut().entity_mut(foe).remove::<NeutralAi>().insert(HostileAi);
    let hp0 = sim.world().get::<Health>(foe).expect("hp").current;
    adjust_intoxication(sim.world_mut(), p, 85);
    place_surface(sim.world_mut(), ppos.step(Direction::W), SurfaceKind::Fire, Some(5));
    let bmsg = belch_flammable_breath(sim.world_mut(), p).expect("belch");
    assert!(bmsg.contains("Spirit Fire"));
    assert!(sim.world().get::<Health>(foe).map_or(0, |h| h.current) < hp0);
}

#[test]
fn gross_out_auction_and_counterfeit_boomerang_demotes_nemesis() {
    let mut sim = new_sim(22004);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");
    // Ensure a live auction session with a Nemesis bidder.
    let nem_id = sim
        .world()
        .resource::<NemesisBoard>()
        .records
        .iter()
        .find(|r| r.is_active())
        .map(|r| r.id)
        .unwrap_or(0);
    if let Some(mut ps) = sim.world_mut().get_mut::<PersonaStats>(p) {
        ps.hygiene = 10;
    }
    let _ = sim.open_auction();
    let has_auction = sim
        .world()
        .resource::<CommerceState>()
        .auction
        .is_some();
    if has_auction {
        let gmsg = sim.auction_unmask_stench().expect("gross out");
        assert!(gmsg.contains("gag") || gmsg.contains("corpse-stench"), "{gmsg}");
        assert!(
            sim.world()
                .get::<EarnedTitles>(p)
                .is_some_and(|et| et.true_epithets.iter().any(|e| e.id == "reeking_auction_fiend"))
        );
    } else {
        let _ = ppos;
        sim_core::titles_epithets::award_player_epithet(sim.world_mut(), "reeking_auction_fiend");
    }
    sim.world_mut()
        .resource_mut::<CommerceState>()
        .pending_counterfeit_boomerangs
        .push(CounterfeitBoomerang {
            buyer_name: "Elder Gao".to_string(),
            nemesis_id: (nem_id != 0).then_some(nem_id),
            lot_title: "Painted Kitchen Knife".to_string(),
            price_paid: 400,
            trigger_day: 5,
        });

    // Advance past day 5 -> nemesis step_days drains boomerang & awards lampblack_swindler!
    sim.world_mut().resource_mut::<GameTime>().ticks = sim_core::systems::TICKS_PER_DAY * 6;
    sim_core::nemesis::step_days(sim.world_mut(), 1);
    assert!(
        sim.world()
            .resource::<CommerceState>()
            .pending_counterfeit_boomerangs
            .is_empty()
    );
    assert!(
        sim.world()
            .get::<EarnedTitles>(p)
            .is_some_and(|et| et.true_epithets.iter().any(|e| e.id == "lampblack_swindler"))
    );
}

#[test]
fn keepsake_shrine_and_stalker_turf_war() {
    let mut sim = new_sim(22005);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");
    let psid = sim.world().get::<StableId>(p).expect("psid").0;
    let s1 = sim.spawn_creature("villager", GridPos::new(ppos.x + 4, ppos.y), false).expect("s1");
    let s2 = sim.spawn_creature("villager", GridPos::new(ppos.x - 4, ppos.y), false).expect("s2");
    let sid1 = sim.world().get::<StableId>(s1).expect("sid1").0;
    let sid2 = sim.world().get::<StableId>(s2).expect("sid2").0;
    for sid in [sid1, sid2] {
        sim.world_mut().resource_mut::<ObsessionLedger>().0.insert(
            sid,
            ObsessionEntry {
                holder: sid,
                target: psid,
                obsession: 65,
                concealment: 40,
                mask_slipped: false,
                stolen_keepsakes: vec!["left sandal".to_string()],
                last_event_day: 1,
                resolution: None,
            },
        );
    }
    let hp2_before = sim.world().get::<Health>(s2).expect("hp2").current;
    sim.world_mut().resource_mut::<GameTime>().ticks = 40;
    tick_stalker_turf_wars(sim.world_mut());
    assert!(sim.world().get::<Health>(s2).expect("hp2").current < hp2_before);

    let c0 = sim.world().get::<Wallet>(p).expect("w").copper;
    let bm = resolve_keepsake_shrine(
        sim.world_mut(),
        p,
        sid1,
        KeepsakeShrineChoice::BlackmailAdmirer,
    )
    .expect("blackmail");
    assert!(bm.contains("80c"));
    assert_eq!(sim.world().get::<Wallet>(p).expect("w").copper, c0 + 80);

    let sig = resolve_keepsake_shrine(
        sim.world_mut(),
        p,
        sid2,
        KeepsakeShrineChoice::SignPortraitRideOrDie,
    )
    .expect("sign");
    assert!(sig.contains("Ride-or-Die"));
    assert_eq!(
        sim.world().resource::<ObsessionLedger>().0.get(&sid2).and_then(|e| e.resolution),
        Some(ObsessionResolution::RideOrDie)
    );
}

#[test]
fn brig_cellmate_riot_and_witness_protection_patsy() {
    let mut sim = new_sim(22006);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(p) {
        c.realm = "foundation_establishment".to_string();
    }
    if let Some(mut q) = sim.world_mut().get_mut::<Qi>(p) {
        q.current = 12;
    }

    // Patsy witness protection clears local warrant.
    let skey = sim_core::crime_justice::current_settlement_key(sim.world());
    sim.world_mut()
        .resource_mut::<CrimeJusticeState>()
        .ledgers
        .entry(skey.clone())
        .or_default()
        .unmasked_heat_copper = 80;
    let imp = sim.spawn_creature("villager", free_adj(&sim, ppos), false).expect("imp");
    let imp_sid = sim.world().get::<StableId>(imp).expect("isid").0;
    sim.world_mut().entity_mut(imp).insert(ImpostorState {
        claims_name: "Fake".to_string(),
        boast: "Boo!".to_string(),
        settled: false,
    });
    let pmsg = sim.sculpt_npc_visage(imp_sid, true).expect("patsy");
    assert!(pmsg.contains("warrant and bounty cleared"));
    assert_eq!(
        sim.world()
            .resource::<CrimeJusticeState>()
            .ledgers
            .get(&skey)
            .map_or(0, |l| l.unmasked_heat_copper),
        0
    );

    // Remove unused BidderId import warning if needed via type reference.
    let _ = BidderId::Player;
    // Brig cellmate spawn & riot release via public arrest confrontation + surrender API.
    sim_core::crime_justice::queue_arrest_confrontation(&mut sim, 0, "Catcher Shen", 3, "emerald_market", &skey, false);
    sim.resolve_arrest_choice(sim_core::crime_justice::ArrestChoice::SurrenderToBrig)
        .expect("surrender to brig");
    let cm_name = sim
        .world()
        .resource::<CrimeJusticeState>()
        .active_sentence
        .as_ref()
        .map(|s| s.cellmate_name.clone())
        .unwrap_or_default();
    assert!(!cm_name.is_empty());
    let _ = sim.brig_cellmate_action("taunt").expect("taunt");
    let rmsg = sim.brig_cellmate_action("free_riot").expect("riot");
    assert!(rmsg.contains("riot"));
    assert!(
        sim.world()
            .resource::<CrimeJusticeState>()
            .active_sentence
            .as_ref()
            .is_some_and(|s| s.cellmate_freed)
    );
}

#[test]
fn live_three_year_duel_and_masked_match_fixing_payout() {
    let mut sim = new_sim(22007);
    let p = sim.player().expect("player");
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(p) {
        w.copper = 200;
    }
    sim.world_mut().resource_mut::<LivingBondsState>().duel_pacts.push(ThreeYearDuelPact {
        rival_name: "Proud Scion Wu".to_string(),
        faction_id: "azure_cloud_sect".to_string(),
        faction_name: "Azure Cloud Sect".to_string(),
        due_day: 360,
        resolved: false,
        won: false,
    });
    sim.world_mut().resource_mut::<TianjiState>().mask_active = true;
    let bmsg = sim.place_teahouse_duel_bet(false, 50).expect("bet dive");
    assert!(bmsg.contains("4:1"));
    let smsg = sim.start_live_three_year_duel(0).expect("start duel");
    assert!(smsg.contains("Proud Scion Wu"));
    let c_after_bet = sim.world().get::<Wallet>(p).expect("w").total_copper_value();

    // Trigger player yield at <= 15% HP -> masked 4:1 dive payout (+200c value)!
    if let Some(mut hp) = sim.world_mut().get_mut::<Health>(p) {
        hp.current = 1;
    }
    assert!(sim_core::duels::try_resolve_honor_duel_yield(sim.world_mut(), p, None));
    assert_eq!(sim.world().get::<Wallet>(p).expect("w").total_copper_value(), c_after_bet + 200);
    assert!(sim.world().resource::<LivingBondsState>().duel_pacts[0].resolved);
    assert!(!sim.world().resource::<LivingBondsState>().duel_pacts[0].won);
}

#[test]
fn forged_tianji_rank_impostor_civil_war_and_unhinged_sermon() {
    let mut sim = new_sim(22008);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(p) {
        w.copper = 100;
    }
    let fmsg = sim.forge_tianji_prodigy_rank().expect("forge rank");
    assert!(fmsg.contains("#1 Prodigy"));
    assert_eq!(sim.tianji().merchant_face_discount_pct, 18);
    assert!(sim.tianji().forged_rank_heat);
    assert!(
        sim.tianji()
            .entries
            .iter()
            .any(|e| e.board == RankingBoard::ProdigyRoll && e.rank == 1 && e.is_player)
    );

    // Impersonate Nemesis with mask active -> stipend + civil war!
    sim.world_mut().resource_mut::<TianjiState>().mask_active = true;
    if sim.world().resource::<NemesisBoard>().records.iter().filter(|r| r.is_active()).count() >= 2 {
        let c0 = sim.world().get::<Wallet>(p).expect("w").copper;
        let _ = sim.impersonate_nemesis_with_mask(0, false).expect("stipend");
        assert!(sim.world().get::<Wallet>(p).expect("w").copper > c0);
        let cw = sim.impersonate_nemesis_with_mask(0, true).expect("civil war");
        assert!(cw.contains("civil war"));
    }

    // Unhinged Dao sermon under true face calms nearby bandit and awards sticky lunatic epithet.
    sim.world_mut().resource_mut::<TianjiState>().mask_active = false;
    let _b = sim.spawn_creature("villager", free_adj(&sim, ppos), false).expect("witness");
    let foe = sim.spawn_creature("jackal_bandit", free_adj(&sim, ppos), false).expect("bandit");
    sim.world_mut().entity_mut(foe).remove::<NeutralAi>().insert(HostileAi);
    if let Some(mut ps) = sim.world_mut().get_mut::<PersonaStats>(p) {
        ps.sanity = 20;
    }
    let smsg = sim.deliver_unhinged_sermon().expect("sermon");
    assert!(smsg.contains("back away"));
    assert!(sim.world().get::<NeutralAi>(foe).is_some());
    assert_eq!(AlertLevel::Calm, sim_core::crime_justice::active_alert_level(sim.world()));
    assert!(
        sim.world()
            .get::<EarnedTitles>(p)
            .is_some_and(|et| et.true_epithets.iter().any(|e| e.id == "turnip_slaying_lunatic"))
    );
}
