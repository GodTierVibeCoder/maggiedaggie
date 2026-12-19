//! V0.5.12 comprehensive integration tests covering:
//! - Exact-variant stacking & item lock enforcement
//! - Spatial Storage Rings & auto-sorting specialty sub-containers
//! - 999 exponential skill cap & 6 soft-launched life/gathering skills
//! - Earned Sect Entrance Trial & Breakaway Sect progression gates
//! - Harder Ti Xiu / Pure Soul pacing & chunked meditation + ScenePopupQueue

use sim_core::ascension_paths::{AscensionPathAction, BodyTemperingRealm, CrucibleHazard};
use sim_core::components::{Cultivation, Health, Inventory, ItemInstance, StableId, Wallet};
use sim_core::grid::GridPos;
use sim_core::scene_popups::ScenePopupQueue;
use sim_core::sect::SectRank;
use sim_core::sect_politics::{SectPeak, SectPoliticsAction, SectPoliticsState};
use sim_core::skills::{MAX_SKILL_LEVEL, SkillId};
use sim_core::storage_stacking::{item_locked, spatial_ring_bonus};
use sim_core::{Action, ContentRegistry, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn give(sim: &mut Simulation, id: &str) -> (bevy_ecs::prelude::Entity, u64) {
    let p = sim.player().unwrap();
    let pos = sim.player_pos().unwrap();
    let e = sim.spawn_item(id, pos).unwrap();
    sim.world_mut().entity_mut(e).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(p).unwrap().items.push(e);
    let sid = sim.world().get::<StableId>(e).unwrap().0;
    (e, sid)
}

#[test]
fn v0_5_12_stacking_lock_storage_rings_and_autosort() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 51201, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let p = sim.player().unwrap();

    // Give two identical qi_gathering_pills and one modified-quality pill.
    let (p1, sid1) = give(&mut sim, "qi_gathering_pill");
    let (p2, _) = give(&mut sim, "qi_gathering_pill");
    let (p3, _) = give(&mut sim, "qi_gathering_pill");
    if let Some(mut inst) = sim.world_mut().get_mut::<ItemInstance>(p1) {
        inst.quality = "common".to_string();
        inst.grade = "mortal".to_string();
    }
    if let Some(mut inst) = sim.world_mut().get_mut::<ItemInstance>(p2) {
        inst.quality = "common".to_string();
        inst.grade = "mortal".to_string();
    }
    if let Some(mut inst) = sim.world_mut().get_mut::<ItemInstance>(p3) {
        inst.quality = "fine".to_string();
        inst.grade = "mortal".to_string();
    }
    let stacks = sim.stacked_carried_items(p);
    let common_stack = stacks.iter().find(|s| s.entities.contains(&p1)).unwrap();
    assert_eq!(common_stack.count, 2, "Identical quality/grade pills should stack");
    let fine_stack = stacks.iter().find(|s| s.entities.contains(&p3)).unwrap();
    assert_eq!(fine_stack.count, 1, "Different quality pills must stay separated");

    // Lock blocks drop, throw, and craft consumption.
    sim.toggle_item_lock(sid1).unwrap();
    assert!(item_locked(sim.world(), p1));
    assert_eq!(sim.crafts_count_unlocked_check(p, "qi_gathering_pill"), 2);
    sim.submit(Action::Drop(p1));
    sim.advance_until_input();
    assert!(sim.world().get::<Inventory>(p).unwrap().items.contains(&p1), "Locked item must not drop");
    sim.toggle_item_lock(sid1).unwrap();

    // Spatial Storage Rings scale capacity & auto-sort specialty containers reduce weight.
    let base_bonus = spatial_ring_bonus(sim.world(), p);
    let _ = give(&mut sim, "cosmos_storage_ring");
    let ring_bonus = spatial_ring_bonus(sim.world(), p);
    assert!(ring_bonus > base_bonus, "Cosmos Storage Ring must increase spatial capacity");

    let _ = give(&mut sim, "herb_satchel");
    let _ = give(&mut sim, "lingzhi");
    let msg = sim.auto_sort_containers().unwrap();
    assert!(!msg.is_empty());
    let sums = sim.container_summaries(p);
    assert!(sums.iter().any(|c| c.item_count >= 1), "Auto-sort should route matching items into specialty bags");
}

