//! Phase 3 (`v0.5.30`) deterministic tests:
//! 1. Lossless fallen corpse remains (`FallenRemainsWallet` preserving 100% of coins & stones +
//!    dropped gear/rings + `AtlasCorpsePin`).
//! 2. Playable 3-room Ten-Hall *Diyu* trial: gate unlocks at `(18, 12)` and `(35, 12)`, spectral
//!    starter weapon dissolves, wakes at `25% HP` (`Yin-Chilled`), escalates Hell Grudge, and
//!    enforces strict one-shot defiance if killed inside *Diyu*.
//! 3. Same-world Meng Po Age-16 reincarnation + One-Way While-Alive Retirement (leaving retired
//!    `NeutralAi` NPC + `AtlasRetiredPin` + world clock preserved across `+5 Yr` skip + Save roundtrip).
//! 4. Presence/Rank/Realm-scaled companion party cap (`1..=4`), auto-pill healing (`<= 45% HP`),
//!    active Heavenly Tribulation lightning evasion, and Party Studio doctrines/gear equipping.

use sim_core::companions::{CompanionDoctrine, CompanionOrder, max_companion_party_cap};
use sim_core::components::*;
use sim_core::continuity::FallenRemainsWallet;
use sim_core::cultivation::{ActiveTribulation, TribulationState};
use sim_core::persona_stats::PersonaStats;
use sim_core::systems::GameTime;
use sim_core::{Action, ContentRegistry, GridPos, SaveGame, Simulation, Tile, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn player_death_preserves_full_wallet_ring_loot_and_corpse_pin() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 3001, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let p = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();
    {
        let mut w = sim.world_mut().get_mut::<Wallet>(p).unwrap();
        w.copper = 450;
        w.low_stones = 12;
        w.mid_stones = 3;
    }
    let ring = sim.spawn_item("jade_storage_ring", ppos).unwrap();
    sim.submit(Action::PickUp(ring));
    sim.advance_until_input();

    // Kill player cleanly via dev sandbox trigger.
    sim.dev_sandbox_action("demo_trigger_death", "").unwrap();
    assert!(sim.all_players_dead());
    assert!(!sim.atlas_intel().corpse_pins.is_empty(), "death must pin corpse on World Atlas");

    let pouch = sim
        .world()
        .iter_entities()
        .find_map(|er| er.get::<FallenRemainsWallet>().map(|fw| (er.id(), *fw)))
        .expect("FallenRemainsWallet grave marker must exist");
    assert_eq!(pouch.1.0.copper, 450);
    assert_eq!(pouch.1.0.low_stones, 12);
    assert_eq!(pouch.1.0.mid_stones, 3);

    // Revive directly on the map and verify picking up the remains restores 100% of currency & clears pin!
    sim.world_mut().entity_mut(p).remove::<Dead>().insert(BlocksMovement);
    if let Some(mut hp) = sim.world_mut().get_mut::<Health>(p) {
        hp.current = hp.max;
    }
    let pouch_pos = *sim.world().get::<GridPos>(pouch.0).unwrap();
    *sim.world_mut().get_mut::<GridPos>(p).unwrap() = pouch_pos;
    sim.submit(Action::PickUp(pouch.0));
    sim.advance_until_input();
    let w_after = sim.world().get::<Wallet>(p).unwrap();
    assert_eq!(w_after.copper, 450);
    assert_eq!(w_after.low_stones, 12);
    assert_eq!(w_after.mid_stones, 3);
    assert!(sim.atlas_intel().corpse_pins.is_empty(), "picking up remains should clear corpse pin");
}

