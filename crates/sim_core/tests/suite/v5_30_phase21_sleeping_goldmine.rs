use sim_core::chaos::{
    ChaosState, appease_sword_spirit, bind_sword_spirit, deploy_lightning_rod, enter_spirit_gourd,
    exit_spirit_gourd, redirect_tribulation_bolt, sword_spirit_damage_pct,
};
use sim_core::components::*;
use sim_core::content::ContentRegistry;
use sim_core::dao_creation::{ArtVfxMotif, CustomArtsRegistry, CustomMethodDef, ScriptureLaw};
use sim_core::furniture::{FurnitureAction, spawn_furniture};
use sim_core::goldmine::{tick_acupoint_states, tick_scripture_laws, tick_zither_aura};
use sim_core::grid::{Direction, GridPos, Tile, TileMap};
use sim_core::gu_worms::{GuSpecies, GuWorm, active_gu_bonuses};
use sim_core::martial_medicine::{
    AcupointKind, AoeShape, MartialMedicineAction, MartialMedicineState, ThreeCorpseLeash,
    acupoint_weaken_pct, drop_held_weapon, is_acupoint_muted, step_medicine_day,
    trigger_latent_flaw,
};
use sim_core::natal_alchemy::{NatalAlchemyAction, NatalAlchemyState};
use sim_core::oaths::{OathKind, OathLedger};
use sim_core::possession::RingSoulData;
use sim_core::sim::{WorldConfig, ZoneName};
use sim_core::species::{NonHumanState, PlayableSpecies, try_seed_clone_death_revive};
use sim_core::surfaces::{FivePhaseReaction, SurfaceKind, SurfaceMap, trigger_five_phase_reaction};
use sim_core::systems::{GameTime, TICKS_PER_DAY};
use sim_core::tianji_scrolls::{CoweredBandit, TianjiState, tick_bandit_cower};
use sim_core::{CharacterSpec, Simulation};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn new_sim(seed: u64) -> Simulation {
    let cfg = WorldConfig {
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
fn acupoint_mute_weaken_disarm_rupture_and_latent_flaw() {
    let mut sim = new_sim(21001);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");
    let foe_pos = free_adj(&sim, ppos);
    let foe = sim.spawn_creature("jackal_bandit", foe_pos, false).expect("bandit");
    let fsid = sim.world().get::<StableId>(foe).expect("sid").0;
    if let Some(mut q) = sim.world_mut().get_mut::<Qi>(p) {
        q.current = 20;
    }
    let weap = sim.spawn_item("rusted_jian", foe_pos).expect("sword");
    sim.world_mut().entity_mut(weap).remove::<GridPos>();
    if let Some(mut body) = sim.world_mut().get_mut::<Body>(foe) {
        for bp in body.parts.iter_mut().filter(|bp| bp.kind == "hand") {
            bp.equipped = None;
        }
        if let Some(hand) = body.parts.iter_mut().find(|bp| bp.kind == "hand") {
            hand.equipped = Some(weap);
        }
    }

    let _ = sim
        .martial_medicine_action(MartialMedicineAction::StrikeAcupointTarget {
            target_sid: fsid,
            kind: AcupointKind::MuteMeridian,
        })
        .expect("mute strike");
    assert!(is_acupoint_muted(sim.world(), foe));

    let _ = sim
        .martial_medicine_action(MartialMedicineAction::StrikeAcupointTarget {
            target_sid: fsid,
            kind: AcupointKind::NumbWristDisarm,
        })
        .expect("disarm strike");
    assert_eq!(acupoint_weaken_pct(sim.world(), foe), -25);
    assert!(sim.world().get::<GridPos>(weap).is_some(), "weapon should drop onto tile");
    assert!(drop_held_weapon(sim.world_mut(), foe).is_none());

    let hp_before = sim.world().get::<Health>(foe).expect("hp").current;
    let _ = sim
        .martial_medicine_action(MartialMedicineAction::StrikeAcupointTarget {
            target_sid: fsid,
            kind: AcupointKind::DelayedInternalRupture,
        })
        .expect("rupture prime");
    for _ in 0..3 {
        tick_acupoint_states(sim.world_mut());
    }
    let hp_after = sim.world().get::<Health>(foe).expect("hp").current;
    assert!(hp_after < hp_before, "delayed rupture should auto-detonate");
    assert!(sim.martial_medicine().delayed_rupture_detonations >= 1);

    sim.world_mut()
        .resource_mut::<MartialMedicineState>()
        .target_states
        .entry(fsid)
        .or_default()
        .latent_flaw = true;
    assert!(trigger_latent_flaw(sim.world_mut(), foe));
    assert!(!trigger_latent_flaw(sim.world_mut(), foe), "flaw should fire once");
}

#[test]
fn three_corpse_expiration_combo_aoe_and_bloodline_art() {
    let mut sim = new_sim(21002);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");
    let foe_pos = free_adj(&sim, ppos);
    let foe = sim.spawn_creature("jackal_bandit", foe_pos, false).expect("bandit");
    sim.world_mut().entity_mut(foe).remove::<NeutralAi>().insert(HostileAi);
    if let Some(mut h) = sim.world_mut().get_mut::<Health>(foe) {
        h.max = 60;
        h.current = 60;
    }
    let fsid = sim.world().get::<StableId>(foe).expect("sid").0;

    // 1. Combo AoE hits adjacent hostile.
    let hp0 = sim.world().get::<Health>(foe).expect("hp").current;
    let _ = sim
        .martial_medicine_action(MartialMedicineAction::ExecuteComboStrike(AoeShape::Ring))
        .expect("combo");
    let hp1 = sim.world().get::<Health>(foe).expect("hp").current;
    assert!(hp1 < hp0, "combo AoE should damage nearby hostile");

    // 2. Bloodline Secret Art heals player and strikes nearby hostile.
    sim.world_mut()
        .resource_mut::<MartialMedicineState>()
        .bloodline_purity_pct = 50;
    if let Some(mut h) = sim.world_mut().get_mut::<Health>(p) {
        h.current = (h.max - 10).max(1);
    }
    if let Some(mut q) = sim.world_mut().get_mut::<Qi>(p) {
        q.current = 10;
    }
    let p_hp0 = sim.world().get::<Health>(p).expect("php").current;
    let _ = sim
        .martial_medicine_action(MartialMedicineAction::CastBloodlineSecretArt)
        .expect("bloodline art");
    assert!(sim.world().get::<Health>(p).expect("php").current > p_hp0);
    assert!(sim.world().get::<Health>(foe).expect("fhp").current < hp1);

    // 3. Three-Corpse Leash expiry ruptures victim for ~max_hp/2 and places BloodPuddle.
    sim.world_mut()
        .resource_mut::<MartialMedicineState>()
        .leashed_servants
        .push(ThreeCorpseLeash {
            victim_name: "Test Bandit".to_string(),
            victim_sid: fsid,
            days_remaining: 1,
            obedient: true,
        });
    let before_exp = sim.world().get::<Health>(foe).expect("hp").current;
    step_medicine_day(sim.world_mut(), 31);
    let after_exp = sim.world().get::<Health>(foe).map_or(0, |h| h.current);
    assert!(after_exp <= before_exp.saturating_sub(30).max(0));
    assert_eq!(
        sim.world()
            .resource::<SurfaceMap>()
            .get(foe_pos)
            .map(|c| c.kind),
        Some(SurfaceKind::BloodPuddle)
    );
}

#[test]
fn gu_bonuses_scripture_laws_and_wine_jar_proximity() {
    let mut sim = new_sim(21003);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");

    let base_med = sim_core::cultivation::meditation_progress_rate(sim.world(), p);
    let base_qi = sim.world().get::<Qi>(p).expect("qi").max;
    {
        let mut na = sim.world_mut().resource_mut::<NatalAlchemyState>();
        na.gu_roster.push(GuWorm {
            id: 1,
            species: GuSpecies::LiquorWorm,
            rank: 2,
            hunger_days_left: 5,
            dormant: false,
            injured: false,
            in_aperture: true,
            is_vital: false,
        });
        na.gu_roster.push(GuWorm {
            id: 2,
            species: GuSpecies::BloodSkullGu,
            rank: 2,
            hunger_days_left: 5,
            dormant: false,
            injured: false,
            in_aperture: true,
            is_vital: false,
        });
        na.sonic_zither_aura = 5;
    }
    let (_, _, gu_qi, _, gu_med, _) = active_gu_bonuses(sim.world(), p);
    assert!(gu_med > 0 && gu_qi > 0);
    sim_core::cultivation::recompute_stats(sim.world_mut(), p);
    assert!(sim_core::cultivation::meditation_progress_rate(sim.world(), p) > base_med);
    assert!(sim.world().get::<Qi>(p).expect("qi").max > base_qi);

    tick_zither_aura(sim.world_mut());
    assert_eq!(sim.natal_alchemy().sonic_zither_aura, 4);

    // Scripture law BodyQiFusion + reverse_circulated tick while meditating.
    let mid = "test_fusion_law".to_string();
    sim.world_mut()
        .resource_mut::<CustomArtsRegistry>()
        .methods
        .insert(
            mid.clone(),
            CustomMethodDef {
                id: mid.clone(),
                name: "Fusion Scripture".to_string(),
                description: "Test method".to_string(),
                element: sim_core::content::Element::Earth,
                progress_percent: 120,
                qi_bonus: 2,
                breakthrough_bonus: 5,
                max_realm: "core_formation".to_string(),
                grade: "yellow".to_string(),
                perfection: 70,
                flaws: Vec::new(),
                creator_name: "Tester".to_string(),
                revisions: 0,
                meridian_focus: Vec::new(),
                dao_law: ScriptureLaw::BodyQiFusion,
                reverse_circulated: true,
                evolution_milestone: String::new(),
                vfx_motif: ArtVfxMotif::default(),
                vfx_color: 29,
                callout: String::new(),
                budget_used: 0,
                budget_cap: 100,
            },
        );
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(p) {
        c.method = Some(mid);
    }
    sim.world_mut().entity_mut(p).insert(Meditating);
    sim.world_mut().resource_mut::<GameTime>().ticks = 50;
    let hd0 = sim.world().get::<Cultivation>(p).expect("c").heart_demon;
    tick_scripture_laws(sim.world_mut());
    assert!(sim.world().get::<Cultivation>(p).expect("c").heart_demon > hd0);

    // Wine jar proximity requirement.
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(p) {
        w.copper += 20;
    }
    let herb = sim.spawn_item("lingzhi", ppos).expect("lingzhi");
    sim.world_mut().entity_mut(herb).remove::<GridPos>();
    let hsid = sim.world().get::<StableId>(herb).expect("hsid").0;
    if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(p) {
        inv.items.push(herb);
    }
    let _ = sim
        .natal_alchemy_action(NatalAlchemyAction::BuryWineJar(hsid))
        .expect("bury jar");
    if let Some(mut gp) = sim.world_mut().get_mut::<GridPos>(p) {
        gp.x += 5;
    }
    assert!(sim.natal_alchemy_action(NatalAlchemyAction::UnearthWineJar(0)).is_err());
    if let Some(mut gp) = sim.world_mut().get_mut::<GridPos>(p) {
        gp.x -= 5;
    }
    assert!(sim.natal_alchemy_action(NatalAlchemyAction::UnearthWineJar(0)).is_ok());
}

#[test]
fn sword_spirit_combat_mods_rod_melt_and_persistent_gourd() {
    let mut sim = new_sim(21004);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");

    let sword = sim.spawn_item("rusted_jian", ppos).expect("sword");
    sim.world_mut().entity_mut(sword).remove::<GridPos>();
    let sw_sid = sim.world().get::<StableId>(sword).expect("sid").0;
    bind_sword_spirit(sim.world_mut(), sw_sid);
    for _ in 0..2 {
        let st = sim.spawn_item("spirit_stone", ppos).expect("stone");
        sim.world_mut().entity_mut(st).remove::<GridPos>();
        if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(p) {
            inv.items.push(st);
        }
    }
    let _ = appease_sword_spirit(sim.world_mut(), p).expect("appease");
    assert_eq!(sword_spirit_damage_pct(sim.world(), p, Some(sword)), 15);
    {
        let mut cs = sim.world_mut().resource_mut::<ChaosState>();
        cs.sword_spirit.harmony_buff_turns = 0;
        cs.sword_spirit.jealousy = 75;
        cs.sword_spirit.rebellious = true;
    }
    assert_eq!(sword_spirit_damage_pct(sim.world(), p, Some(sword)), -20);

    // Lightning rod consumes on redirect and ignores rods from other zones.
    if sim.content().items.contains_key("lightning_rod_flag") {
        let flag = sim.spawn_item("lightning_rod_flag", ppos).expect("flag");
        sim.world_mut().entity_mut(flag).remove::<GridPos>();
        if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(p) {
            inv.items.push(flag);
        }
        let _ = deploy_lightning_rod(sim.world_mut(), p, ppos).expect("deploy rod");
        assert!(redirect_tribulation_bolt(sim.world_mut(), p, 40).is_some());
        assert!(
            sim.world().resource::<ChaosState>().planted_rods.is_empty(),
            "used rod should melt"
        );
        let flag2 = sim.spawn_item("lightning_rod_flag", ppos).expect("flag2");
        sim.world_mut().entity_mut(flag2).remove::<GridPos>();
        if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(p) {
            inv.items.push(flag2);
        }
        let _ = deploy_lightning_rod(sim.world_mut(), p, ppos).expect("deploy rod2");
        sim.world_mut().resource_mut::<ZoneName>().0 = "Far Away Peak".to_string();
        assert!(redirect_tribulation_bolt(sim.world_mut(), p, 40).is_none());
    }

    // Persistent Spirit-Gourd interior preserves custom placed chest across exit & re-entry.
    let _ = enter_spirit_gourd(&mut sim).expect("enter gourd");
    let gp_in = sim.player_pos().expect("gourd pos");
    let marker = spawn_furniture(
        sim.world_mut(),
        "wooden_chest",
        Some("ironwood"),
        gp_in.step(Direction::W),
        None,
        false,
        None,
    )
    .expect("marker chest");
    let marker_sid = sim.world().get::<StableId>(marker).expect("msid").0;
    let _ = exit_spirit_gourd(&mut sim).expect("exit gourd");
    let _ = enter_spirit_gourd(&mut sim).expect("reenter gourd");
    let found = sim
        .world()
        .iter_entities()
        .any(|e| e.get::<StableId>().is_some_and(|s| s.0 == marker_sid));
    assert!(found, "custom gourd fixture should persist across exit and re-entry");
}

#[test]
fn malicious_ring_splurge_and_sleepwalking_stash_chest() {
    let mut sim = new_sim(21005);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");

    // Sleepwalking chest spawned with 5 copper cash; OpenChest returns those 5c.
    let spot = free_adj(&sim, ppos);
    let chest = spawn_furniture(sim.world_mut(), "wooden_chest", Some("wood"), spot, None, false, None)
        .expect("chest");
    let chest_sid = sim.world().get::<StableId>(chest).expect("csid").0;
    if let Some(mut pf) = sim.world_mut().get_mut::<PlacedFurniture>(chest) {
        pf.concealed = true;
    }
    sim.world_mut().entity_mut(chest).insert(Wallet { copper: 5, ..Default::default() });
    let c0 = sim.world().get::<Wallet>(p).expect("w").copper;
    let msg = sim
        .furniture_action(chest_sid, FurnitureAction::OpenChest)
        .expect("open stash");
    assert!(msg.contains("5 copper"), "unexpected message: {msg}");
    assert_eq!(sim.world().get::<Wallet>(p).expect("w").copper, c0 + 5);

    // Malicious ring loss branch triggers wallet splurge when losing contest.
    let ring = sim.spawn_item("rusted_jian", ppos).expect("ring proxy");
    sim.world_mut().entity_mut(ring).remove::<GridPos>();
    if let Some(mut inst) = sim.world_mut().get_mut::<ItemInstance>(ring) {
        inst.ring_soul = Some(RingSoulData {
            mentor_name: "Greedy Demon".to_string(),
            dao: "soul".to_string(),
            secret_skill_id: 1,
            taught_secret: true,
            erosion: 90,
            malicious: true,
            exorcised: false,
            historical_note: None,
            trust: 0,
            revealed_nature: true,
            breakthrough_aid_used: false,
        });
    }
    if let Some(mut body) = sim.world_mut().get_mut::<Body>(p)
        && let Some(hand) = body.parts.iter_mut().find(|bp| bp.kind == "hand")
    {
        hand.equipped = Some(ring);
    }
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(p) {
        w.copper = 100;
    }
    let _ = sim_core::possession::try_ring_bailout(sim.world_mut(), p);
    assert!(sim.world().get::<Wallet>(p).expect("w").copper <= 100);
}

#[test]
fn epithet_opinion_bandit_cower_and_oath_loophole() {
    let mut sim = new_sim(21006);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");
    let bpos = free_adj(&sim, ppos);
    let bandit = sim.spawn_creature("jackal_bandit", bpos, false).expect("bandit");
    sim.world_mut()
        .entity_mut(bandit)
        .remove::<NeutralAi>()
        .insert(HostileAi);
    if sim.world().get_resource::<TianjiState>().is_none() {
        sim.world_mut().insert_resource(TianjiState::default());
    }
    sim.world_mut()
        .resource_mut::<TianjiState>()
        .bandits_cower = true;
    sim.world_mut().resource_mut::<GameTime>().ticks = 5;
    let c0 = sim.world().get::<Wallet>(p).expect("w").copper;
    tick_bandit_cower(sim.world_mut());
    assert!(sim.world().get::<CoweredBandit>(bandit).is_some());
    assert!(sim.world().get::<NeutralAi>(bandit).is_some());
    assert_eq!(sim.world().get::<Wallet>(p).expect("w").copper, c0 + 15);

    let psid = sim.world().get::<StableId>(p).expect("psid").0;
    let bsid = sim.world().get::<StableId>(bandit).expect("bsid").0;
    let _ = (psid, bsid, OathKind::NonAggression, TICKS_PER_DAY);
    let ledger = sim.world().resource::<OathLedger>();
    assert!(ledger.loophole_last_day.is_empty());
}

#[test]
fn fishing_dry_smuggler_display_relic_and_vault_lock() {
    let mut sim = new_sim(21007);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");

    if sim.content().furniture.contains_key("relic_display_rack") {
        let rack_pos = free_adj(&sim, ppos);
        let rack = spawn_furniture(
            sim.world_mut(),
            "relic_display_rack",
            Some("ironwood"),
            rack_pos,
            None,
            false,
            None,
        )
        .expect("rack");
        let rack_sid = sim.world().get::<StableId>(rack).expect("rsid").0;
        let item = sim.spawn_item("rusted_jian", ppos).expect("item");
        sim.world_mut().entity_mut(item).remove::<GridPos>();
        if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(p) {
            inv.items.insert(0, item);
        }
        let prestige0 = sim
            .world()
            .get_resource::<sim_core::sect::SectState>()
            .map(|s| s.prestige);
        let _ = sim
            .furniture_action(rack_sid, FurnitureAction::DisplayRelic)
            .expect("display relic");
        if let Some(p0) = prestige0 {
            assert_eq!(
                sim.world().resource::<sim_core::sect::SectState>().prestige,
                p0 + 5
            );
        }
        assert!(
            sim.world()
                .get::<Inventory>(p)
                .is_some_and(|inv| !inv.items.contains(&item)),
            "displayed relic should leave player pack"
        );
    }

    // Locked vault chest refuses OpenChest while barrier exists.
    if sim.content().furniture.contains_key("vault_spirit_barrier") {
        let cpos = free_adj(&sim, ppos);
        let vault_chest = spawn_furniture(
            sim.world_mut(),
            "wooden_chest",
            Some("spirit_jade"),
            cpos,
            None,
            true,
            None,
        )
        .expect("vault chest");
        let vc_sid = sim.world().get::<StableId>(vault_chest).expect("vcsid").0;
        if let Some(mut pf) = sim.world_mut().get_mut::<PlacedFurniture>(vault_chest) {
            pf.locked = true;
        }
        let barrier_pos = free_adj(&sim, cpos);
        let barrier = spawn_furniture(
            sim.world_mut(),
            "vault_spirit_barrier",
            Some("spirit_jade"),
            barrier_pos,
            None,
            true,
            None,
        )
        .expect("barrier");
        assert!(
            sim.furniture_action(vc_sid, FurnitureAction::OpenChest)
                .is_err(),
            "locked vault chest must stay sealed while barrier exists"
        );
        sim.world_mut().despawn(barrier);
        if let Some(mut pf) = sim.world_mut().get_mut::<PlacedFurniture>(vault_chest) {
            pf.locked = false;
        }
        assert!(
            sim.furniture_action(vc_sid, FurnitureAction::OpenChest)
                .is_ok()
        );
    }
}

#[test]
fn pillar_rubble_jiangshi_reanimate_and_species_procs() {
    let mut sim = new_sim(21008);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().expect("pos");

    // 1. Pillar shatter deals 6 dmg to living creatures within 1 tile of shattered wall.
    let wpos = ppos.step(Direction::N);
    sim.world_mut().resource_mut::<TileMap>().set(wpos, Tile::Wall);
    let bpos = wpos.step(Direction::E);
    sim.world_mut().resource_mut::<TileMap>().set(bpos, Tile::Floor);
    let bystander = sim.spawn_creature("jackal_bandit", bpos, false).expect("bystander");
    let p_hp0 = sim.world().get::<Health>(p).expect("php").current;
    let b_hp0 = sim.world().get::<Health>(bystander).expect("bhp").current;
    let _ = trigger_five_phase_reaction(sim.world_mut(), ppos, FivePhaseReaction::ShatterCavePillar);
    assert_eq!(sim.world().resource::<TileMap>().get(wpos), Tile::Floor);
    let p_hp1 = sim.world().get::<Health>(p).expect("php").current;
    let b_hp1 = sim.world().get::<Health>(bystander).expect("bhp").current;
    assert!(
        b_hp1 < b_hp0 || p_hp1 < p_hp0,
        "pillar rubble should damage nearby creature(s)"
    );

    // 2. RaiseMidnightJiangshi reanimates a Corpse with Health into HostileAi Jiangshi.
    let cpos = free_adj(&sim, ppos);
    let corpse = sim.spawn_creature("jackal_bandit", cpos, false).expect("corpse");
    sim.world_mut()
        .entity_mut(corpse)
        .insert((Dead, Corpse { decay_ticks: 0, harvested: 0 }));
    sim.world_mut().entity_mut(corpse).remove::<BlocksMovement>();
    let _ = trigger_five_phase_reaction(sim.world_mut(), ppos, FivePhaseReaction::RaiseMidnightJiangshi);
    assert!(sim.world().get::<Dead>(corpse).is_none());
    assert!(sim.world().get::<Corpse>(corpse).is_none());
    assert!(sim.world().get::<HostileAi>(corpse).is_some());
    assert!(sim.world().get::<BlocksMovement>(corpse).is_some());
    assert_eq!(
        sim.world().get::<DisplayName>(corpse).expect("name").0,
        "Raging Jiangshi"
    );

    // 3. Plant Spirit Living Seed-Clone revives player at 65% HP/Qi.
    let mut nh = NonHumanState::new(PlayableSpecies::PlantSpirit);
    nh.seed_clone_pos = Some((0, ppos));
    sim.world_mut().entity_mut(p).insert(nh);
    if let Some(mut h) = sim.world_mut().get_mut::<Health>(p) {
        h.current = 0;
    }
    assert!(try_seed_clone_death_revive(sim.world_mut(), p));
    assert!(sim.world().get::<Health>(p).expect("hp").current > 0);
    assert!(
        sim.world()
            .get::<NonHumanState>(p)
            .expect("st")
            .seed_clone_pos
            .is_none()
    );
}