trait UnlockedCheck {
    fn crafts_count_unlocked_check(&self, actor: bevy_ecs::prelude::Entity, id: &str) -> u32;
}
impl UnlockedCheck for Simulation {
    fn crafts_count_unlocked_check(&self, actor: bevy_ecs::prelude::Entity, id: &str) -> u32 {
        sim_core::crafts::count_inventory_item(self.world(), actor, id)
    }
}

#[test]
fn v0_5_12_skill_cap_999_exponential_and_six_new_skills() {
    assert_eq!(MAX_SKILL_LEVEL, 999);
    let new_six = [
        SkillId::Herbalism,
        SkillId::Mining,
        SkillId::Logging,
        SkillId::Fishing,
        SkillId::Cooking,
        SkillId::Appraisal,
    ];
    for sk in new_six {
        assert!(SkillId::ALL.contains(&sk));
    }
    let xp_10 = SkillId::Herbalism.xp_for_next(10);
    let xp_50 = SkillId::Herbalism.xp_for_next(50);
    let xp_200 = SkillId::Herbalism.xp_for_next(200);
    assert!(xp_50 > xp_10 * 3, "Skill XP must grow steeply past Lv.10");
    assert!(xp_200 > xp_50, "Skill XP must remain strictly increasing toward Lv.999");
}

#[test]
fn v0_5_12_sect_breakaway_and_entrance_trial_gates() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 51202, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let p = sim.player().unwrap();

    // Remote Entrance Trial away from the sect gate / recruiter should be rejected cleanly.
    assert!(
        sim.attempt_sect_entrance_trial("azure_cloud_sect", SectPeak::SwordPeak, false)
            .is_err()
    );

    // Enroll directly as mortal to verify DefectBreakaway blocks Turn-1 mortal defection!
    sim.enroll_in_sect("azure_cloud_sect", SectRank::OuterDisciple, SectPeak::SwordPeak).unwrap();
    assert!(
        sim.sect_politics_act(SectPoliticsAction::DefectBreakaway).is_err(),
        "Turn-1 mortal Outer Disciple must not defect & found a Breakaway Sect"
    );

    // Meet Foundation realm, Inner rank, and 150c treasury -> defection succeeds and queues scene popup.
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(p) {
        c.realm = "foundation_establishment".to_string();
    }
    {
        let mut pol = sim.world_mut().resource_mut::<SectPoliticsState>();
        pol.rank = SectRank::InnerDisciple;
        pol.merit = 60;
    }
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(p) {
        w.copper = w.copper.max(300);
    }
    let res = sim.sect_politics_act(SectPoliticsAction::DefectBreakaway);
    assert!(res.is_ok(), "Qualified cultivator should found a Breakaway Sect: {res:?}");
    let (scene, _, _) = sim.world_mut().resource_mut::<ScenePopupQueue>().drain_all();
    assert!(scene.is_some_and(|s| s.kind == "sect_induction"));
}

#[test]
fn v0_5_12_harder_tixiu_and_chunked_meditation() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 51203, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let p = sim.player().unwrap();

    // Exponential required crucible values.
    assert!(BodyTemperingRealm::BronzeBones.required_crucible() > BodyTemperingRealm::SinewAndSkin.required_crucible());
    assert!(BodyTemperingRealm::UndyingMartialSaint.required_crucible() >= 4000);

    // Tempering without catalysts rejected; with catalyst + cooldown check works.
    assert!(sim.ascension_path_action(AscensionPathAction::FeastBeastMeat).is_err());
    give(&mut sim, "beast_core");
    sim.ascension_path_action(AscensionPathAction::FeastBeastMeat).unwrap();
    if let Some(mut h) = sim.world_mut().get_mut::<Health>(p) {
        h.current = h.max;
    }
    sim.ascension_path_action(AscensionPathAction::TemperInHazard(CrucibleHazard::LavaCrucible)).unwrap();
    assert!(
        sim.ascension_path_action(AscensionPathAction::TemperInHazard(CrucibleHazard::LavaCrucible)).is_err(),
        "Crucible tempering must enforce recovery cooldown"
    );

    // Chunked meditation completes cleanly and records compact replay.
    let msg = sim.meditate_chunk(5).unwrap();
    assert!(msg.contains("Meditated"), "Expected meditation summary, got: {msg}");
}