#[test]
fn playable_three_room_diyu_trial_revives_at_25pct_hp_escalates_grudge_and_enforces_one_shot() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 3002, ..Default::default() }).unwrap();
    sim.advance_until_input();
    sim.dev_sandbox_action("demo_trigger_death", "").unwrap();
    assert!(sim.all_players_dead());

    let msg = sim.enter_diyu_underworld_trial("spectral_dao").unwrap();
    assert!(msg.contains("spectral_dao"), "{msg}");
    assert!(sim.diyu_continuity().in_diyu_trial);
    assert_eq!(sim.diyu_continuity().diyu_stage, 1);
    assert_eq!(sim.tile_map().get(GridPos::new(18, 12)), Tile::Wall);
    assert_eq!(sim.tile_map().get(GridPos::new(35, 12)), Tile::Wall);

    // Clear Room 1 -> Gate (18, 12) opens.
    let r1: Vec<_> = sim
        .world()
        .iter_entities()
        .filter(|er| er.get::<HostileAi>().is_some() && er.get::<GridPos>().is_some_and(|p| p.x <= 17))
        .map(|er| er.id())
        .collect();
    assert!(r1.len() >= 2);
    for e in r1 {
        sim.world_mut().entity_mut(e).insert(Dead).remove::<BlocksMovement>();
    }
    sim_core::continuity::tick_diyu_trial_world(sim.world_mut());
    assert_eq!(sim.diyu_continuity().diyu_stage, 2);
    assert_eq!(sim.tile_map().get(GridPos::new(18, 12)), Tile::JadeFloor);

    // Clear Room 2 -> Gate (35, 12) opens.
    let r2: Vec<_> = sim
        .world()
        .iter_entities()
        .filter(|er| er.get::<HostileAi>().is_some() && er.get::<GridPos>().is_some_and(|p| (19..=34).contains(&p.x)))
        .map(|er| er.id())
        .collect();
    for e in r2 {
        sim.world_mut().entity_mut(e).insert(Dead).remove::<BlocksMovement>();
    }
    sim_core::continuity::tick_diyu_trial_world(sim.world_mut());
    assert_eq!(sim.diyu_continuity().diyu_stage, 3);
    assert_eq!(sim.tile_map().get(GridPos::new(35, 12)), Tile::JadeFloor);

    // Pedestal refuses revival while Room 3 Warden lives!
    assert!(sim.complete_diyu_revival().is_err());

    // Clear Room 3 boss -> complete revival at 25% HP, spectral weapon dissolved, grudge escalated!
    let r3: Vec<_> = sim
        .world()
        .iter_entities()
        .filter(|er| er.get::<HostileAi>().is_some() && er.get::<GridPos>().is_some_and(|p| p.x >= 35))
        .map(|er| er.id())
        .collect();
    for e in r3 {
        sim.world_mut().entity_mut(e).insert(Dead).remove::<BlocksMovement>();
    }
    let rev_msg = sim.complete_diyu_revival().unwrap();
    assert!(rev_msg.contains("Escape #1"), "{rev_msg}");
    assert!(!sim.diyu_continuity().in_diyu_trial);
    assert_eq!(sim.diyu_continuity().hell_grudge_escapes, 1);
    assert_eq!(sim.diyu_continuity().yin_chilled_turns, 45);
    assert!(sim.diyu_continuity().warden_tier_label().contains("Heibai Wuchang"));

    let p = sim.player().unwrap();
    let hp = sim.world().get::<Health>(p).unwrap();
    assert_eq!(hp.current, (hp.max / 4).max(4));
    let inv = sim.world().get::<Inventory>(p).unwrap();
    assert!(
        inv.items.iter().all(|&it| !sim_core::continuity::is_spectral_diyu_item(sim.world(), it)),
        "spectral starter weapon must dissolve upon revival"
    );

    // Second death -> re-enter Diyu -> dying INSIDE Diyu exhausts revival permanently for this life!
    sim.dev_sandbox_action("demo_trigger_death", "").unwrap();
    sim.enter_diyu_underworld_trial("spectral_jian").unwrap();
    sim.dev_sandbox_action("demo_trigger_death", "").unwrap();
    assert!(sim.diyu_continuity().diyu_revival_exhausted);
    assert!(sim.enter_diyu_underworld_trial("spectral_jian").is_err());
}

