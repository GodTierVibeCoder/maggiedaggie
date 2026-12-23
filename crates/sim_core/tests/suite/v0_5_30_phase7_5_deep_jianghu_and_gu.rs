//! Phase 7.5 (`v0.5.30`) integration tests:
//! - No infinite `wild_spirit_moss` in the 3-slot Cauldron or notebook re-brew
//! - Gu worm lifecycle: jar gate, refine, bind vital, auto-eat, starvation dormancy,
//!   failed high-rank fusion injuring Vital Gu, Spring Autumn Cicada lethal reversal, save/load parity
//! - High-tier quenching crack/downgrade display and `spirit_iron_ore` repair
//! - Dianxue `Yongquan Root` blocking `Action::Move`
//! - Three-tier disguise lock and Tier 2 Porcelain Fox Mask cracking on heavy hit
//! - Timed `mijing_palace` Atlas pin and night-only Ghost Market

use sim_core::components::{Dead, Health, Inventory, ItemInstance, ItemKind, StableId, Wallet};
use sim_core::gu_worms::{GU_HUNGER_DAYS, GuAction, GuSpecies, GuWorm, step_gu_day, try_spring_autumn_cicada_revive};
use sim_core::items::display_name;
use sim_core::martial_medicine::MartialMedicineState;
use sim_core::natal_alchemy::{CauldronFire, NatalAlchemyAction, NatalAlchemyState, QuenchMedium};
use sim_core::systems::{GameTime, TimeOfDay};
use sim_core::tianji_scrolls::{DisguiseTier, TianjiAction, disguise_tier_for, on_wearer_heavy_hit};
use sim_core::world_sim::{SiteKind, WorldState};
use sim_core::{Action, ContentRegistry, Direction, GridPos, SaveGame, Simulation, TileMap, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn new_sim(seed: u64) -> Simulation {
    let map = TileMap::from_ascii(&[
        "################",
        "#..............#",
        "#..............#",
        "#..............#",
        "#..............#",
        "#..............#",
        "################",
    ]);
    let mut sim = Simulation::with_map(content(), seed, "weeping_jade_caverns", map).unwrap();
    let _ = sim.spawn_creature("wanderer", GridPos::new(4, 3), true).unwrap();
    sim.advance_until_input();
    sim
}

fn give_item(sim: &mut Simulation, kind: &str) -> u64 {
    let player = sim.player().unwrap();
    let ent = sim.spawn_item(kind, GridPos::new(4, 3)).unwrap();
    sim.world_mut().entity_mut(ent).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(ent);
    sim.world().get::<StableId>(ent).unwrap().0
}

fn count_item(sim: &mut Simulation, kind: &str) -> usize {
    let player = sim.player().unwrap();
    sim.world()
        .get::<Inventory>(player)
        .map_or(0, |inv| {
            inv.items
                .iter()
                .filter(|&&e| sim.world().get::<ItemKind>(e).is_some_and(|k| k.0 == kind))
                .count()
        })
}

#[test]
fn cauldron_never_conjures_free_wild_spirit_moss() {
    let mut sim = new_sim(7501);
    let empty_res = sim.natal_alchemy_action(NatalAlchemyAction::BrewThreeSlotCauldron {
        slots: [0, 0, 0],
        fire: CauldronFire::SteadyFlame,
    });
    assert!(empty_res.is_err(), "empty cauldron must not conjure wild_spirit_moss");

    let s1 = give_item(&mut sim, "lingzhi");
    let one_res = sim.natal_alchemy_action(NatalAlchemyAction::BrewThreeSlotCauldron {
        slots: [s1, 0, 0],
        fire: CauldronFire::SteadyFlame,
    });
    assert!(one_res.is_err(), "single reagent must not conjure a free second slot");

    let s2 = give_item(&mut sim, "wild_spirit_moss");
    let ok_msg = sim
        .natal_alchemy_action(NatalAlchemyAction::BrewThreeSlotCauldron {
            slots: [s1, s2, 0],
            fire: CauldronFire::SteadyFlame,
        })
        .expect("real lingzhi + wild_spirit_moss brew should succeed");
    assert!(!ok_msg.is_empty());
    assert_eq!(count_item(&mut sim, "lingzhi"), 0, "lingzhi must be consumed");
    assert_eq!(count_item(&mut sim, "wild_spirit_moss"), 0, "wild_spirit_moss must be consumed");
    assert!(!sim.natal_alchemy().notebook.is_empty(), "successful brew should record notebook entry");

    // Re-brew without carried moss must fail.
    let rebrew_fail = sim.natal_alchemy_action(NatalAlchemyAction::RebrewNotebookFormula(0));
    assert!(rebrew_fail.is_err(), "re-brew without carried moss must fail");

    // Re-brew with real carried reagents must succeed and consume them.
    let _ = give_item(&mut sim, "lingzhi");
    let _ = give_item(&mut sim, "wild_spirit_moss");
    let _ = sim
        .natal_alchemy_action(NatalAlchemyAction::RebrewNotebookFormula(0))
        .expect("re-brew with real moss should succeed");
    assert_eq!(count_item(&mut sim, "lingzhi"), 0);
    assert_eq!(count_item(&mut sim, "wild_spirit_moss"), 0);
}

#[test]
fn gu_lifecycle_auto_eat_vital_injury_cicada_and_save_parity() {
    let mut sim = new_sim(7502);
    let player = sim.player().unwrap();

    // Without Gu jar, refinement is rejected.
    let r1 = give_item(&mut sim, "aged_spirit_wine");
    let r2 = give_item(&mut sim, "wild_spirit_moss");
    assert!(
        sim.gu_action(GuAction::RefineNewGu { r1_sid: r1, r2_sid: r2 }).is_err(),
        "refining Gu must require hundred_venom_gu_jar"
    );

    // Give Gu jar and refine two real Gu worms.
    let _ = give_item(&mut sim, "hundred_venom_gu_jar");
    let _ = sim
        .gu_action(GuAction::RefineNewGu { r1_sid: r1, r2_sid: r2 })
        .expect("refine Gu #1");
    let r3 = give_item(&mut sim, "aged_spirit_wine");
    let r4 = give_item(&mut sim, "wild_spirit_moss");
    let _ = sim
        .gu_action(GuAction::RefineNewGu { r1_sid: r3, r2_sid: r4 })
        .expect("refine Gu #2");
    assert_eq!(sim.natal_alchemy().gu_roster.len(), 2);

    let gu1_id = sim.natal_alchemy().gu_roster[0].id;
    let _ = sim.gu_action(GuAction::BindVitalGu(gu1_id)).expect("bind vital");
    assert!(sim.natal_alchemy().gu_roster[0].is_vital);

    // Auto-eat from unlocked inventory when hunger reaches 1.
    let _ = give_item(&mut sim, "wild_spirit_moss");
    sim.world_mut().resource_mut::<NatalAlchemyState>().gu_roster[0].hunger_days_left = 1;
    step_gu_day(sim.world_mut(), 2);
    assert_eq!(sim.natal_alchemy().gu_roster[0].hunger_days_left, GU_HUNGER_DAYS);
    assert!(!sim.natal_alchemy().gu_roster[0].dormant);
    assert_eq!(count_item(&mut sim, "wild_spirit_moss"), 0, "auto-eat should consume 1 matching diet item");

    // Starvation dormancy when no matching diet item remains.
    sim.world_mut().resource_mut::<NatalAlchemyState>().gu_roster[0].hunger_days_left = 1;
    step_gu_day(sim.world_mut(), 3);
    assert!(sim.natal_alchemy().gu_roster[0].dormant, "hungry Gu with no food should go dormant");

    // Force a deterministic failed Rank 4 fusion on Vital Gu.
    let seed = sim.seed();
    let (fail_a, fail_b) = (100u32..200u32)
        .find_map(|a| {
            let b = a + 1;
            let roll = sim_core::rng::splitmix64(
                seed ^ (a as u64).wrapping_mul(31) ^ (b as u64).wrapping_mul(17) ^ 4u64,
            ) % 100;
            if roll >= 28 { Some((a, b)) } else { None }
        })
        .expect("must find deterministic failing fusion pair");
    {
        let mut na = sim.world_mut().resource_mut::<NatalAlchemyState>();
        na.gu_roster = vec![
            GuWorm {
                id: fail_a,
                species: GuSpecies::LiquorWorm,
                rank: 4,
                hunger_days_left: 20,
                dormant: false,
                injured: false,
                in_aperture: true,
                is_vital: true,
            },
            GuWorm {
                id: fail_b,
                species: GuSpecies::LiquorWorm,
                rank: 4,
                hunger_days_left: 20,
                dormant: false,
                injured: false,
                in_aperture: false,
                is_vital: false,
            },
        ];
    }
    let fuse_msg = sim
        .gu_action(GuAction::FuseGuRank {
            gu_id_a: fail_a,
            gu_id_b: fail_b,
            catalyst_sid: 0,
        })
        .expect("fusion call should return failure message instead of Err");
    assert!(fuse_msg.contains("survived injured"), "got: {fuse_msg}");
    assert_eq!(sim.natal_alchemy().gu_roster.len(), 1, "secondary Gu should perish");
    let vital_after = &sim.natal_alchemy().gu_roster[0];
    assert_eq!(vital_after.id, fail_a);
    assert!(vital_after.injured && vital_after.dormant);

    // Rank 5 Spring Autumn Cicada reverses a lethal blow.
    sim.world_mut().resource_mut::<NatalAlchemyState>().gu_roster.push(GuWorm {
        id: 900,
        species: GuSpecies::SpringAutumnCicada,
        rank: 5,
        hunger_days_left: 20,
        dormant: false,
        injured: false,
        in_aperture: true,
        is_vital: false,
    });
    if let Some(mut h) = sim.world_mut().get_mut::<Health>(player) {
        h.current = 0;
    }
    assert!(try_spring_autumn_cicada_revive(sim.world_mut(), player));
    assert!(sim.world().get::<Dead>(player).is_none());
    assert!(sim.world().get::<Health>(player).unwrap().current >= 5);
    let cicada = sim.natal_alchemy().gu_roster.iter().find(|g| g.id == 900).unwrap();
    assert!(cicada.dormant && cicada.injured);

    // Save/load preserves gu_roster identically.
    let saved_json = sim.save().to_json();
    let loaded = Simulation::load(content(), &SaveGame::from_json(&saved_json).unwrap()).unwrap();
    assert_eq!(loaded.natal_alchemy().gu_roster, sim.natal_alchemy().gu_roster);
}

#[test]
fn quench_crack_downgrade_and_ore_repair() {
    let mut sim = new_sim(7503);
    let sword_sid = give_item(&mut sim, "spirit_iron_jian");
    let sword_e = sim
        .world()
        .iter_entities()
        .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == sword_sid))
        .unwrap()
        .id();
    {
        let mut inst = sim.world_mut().get_mut::<ItemInstance>(sword_e).unwrap();
        inst.refinement = 5;
        inst.cracked = true;
    }
    assert!(
        display_name(sim.world(), sword_e).contains("[Cracked]"),
        "cracked weapon should display [Cracked] suffix"
    );
    assert!(
        sim.natal_alchemy_action(NatalAlchemyAction::QuenchSpecificItem {
            item_sid: sword_sid,
            medium: QuenchMedium::SpiritSpringQuench,
        })
        .is_err(),
        "cracked relic must be repaired before further quenching"
    );

    let _ = give_item(&mut sim, "spirit_iron_ore");
    let rep_msg = sim
        .natal_alchemy_action(NatalAlchemyAction::RepairCrackedRelic(sword_sid))
        .expect("repair with spirit_iron_ore should succeed");
    assert!(rep_msg.to_ascii_lowercase().contains("mended"), "got: {rep_msg}");
    assert!(!sim.world().get::<ItemInstance>(sword_e).unwrap().cracked);
    assert_eq!(count_item(&mut sim, "spirit_iron_ore"), 0, "ore must be consumed on repair");
}