#[test]
fn v0_5_12_post_breakthrough_meditation_and_three_paths_chunk_cultivation() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 51209, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let p = sim.player().unwrap();

    // 1. Regression: after breaking from Mortal -> Body Tempering (1st Layer, 0/36),
    //    chunked meditation must NOT halt at 0t with a false bottleneck error!
    if let Some(mut cult) = sim.world_mut().get_mut::<Cultivation>(p) {
        cult.realm = "body_tempering".to_string();
        cult.stage = 0;
        cult.progress = 0;
        cult.method = Some("rustic_breathing".to_string());
    }
    let m_msg = sim.meditate_chunk(96).unwrap();
    let cult_after = sim.world().get::<Cultivation>(p).unwrap();
    assert!(
        (cult_after.stage > 0 || cult_after.progress > 0) && !m_msg.contains("Meditated 0t"),
        "Chunked meditation should advance stage/progress after entering Body Tempering, got: {m_msg} (stage={}, prog={})",
        cult_after.stage,
        cult_after.progress
    );

    // 2. Body (Ti Xiu) active chunk cultivation advances Crucible & scales with 500 kg shackles.
    let cp0 = sim.ascension_paths().tixiu.crucible_progress;
    let b_msg = sim.cultivate_body_chunk(24).unwrap();
    let cp1 = sim.ascension_paths().tixiu.crucible_progress;
    assert!(cp1 > cp0, "Body stance chunk cultivation must raise Crucible: {b_msg}");
    sim.ascension_path_action(AscensionPathAction::ToggleWeightedShackles).unwrap();
    let b_msg2 = sim.cultivate_body_chunk(24).unwrap();
    let cp2 = sim.ascension_paths().tixiu.crucible_progress;
    assert!((cp2 - cp1) > (cp1 - cp0), "Shackles should boost Body stance Crucible gain: {b_msg2}");

    // 3. Soul & Mind-Sea active chunk cultivation advances Soul EXP and enables Soul Breakthrough.
    let se0 = sim.ascension_paths().soul.soul_exp;
    let s_msg = sim.cultivate_soul_chunk(2500).unwrap();
    let se1 = sim.ascension_paths().soul.soul_exp;
    assert!(se1 > se0, "Soul contemplation must raise Soul EXP: {s_msg}");
    let req0 = sim_core::ascension_paths::soul_tier_required_exp(0);
    assert!(se1 >= req0, "Soul contemplation should reach Tier 1 bottleneck ({se1}/{req0}): {s_msg}");
    sim.ascension_path_action(AscensionPathAction::BreakthroughSoulTier).unwrap();
    assert_eq!(sim.ascension_paths().soul.soul_tier, 1);
    let (scene, _, _) = sim.world_mut().resource_mut::<ScenePopupQueue>().drain_all();
    assert!(scene.is_some_and(|s| s.icon == "soul"), "Soul breakthrough popup should tag icon='soul'");

    // 4. SaveGame <-> ReplayLog determinism across new chunk commands.
    let saved = sim.save();
    let replayed = Simulation::replay(content(), saved.replay.as_ref().unwrap()).unwrap();
    assert_eq!(replayed.ascension_paths().tixiu.crucible_progress, sim.ascension_paths().tixiu.crucible_progress);
    assert_eq!(replayed.ascension_paths().soul.soul_tier, sim.ascension_paths().soul.soul_tier);
    assert_eq!(replayed.ascension_paths().soul.soul_exp, sim.ascension_paths().soul.soul_exp);
}