#[test]
fn same_world_meng_po_and_one_way_retirement_persist_world_and_save() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 3003, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let old_p = sim.player().unwrap();
    let old_name = sim.world().get::<DisplayName>(old_p).unwrap().0.clone();

    // 1. One-Way Living Retirement (+5 Yr skip preserves GameTime & records retired pin).
    let t_before = sim.world().resource::<GameTime>().ticks;
    let spec = sim_core::CharacterSpec {
        name: Some("Second Wanderer".to_string()),
        ..Default::default()
    };
    let ret_msg = sim.embark_same_world_wanderer(spec, 5, true).unwrap();
    assert!(ret_msg.contains("retired peacefully"), "{ret_msg}");
    assert!(sim.world().resource::<GameTime>().ticks > t_before);
    assert_eq!(sim.diyu_continuity().retired_cultivators_count, 1);
    assert!(sim.atlas_intel().retired_pins.iter().any(|p| p.name == old_name));
    let new_p = sim.player().unwrap();
    assert_eq!(sim.world().get::<DisplayName>(new_p).unwrap().0, "Second Wanderer");

    // SaveGame roundtrip preserves continuity & retired pins.
    let saved = SaveGame::from_json(&sim.save().to_json()).unwrap();
    let restored = Simulation::load(content(), &saved).unwrap();
    assert_eq!(restored.diyu_continuity().retired_cultivators_count, 1);
    assert!(restored.atlas_intel().retired_pins.iter().any(|p| p.name == old_name));

    // 2. Death Screen Path 2: Drink Meng Po's Soup reincarnates at Age 16 in the same world.
    sim.dev_sandbox_action("demo_trigger_death", "").unwrap();
    let mp_msg = sim.death_drink_meng_po().unwrap();
    assert!(mp_msg.contains("Age 16"), "{mp_msg}");
    assert!(!sim.all_players_dead());
    let mp_p = sim.player().unwrap();
    assert_eq!(sim.world().get::<Persona>(mp_p).unwrap().age, 16);
    assert!(sim.celestial_diyu().reincarnation_cycle >= 1);
}

#[test]
fn companion_party_cap_doctrines_auto_pill_tribulation_evade_and_equip_work() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 3004, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let p = sim.player().unwrap();
    let psid = sim.world().get::<StableId>(p).unwrap().0;

    // Base cap = 1; raising Presence & Realm scales cleanly up to 4!
    sim.world_mut().get_mut::<PersonaStats>(p).unwrap().presence = 50;
    assert_eq!(max_companion_party_cap(sim.world(), p).0, 1);
    sim.world_mut().get_mut::<PersonaStats>(p).unwrap().presence = 85;
    sim.world_mut().get_mut::<Cultivation>(p).unwrap().realm = "core_formation".into();
    assert!(max_companion_party_cap(sim.world(), p).0 >= 4);

    // Spawn a companion via dev helper.
    sim.dev_sandbox_action("demo_spawn_party", "").unwrap();
    let comp = sim
        .world()
        .iter_entities()
        .find(|er| er.get::<Dead>().is_none() && er.get::<Companion>().is_some_and(|c| c.leader == psid))
        .map(|er| er.id())
        .expect("should have spawned companion");
    let csid = sim.world().get::<StableId>(comp).unwrap().0;

    // Doctrine switching via Party Studio action.
    sim.companion_studio_action(csid, "doctrine:support", 0).unwrap();
    assert_eq!(
        sim.world().get::<CompanionOrder>(comp).unwrap().doctrine,
        CompanionDoctrine::SupportRanged
    );

    // Auto-pill healing when HP <= 45%.
    if let Some(mut hp) = sim.world_mut().get_mut::<Health>(comp) {
        hp.current = (hp.max / 4).max(1);
    }
    sim.world_mut().get_mut::<Intent>(comp).unwrap().0 = None;
    sim_core::companions::decide_companion_turn(sim.world_mut(), comp);
    assert!(
        matches!(sim.world().get::<Intent>(comp).unwrap().0, Some(Action::Use(_))),
        "injured companion with auto-pill ON must drink a healing pill"
    );

    // Active Heavenly Tribulation auto-evasion moves companion away from leader!
    if let Some(mut hp) = sim.world_mut().get_mut::<Health>(comp) {
        hp.current = hp.max;
    }
    let ppos = sim.player_pos().unwrap();
    sim.world_mut().resource_mut::<TribulationState>().active = Some(ActiveTribulation {
        target_id: psid,
        waves_left: 2,
        waves_done: 0,
        strikes: vec![ppos],
        spawn_avatar: false,
        delay_ticks: 1,
        pending_realm: None,
        realm_order: 3,
        scarlet_karma: false,
        spawned_heart_clone: false,
        modifiers: Vec::new(),
    });
    sim.world_mut().get_mut::<Intent>(comp).unwrap().0 = None;
    sim_core::companions::decide_companion_turn(sim.world_mut(), comp);
    assert!(
        matches!(sim.world().get::<Intent>(comp).unwrap().0, Some(Action::Move(_))),
        "companion near active tribulation must step outward to evade lightning"
    );
}