#[test]
fn dianxue_yongquan_root_blocks_movement() {
    let mut sim = new_sim(7504);
    let player = sim.player().unwrap();
    let psid = sim.world().get::<StableId>(player).unwrap().0;
    let start_pos = sim.player_pos().unwrap();

    sim.world_mut()
        .resource_mut::<MartialMedicineState>()
        .target_states
        .entry(psid)
        .or_default()
        .root_turns = 2;

    sim.submit(Action::Move(Direction::E));
    sim.advance_until_input();
    assert_eq!(sim.player_pos().unwrap(), start_pos, "Yongquan Root must block movement");
    let remaining = sim
        .martial_medicine()
        .target_states
        .get(&psid)
        .map_or(0, |s| s.root_turns);
    assert_eq!(remaining, 1, "root_turns should decrement after blocked move");
}

#[test]
fn three_tier_disguise_lock_and_fox_mask_crack_on_heavy_hit() {
    let mut sim = new_sim(7505);
    let player = sim.player().unwrap();
    // Strip any starter veil/mask from inventory and equipped Body slots to verify true DisguiseTier::None lock.
    let starter_masks: Vec<_> = sim
        .world()
        .get::<Inventory>(player)
        .map(|inv| {
            inv.items
                .iter()
                .copied()
                .filter(|&e| {
                    sim.world().get::<ItemKind>(e).is_some_and(|k| {
                        k.0.contains("veil") || k.0.contains("mask")
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(player) {
        inv.items.retain(|e| !starter_masks.contains(e));
    }
    if let Some(mut body) = sim.world_mut().get_mut::<sim_core::components::Body>(player) {
        for part in &mut body.parts {
            part.equipped = None;
        }
    }

    assert_eq!(disguise_tier_for(sim.world(), player), DisguiseTier::None);
    assert!(
        sim.tianji_action(TianjiAction::ToggleThousandFacesMask).is_err(),
        "maskless player must not toggle alias disguise"
    );

    let mask_sid = give_item(&mut sim, "porcelain_fox_mask");
    assert_eq!(disguise_tier_for(sim.world(), player), DisguiseTier::FoxMask);
    let _ = sim
        .tianji_action(TianjiAction::ToggleThousandFacesMask)
        .expect("wearing owned Porcelain Fox Mask should succeed");
    assert!(sim.tianji().mask_active);

    let max_hp = sim.world().get::<Health>(player).unwrap().max.max(20);
    on_wearer_heavy_hit(sim.world_mut(), player, max_hp / 2, max_hp);
    assert!(!sim.tianji().mask_active, "heavy hit must crack and drop Tier 2 Fox Mask");
    let mask_e = sim
        .world()
        .iter_entities()
        .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == mask_sid))
        .unwrap()
        .id();
    assert!(
        sim.world().get::<ItemInstance>(mask_e).unwrap().cracked,
        "porcelain_fox_mask ItemInstance must be marked cracked"
    );
}

#[test]
fn timed_mijing_atlas_pin_entry_and_night_ghost_market() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 7506, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let player = sim.player().unwrap();

    let msg = sim.chart_timed_phenomenon("mijing").expect("chart mijing pin");
    assert!(msg.starts_with("SPOTLIGHT:"), "got: {msg}");
    assert!(
        sim.ecology().timed_sites.iter().any(|t| t.kind == "mijing"),
        "timed_sites must track pinned mijing"
    );
    assert!(
        sim.world()
            .resource::<WorldState>()
            .sites
            .iter()
            .any(|s| s.kind == SiteKind::SecretRealm && s.procedural_tag.as_deref() == Some("mijing_palace")),
        "WorldState.sites must contain mijing_palace SecretRealm"
    );

    // Ghost Market is closed during daytime.
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
        w.copper = 200;
    }
    sim.world_mut().resource_mut::<GameTime>().ticks = 200; // Day
    assert_eq!(sim.world().resource::<GameTime>().time_of_day(), TimeOfDay::Day);
    assert!(
        sim.studio_buy_ghost_market_ware("fox_mask").is_err(),
        "Ghost Market must reject daytime purchases"
    );

    // Open at Night.
    sim.world_mut().resource_mut::<GameTime>().ticks = 800; // Night
    assert_eq!(sim.world().resource::<GameTime>().time_of_day(), TimeOfDay::Night);
    let _ = sim
        .studio_buy_ghost_market_ware("fox_mask")
        .expect("Ghost Market should sell porcelain_fox_mask at night");
    assert_eq!(count_item(&mut sim, "porcelain_fox_mask"), 1);
}