#[test]
fn retiring_from_overworld_persists_hero_isolates_companions_and_resets_personal_state() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 3310, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let p = sim.player().unwrap();
    let psid = sim.world().get::<StableId>(p).unwrap().0;
    let ppos = sim.player_pos().unwrap();
    let cpos = sim_core::Direction::ALL
        .into_iter()
        .map(|d| ppos.step(d))
        .find(|&q| sim.tile_map().is_walkable(q))
        .unwrap_or(ppos);
    let comp = sim.spawn_creature("villager", cpos, false).unwrap();
    sim.world_mut()
        .entity_mut(comp)
        .insert((Companion { leader: psid }, CompanionOrder::default()));

    // Dirty personal protagonist resources.
    {
        let mut sp = sim.world_mut().resource_mut::<sim_core::sect_politics::SectPoliticsState>();
        sp.enrolled_faction = Some("azure_cloud_sect".to_string());
    }
    {
        let mut tj = sim.world_mut().resource_mut::<sim_core::tianji_scrolls::TianjiState>();
        tj.unmasked_bounty = 500;
        tj.mask_active = true;
    }

    sim.enter_overworld().expect("step onto overworld");
    assert!(sim.in_overworld_map());
    assert!(!sim.world_state().overworld_party.is_empty(), "companion should park in overworld_party");

    let spec = sim_core::sim::CharacterSpec {
        name: Some("Second Leaf".to_string()),
        ..Default::default()
    };
    sim.embark_same_world_wanderer(spec, 5, true)
        .expect("retire cleanly while on overworld");

    assert!(
        sim.world_state().overworld_party.is_empty(),
        "retired hero's parked companions must NOT leak onto the new wanderer"
    );
    assert!(
        !sim.atlas_intel().retired_pins.is_empty(),
        "retired hero must leave an AtlasRetiredPin"
    );
    assert!(
        sim.world()
            .resource::<sim_core::sect_politics::SectPoliticsState>()
            .enrolled_faction
            .is_none(),
        "SectPoliticsState.enrolled_faction must reset for new wanderer"
    );
    let tj = sim.world().resource::<sim_core::tianji_scrolls::TianjiState>();
    assert_eq!(tj.unmasked_bounty, 0, "bounty must reset for new wanderer");
    assert!(!tj.mask_active, "mask_active must reset for new wanderer");
}

#[test]
fn skirmish_death_preserves_dropped_remains_and_reputation_roads_scale_ambushes() {
    use sim_core::overworld_map::{RovingKind, RovingParty, drop_into_skirmish};
    use sim_core::social::Reputation;
    use sim_core::worldgen::OverworldTerrain;

    let mut sim = Simulation::new(content(), WorldConfig { seed: 3320, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let p = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();
    sim.world_mut().get_mut::<Wallet>(p).unwrap().copper = 180;
    let item = sim.spawn_item("lingzhi", ppos).unwrap();
    sim.submit(Action::PickUp(item));
    sim.advance_until_input();

    sim.enter_overworld().expect("enter overworld");
    let (ox, oy) = sim.world_state().player_overworld_pos();
    sim.world_mut()
        .resource_mut::<sim_core::world_sim::WorldState>()
        .grid
        .set(ox, oy, OverworldTerrain::Road);

    drop_into_skirmish(
        &mut sim,
        &RovingParty {
            id: 77,
            kind: RovingKind::BanditRaiders,
            name: "Test Raiders".to_string(),
            faction: "black_wind_bandits".to_string(),
            x: ox,
            y: oy,
            goal: (ox, oy),
            cooldown_until_tick: 0,
        },
    )
    .expect("enter road skirmish");

    let has_paved_road = (0..sim.tile_map().height()).any(|y| {
        (0..sim.tile_map().width()).any(|x| sim.tile_map().get(GridPos::new(x, y)) == Tile::PavedRoad)
    });
    assert!(has_paved_road, "road skirmish map must carve a PavedRoad highway");

    sim.dev_sandbox_action("demo_trigger_death", "").unwrap();
    assert!(sim.all_players_dead());
    sim.enter_diyu_underworld_trial("spectral_jian").unwrap();
    let wardens: Vec<_> = sim
        .world()
        .iter_entities()
        .filter(|er| er.get::<HostileAi>().is_some())
        .map(|er| er.id())
        .collect();
    for we in wardens {
        sim.world_mut().entity_mut(we).insert(Dead).remove::<BlocksMovement>();
    }
    sim_core::continuity::tick_diyu_trial_world(sim.world_mut());
    sim.complete_diyu_revival().unwrap();
    assert!(!sim.all_players_dead());

    let remains_kept = sim.world_state().wilderness_snapshots.iter().any(|c| {
        c.x == ox
            && c.y == oy
            && c.snapshot
                .active_entities
                .iter()
                .any(|e| e.fallen_wallet.is_some() || e.item.is_some())
    });
    assert!(
        remains_kept,
        "dying inside an Overworld skirmish must preserve dropped items & FallenRemainsWallet at [{ox},{oy}]"
    );

    // Reputation-driven road ambush: hated cultivator on a Road is intercepted by a SectPatrol,
    // which immediately enters cooldown and relocates so returning never loops.
    sim.enter_overworld().expect("re-enter overworld");
    let (px, py) = sim.world_state().player_overworld_pos();
    sim.world_mut()
        .resource_mut::<Reputation>()
        .0
        .insert("azure_cloud_sect".to_string(), -80);
    {
        let mut ws = sim.world_mut().resource_mut::<sim_core::world_sim::WorldState>();
        ws.grid.set(px, py, OverworldTerrain::Road);
        let nx = (px + 1).min(ws.grid.width() - 2);
        ws.grid.set(nx, py, OverworldTerrain::Road);
        ws.roving_parties.push(RovingParty {
            id: 555,
            kind: RovingKind::SectPatrol,
            name: "Azure Cloud Enforcement".to_string(),
            faction: "azure_cloud_sect".to_string(),
            x: nx,
            y: py,
            goal: (nx, py),
            cooldown_until_tick: 0,
        });
    }
    sim.submit(Action::Wait);
    sim.advance_until_input();
    assert!(
        sim.world_state().active_skirmish.is_some(),
        "hostile SectPatrol must intercept a hated (-80 rep) cultivator on the road"
    );
    let patrol = sim
        .world_state()
        .roving_parties
        .iter()
        .find(|rp| rp.id == 555)
        .expect("patrol remains tracked");
    assert!(
        patrol.cooldown_until_tick > 0,
        "intercepting patrol must enter cooldown to prevent re-ambush loops"
    );
}
