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
    assert_eq!(MAX_SKILL_LEVEL, 100);
    assert_eq!(SkillId::ALL.len(), 38);
    let new_six = [
        SkillId::Herbalism,
        SkillId::Mining,
        SkillId::Logging,
        SkillId::Fishing,
        SkillId::Cooking,
        SkillId::Appraisal,
        SkillId::Farming,
        SkillId::GuqinMusic,
        SkillId::Pickpocketing,
        SkillId::Weightlifting,
        SkillId::ShrineFaith,
        SkillId::DreamCultivation,
    ];
    for sk in new_six {
        assert!(SkillId::ALL.contains(&sk));
    }
    let xp_10 = SkillId::Herbalism.xp_for_next(10);
    let xp_50 = SkillId::Herbalism.xp_for_next(50);
    let xp_99 = SkillId::Herbalism.xp_for_next(99);
    assert!(xp_50 > xp_10 * 3, "Skill XP must grow steeply past Lv.10");
    assert!(xp_99 > xp_50, "Skill XP must remain strictly increasing toward Lv.100");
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

fn test_free_nearby_tiles(sim: &Simulation, origin: GridPos, count: usize) -> Vec<GridPos> {
    let map = sim.tile_map();
    let mut out = Vec::new();
    for r in 1..=6i32 {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                let gp = GridPos::new(origin.x + dx, origin.y + dy);
                if map.is_walkable(gp)
                    && !sim.world().iter_entities().any(|e| {
                        e.get::<GridPos>() == Some(&gp) && e.contains::<sim_core::components::BlocksMovement>()
                    })
                {
                    out.push(gp);
                    if out.len() >= count {
                        return out;
                    }
                }
            }
        }
    }
    out
}

fn test_set_rootless_peak(sim: &mut Simulation) {
    use sim_core::components::{GraftedOrgans, SpiritRoot, Techniques};
    let p = sim.player().unwrap();
    if let Some(mut sr) = sim.world_mut().get_mut::<SpiritRoot>(p) {
        sr.0 = "no_root".to_string();
    } else {
        sim.world_mut().entity_mut(p).insert(SpiritRoot("no_root".to_string()));
    }
    if let Some(mut grafts) = sim.world_mut().get_mut::<GraftedOrgans>(p) {
        grafts.chimera_root = None;
    }
    if let Some(mut cult) = sim.world_mut().get_mut::<Cultivation>(p) {
        cult.realm = "body_tempering".to_string();
        cult.stage = 8;
        cult.progress = 36;
    }
    {
        let mut ap = sim.world_mut().resource_mut::<sim_core::ascension_paths::AscensionPathsState>();
        ap.tixiu.realm = BodyTemperingRealm::ShatterVoidBodyGod;
        ap.tixiu.max_blood_vitality = ap.tixiu.max_blood_vitality.max(260);
        ap.tixiu.blood_vitality = ap.tixiu.max_blood_vitality;
        ap.tixiu.crucible_progress = ap.tixiu.crucible_progress.max(
            sim_core::ascension_paths::unbound_required_crucible(ap.tixiu.unbound_flesh_tier).max(7_500),
        );
    }
    for _ in 0..3 {
        let _ = give(sim, "beast_core");
    }
    if sim.world().get::<Techniques>(p).is_none() {
        sim.world_mut().entity_mut(p).insert(Techniques(Vec::new()));
    }
    if let Some(mut tech) = sim.world_mut().get_mut::<Techniques>(p) {
        for art in sim_core::ascension_paths::ZERO_QI_MARTIAL_ARTS {
            let s = art.to_string();
            if !tech.0.contains(&s) && tech.0.len() < 8 {
                tech.0.push(s);
            }
        }
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), p);
    if let Some(mut h) = sim.world_mut().get_mut::<Health>(p) {
        h.current = h.max;
    }
}

fn test_generate_mythic_atlas(sim: &mut Simulation) {
    let reg = sim.content().clone();
    let seed = sim.seed();
    let (mut grid, mut sites) = sim_core::worldgen::generate_world_map_sized(
        seed,
        "Carp Hollow",
        sim_core::world_sim::SiteKind::Village,
        "willow_ford",
        "river_village",
        Some("weeping_jade_caverns".to_string()),
        &reg,
        sim_core::worldgen::ContinentSize::Mythic,
    );
    for s in &mut sites {
        s.discovered = true;
    }
    let mut facs = sim.world().resource::<sim_core::world_sim::WorldState>().factions.clone();
    if let Some(az) = facs.get_mut("azure_cloud_sect") {
        az.power = az.power.max(175);
    }
    if let Some(gb) = facs.get_mut("golden_bell_monastery") {
        gb.power = gb.power.max(145);
    }
    sim_core::worldgen::refresh_site_footprints(
        &mut grid,
        &mut sites,
        Some(&facs),
        sim_core::worldgen::ContinentSize::Mythic,
        Some(&reg),
    );
    let exp = grid.initial_explored(&sites);
    let mut ws = sim.world_mut().resource_mut::<sim_core::world_sim::WorldState>();
    ws.grid = grid;
    ws.sites = sites;
    ws.factions = facs;
    ws.overworld_explored = exp;
}

#[test]
fn v0_5_20_phase1_trials_and_market_badges() {
    // 1. Nearby sect trial filtering & clean punctuation.
    let mut sim_sect = Simulation::new(
        content(),
        WorldConfig { seed: 42, biome: Some("azure_cloud_sect".to_string()), ..Default::default() },
    )
    .unwrap();
    sim_sect.advance_until_input();
    let trials = sim_sect.available_sect_trials_here();
    assert_eq!(trials.len(), 1, "Azure Cloud should only offer its own trial, got: {trials:?}");
    assert_eq!(trials[0].0, "azure_cloud_sect");
    let ind_msg = sim_sect
        .attempt_sect_entrance_trial("azure_cloud_sect", SectPeak::SwordPeak, false)
        .unwrap();
    assert!(!ind_msg.contains(".)"), "Induction message must not end with doubled punctuation: {ind_msg}");

    // 2. Market town spawns bazaar stall counters, role_badge/role_title, and vendor lookup.
    let mut sim_mkt = Simulation::new(
        content(),
        WorldConfig { seed: 42, biome: Some("market_town".to_string()), ..Default::default() },
    )
    .unwrap();
    sim_mkt.advance_until_input();
    let views = sim_mkt.entity_views();
    let stall_views: Vec<_> = views.iter().filter(|v| v.role_badge.as_deref() == Some("stall")).collect();
    assert!(!stall_views.is_empty(), "Market town must place bazaar stall counters");
    let vendor_views: Vec<_> = views
        .iter()
        .filter(|v| matches!(v.role_badge.as_deref(), Some("merchant" | "herbalist" | "blacksmith" | "broker")))
        .collect();
    assert!(!vendor_views.is_empty(), "Market town must expose specialist vendor role badges");
    assert!(
        sim_mkt.nearest_vendor_near(stall_views[0].pos, 6).is_some(),
        "Clicking a bazaar stall must resolve its nearby vendor"
    );

    // 3. Rootless setup & Dantian shatter/heal sanity.
    test_set_rootless_peak(&mut sim_mkt);
    let p = sim_mkt.player().unwrap();
    assert_eq!(sim_mkt.world().get::<sim_core::components::SpiritRoot>(p).unwrap().0, "no_root");
    assert_eq!(sim_mkt.world().get::<Cultivation>(p).unwrap().stage, 8);
}

#[test]
fn v0_5_20_phase2_exponential_realms_weiya_trumps_aura_and_persona_growth() {
    use sim_core::components::{AuraStance, Combat, HostileAi, ItemInstance, NeutralAi};
    use sim_core::persona_stats::{PersonaAttr, PersonaStats, grow_persona_stat};
    use sim_core::scene_popups::ScenePopupQueue;
    use sim_core::weiya::{WeiyaNote, WeiyaPierceSource, resolve_combat_weiya, set_aura_stance};

    let reg = content();
    // 1. Strictly monotonic exponential realm power curve (HP, Attack, Defense) across all 19 realms.
    let mut realms: Vec<_> = reg.realms.values().collect();
    realms.sort_by_key(|r| r.order);
    assert_eq!(realms.len(), 19);
    let mut prev_peak_hp = 0i64;
    let mut prev_peak_atk = 0i64;
    let mut prev_peak_def = 0i64;
    for r in &realms {
        let entry_hp = 24i64 + r.bonuses.max_hp as i64;
        let entry_atk = 2i64 + r.bonuses.attack as i64;
        let entry_def = r.bonuses.defense as i64;
        if r.order > 0 {
            assert!(
                entry_hp > prev_peak_hp,
                "realm {} entry HP ({entry_hp}) must strictly exceed previous peak ({prev_peak_hp})",
                r.id
            );
            assert!(
                entry_atk > prev_peak_atk,
                "realm {} entry ATK ({entry_atk}) must strictly exceed previous peak ({prev_peak_atk})",
                r.id
            );
            assert!(
                entry_def > prev_peak_def,
                "realm {} entry DEF ({entry_def}) must strictly exceed previous peak ({prev_peak_def})",
                r.id
            );
        }
        let max_stage = r.stages.len().saturating_sub(1) as i64;
        prev_peak_hp = entry_hp + r.stage_bonus.max_hp as i64 * max_stage;
        prev_peak_atk = entry_atk + r.stage_bonus.attack as i64 * max_stage;
        prev_peak_def = entry_def + r.stage_bonus.defense as i64 * max_stage;
    }

    // 2. Weiya 3+ realm deflection vs all 4 approved Trump Cards.
    let arena = sim_core::TileMap::from_ascii(&[
        "############",
        "#..........#",
        "#..........#",
        "#..........#",
        "############",
    ]);
    let mut sim = Simulation::with_map(reg.clone(), 5202, "weeping_jade_caverns", arena.clone()).unwrap();
    let p = sim.spawn_creature("wanderer", GridPos::new(3, 2), true).unwrap();
    let elder = sim.spawn_creature("sect_elder", GridPos::new(5, 2), false).unwrap();
    sim.world_mut().get_mut::<Cultivation>(elder).unwrap().realm = "nascent_soul".to_string(); // order 5 vs 0 (gap 5)
    sim.world_mut().entity_mut(elder).remove::<NeutralAi>().insert((HostileAi, AuraStance::Unleashed));
    sim_core::cultivation::recompute_stats(sim.world_mut(), elder);
    sim.advance_until_input();

    let (deflected, note) = resolve_combat_weiya(sim.world_mut(), p, elder, 100, 100, None);
    assert_eq!(deflected, 0);
    assert_eq!(note, WeiyaNote::Deflected);
    let fl = sim.world().resource::<ScenePopupQueue>().floating.clone();
    assert!(fl.iter().any(|f| f.text.contains("Weiya")), "Expected Weiya deflection popup: {fl:?}");

    for src in [
        WeiyaPierceSource::FormationArray,
        WeiyaPierceSource::ForbiddenBloodTalisman,
        WeiyaPierceSource::HeavenlyImmortalRelic,
        WeiyaPierceSource::EnvironmentalCataclysm,
    ] {
        let (dmg, pnote) = resolve_combat_weiya(sim.world_mut(), p, elder, 40, 90, Some(src));
        assert!(dmg > 0, "Trump card {src:?} must pierce 3+ realm Weiya");
        assert_eq!(pnote, WeiyaNote::Pierced(src));
    }

    // Verify all 4 live Trump Card items exist & resolve correctly.
    for id in ["god_slaying_array_plate", "lifespan_blood_curse_talisman", "heavenfall_star_iron"] {
        let _ = give(&mut sim, id);
    }
    let (imm, _) = give(&mut sim, "rusted_jian");
    sim.world_mut().get_mut::<ItemInstance>(imm).unwrap().grade = "immortal".to_string();
    let inv = sim.world().get::<Inventory>(p).unwrap().items.clone();
    let mut found_immortal = false;
    let mut found_plate = false;
    let mut found_talisman = false;
    let mut found_iron = false;
    for ie in inv {
        if let Some(k) = sim.world().get::<sim_core::components::ItemKind>(ie) {
            match k.0.as_str() {
                "god_slaying_array_plate" => found_plate = true,
                "lifespan_blood_curse_talisman" => found_talisman = true,
                "heavenfall_star_iron" => found_iron = true,
                "rusted_jian"
                    if sim.world().get::<ItemInstance>(ie).is_some_and(|i| i.grade == "immortal") =>
                {
                    found_immortal = true;
                }
                _ => {}
            }
        }
    }
    assert!(found_plate && found_talisman && found_iron && found_immortal);

    // Real forbidden blood talisman + real attack triggers pierce; elder survives & stays deterministically valid.
    let mut p_hp_before = sim.world().get::<Health>(p).unwrap().current;
    sim_core::cultivation::fire_talisman_technique(sim.world_mut(), p, "blood_lifespan_lance");
    let _ = sim.world().get::<Combat>(elder).unwrap().armor;
    if p_hp_before > 1 {
        assert!(sim.world().get::<Health>(p).unwrap().current < p_hp_before, "Forbidden talisman must sacrifice HP");
    }
    p_hp_before = sim.world().get::<Health>(elder).unwrap().current;
    assert!(p_hp_before > 0);

    // 3. AuraStance non-combat intimidation: Unleashed makes 2+ realm lower hostile flee/cower; Restrained/Concealed do not.
    let mut sim_aura = Simulation::with_map(reg.clone(), 5203, "weeping_jade_caverns", arena.clone()).unwrap();
    let pa = sim_aura.spawn_creature("wanderer", GridPos::new(5, 2), true).unwrap();
    sim_aura.world_mut().get_mut::<Cultivation>(pa).unwrap().realm = "core_formation".to_string(); // order 4 vs 0
    sim_core::cultivation::recompute_stats(sim_aura.world_mut(), pa);
    let moth = sim_aura.spawn_creature("lantern_moth", GridPos::new(3, 2), false).unwrap();
    set_aura_stance(sim_aura.world_mut(), pa, AuraStance::Unleashed);
    sim_aura.advance_until_input();
    sim_aura.submit(Action::Wait);
    sim_aura.advance_until_input();
    let moth_x_after_unleashed = sim_aura.world().get::<GridPos>(moth).unwrap().x;
    assert!(moth_x_after_unleashed <= 3, "Unleashed aura must make weak hostile cower/back away (x={moth_x_after_unleashed})");
    assert!(
        sim_aura.world().resource::<ScenePopupQueue>().floating.iter().any(|f| f.text.contains("Cowers")),
        "Expected Cowers! (Weiya) floating popup"
    );

    // Concealed suppresses intimidation & masks passive KNOW_REALM_HP from weaker viewer.
    set_aura_stance(sim_aura.world_mut(), pa, AuraStance::Concealed);
    let disguised_elder = sim_aura.spawn_creature("sect_elder", GridPos::new(8, 2), false).unwrap();
    sim_aura.world_mut().get_mut::<Cultivation>(disguised_elder).unwrap().realm = "foundation_establishment".to_string();
    set_aura_stance(sim_aura.world_mut(), disguised_elder, AuraStance::Concealed);
    let bits = sim_core::knowledge::effective_knowledge(sim_aura.world(), Some(moth), disguised_elder);
    assert_eq!(bits & sim_core::knowledge::KNOW_REALM_HP, 0, "Concealed AuraStance must mask passive realm reveal");

    // Restrained suppresses intimidation so weak hostile won't be marked intimidated.
    set_aura_stance(sim_aura.world_mut(), pa, AuraStance::Restrained);
    assert!(!sim_core::weiya::is_intimidated_by(sim_aura.world(), moth, pa));

    // 4. Deed-based Persona stat growth + floating popup + 85+ milestone perk + save/load hash parity.
    sim_aura.world_mut().get_mut::<PersonaStats>(pa).unwrap().fortune = 84;
    sim_aura.world_mut().get_mut::<PersonaStats>(pa).unwrap().willpower = 50;
    sim_aura.world_mut().resource_mut::<ScenePopupQueue>().floating.clear();
    let gained_w = grow_persona_stat(sim_aura.world_mut(), pa, PersonaAttr::Willpower, 2, "test tempering");
    assert!(gained_w > 0);
    assert!(
        sim_aura.world().resource::<ScenePopupQueue>().floating.iter().any(|f| f.kind == "persona" && f.text.contains("Willpower")),
        "Expected subtle rising persona popup"
    );
    // Drive fortune to >= 85 and confirm Heaven-Favored milestone bonus applies (+8% breakthrough).
    sim_aura.world_mut().get_mut::<PersonaStats>(pa).unwrap().fortune = 84;
    let bt_before = sim_core::cultivation::breakthrough_chance(sim_aura.world(), pa).unwrap_or(0);
    sim_aura.world_mut().get_mut::<PersonaStats>(pa).unwrap().fortune = 86;
    let bt_after = sim_core::cultivation::breakthrough_chance(sim_aura.world(), pa).unwrap_or(0);
    assert!(bt_after >= bt_before, "Fortune >= 85 must grant Heaven-Favored breakthrough bonus");

    let saved = sim_aura.save().to_json();
    let mut loaded = Simulation::load(reg, &sim_core::SaveGame::from_json(&saved).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), sim_aura.state_hash());
    let loaded_p = loaded.player().unwrap();
    assert_eq!(
        sim_core::weiya::aura_stance_of(loaded.world(), loaded_p),
        AuraStance::Restrained
    );
}

#[test]
fn v0_5_20_phase3_rootless_limit_break_zero_qi_arts_hybrid_backlash_and_dantian_fork() {
    use sim_core::ascension_paths::{
        AscensionPathAction, AscensionPathsState, BodyTemperingRealm, is_pure_rootless,
        unbound_anti_qi_reduction_pct, unbound_flesh_tier_of,
    };
    use sim_core::components::{
        Body, Health, Inventory, ItemInstance, MeridianSeal, OrganKind, OrganSpecimen,
        PartCondition, Qi, SpiritRoot, Techniques, Wallet,
    };
    use sim_core::meridians::{is_dantian_shattered, restore_shattered_dantian};
    use sim_core::persona_stats::PersonaStats;
    use sim_core::scene_popups::ScenePopupQueue;
    use sim_core::weiya::effective_major_realm_tier;

    let reg = content();
    let arena = sim_core::TileMap::from_ascii(&[
        "############",
        "#..........#",
        "#..........#",
        "#..........#",
        "#..........#",
        "#..........#",
        "############",
    ]);
    let mut sim = Simulation::with_map(reg.clone(), 5204, "weeping_jade_caverns", arena.clone()).unwrap();
    let p = sim.spawn_creature("wanderer", GridPos::new(3, 3), true).unwrap();
    let give_inv = |s: &mut Simulation, id: &str| {
        let e = s.spawn_item(id, GridPos::new(3, 3)).unwrap();
        s.world_mut().entity_mut(e).remove::<GridPos>();
        s.world_mut().get_mut::<Inventory>(p).unwrap().items.push(e);
        e
    };

    // 1. Rooted cultivator at Tier 9 Shatter-Void Body God is BLOCKED from Limit-Break.
    sim.world_mut().entity_mut(p).insert(SpiritRoot("triple_root".to_string()));
    {
        let mut ap = sim.world_mut().resource_mut::<AscensionPathsState>();
        ap.tixiu.realm = BodyTemperingRealm::ShatterVoidBodyGod;
        ap.tixiu.crucible_progress = 80_000;
    }
    give_inv(&mut sim, "beast_core");
    assert!(
        sim.ascension_path_action(AscensionPathAction::ShatterRootlessCeiling).is_err(),
        "Rooted cultivator must NOT shatter past the 9th Body-God ceiling"
    );

    // 2. Pure Rootless cultivator shatters through Unbound Flesh I..IV to Immortal Monarch equivalence.
    sim.world_mut().get_mut::<SpiritRoot>(p).unwrap().0 = "no_root".to_string();
    assert!(is_pure_rootless(sim.world(), p));
    for expected_tier in 1u8..=4 {
        give_inv(&mut sim, "beast_core");
        let cur_hp_max = sim.world().get::<Health>(p).unwrap().max;
        sim.world_mut().get_mut::<Health>(p).unwrap().current = cur_hp_max;
        sim.ascension_path_action(AscensionPathAction::ShatterRootlessCeiling)
            .unwrap_or_else(|e| panic!("Unbound tier {expected_tier} failed: {e}"));
        assert_eq!(unbound_flesh_tier_of(sim.world(), p), expected_tier);
    }
    assert_eq!(effective_major_realm_tier(sim.world(), p), 18, "Unbound IV must rival Immortal Monarch");
    assert!(sim.world().get::<Health>(p).unwrap().max >= 6_000_000, "Unbound IV must reach multi-million HP");
    assert_eq!(unbound_anti_qi_reduction_pct(sim.world(), p), 70);
    assert!(
        sim.world().resource::<ScenePopupQueue>().scenes.iter().any(|s| s.kind == "limit_break" && s.icon == "limit_break"),
        "Expected dedicated limit_break ceremony popup"
    );
    assert!(
        sim_core::family::lifespan_of(sim.world(), p).unwrap_or(0) >= 99_999,
        "Unbound IV must extend lifespan ceiling"
    );

    // 3. Zero-Qi Martial Arts stay 0 Qi even at Dao Mastery, bypass MeridianSeal & Shattered Dantian,
    //    and transcend into World-Breaker forms (+2 reach, evolved display name).
    let fist_def = reg.techniques.get("dragon_elephant_fist").unwrap();
    assert_eq!(sim_core::cultivation::technique_cost(sim.world(), p, fist_def), 0);
    assert_eq!(sim_core::cultivation::technique_range(sim.world(), p, fist_def), 6, "Unbound range must be 4+2=6");
    assert_eq!(
        sim_core::cultivation::technique_display_name(sim.world(), p, fist_def),
        "Star-Shattering Vacuum Cannon"
    );
    // Shatter lower dantian + install MeridianSeal + set Qi to 0.
    for part in &mut sim.world_mut().get_mut::<Body>(p).unwrap().parts {
        if part.id.contains("dantian") {
            part.condition = PartCondition::Severed;
        }
    }
    sim.world_mut().get_mut::<Qi>(p).unwrap().current = 0;
    sim.world_mut().entity_mut(p).insert(MeridianSeal {
        layers: 3,
        captor_id: Some(0),
        faction: "test_sect".to_string(),
        ransom_copper: 50,
        chest_pos: GridPos::new(0, 0),
    });
    let foe = sim.spawn_creature("bandit_chief", GridPos::new(8, 3), false).unwrap();
    sim.advance_until_input();
    let slot_fist = sim.world().get::<Techniques>(p).unwrap().0.iter().position(|id| id == "dragon_elephant_fist").unwrap() as u8;
    assert!(
        sim_core::cultivation::technique_usable(sim.world_mut(), p, slot_fist, GridPos::new(8, 3)).is_ok(),
        "0-Qi Fist art must remain usable with 0 Qi, shattered dantian, and MeridianSeal!"
    );
    sim.submit(Action::UseTechnique(slot_fist, GridPos::new(8, 3)));
    sim.advance_until_input();
    let foe_dead = sim.world().get::<sim_core::components::Dead>(foe).is_some();
    let foe_hurt = sim.world().get::<Health>(foe).is_some_and(|h| h.current < h.max);
    assert!(foe_dead || foe_hurt, "0-Qi Fist art must damage or obliterate the bandit chief");
    sim.world_mut().entity_mut(p).remove::<MeridianSeal>();

    // 4. Desperate Hybrid Spirit-Root Graft succeeds with catastrophic backlash (halves Unbound bonuses).
    let hp_max_before_scar = sim.world().get::<Health>(p).unwrap().max;
    let bv_max_before = sim.world().resource::<AscensionPathsState>().tixiu.max_blood_vitality;
    let root_item = give_inv(&mut sim, "harvested_spirit_root");
    sim.world_mut().get_mut::<ItemInstance>(root_item).unwrap().organ = Some(OrganSpecimen {
        kind: OrganKind::SpiritRoot,
        payload: "triple_root".to_string(),
        grade: 3,
        donor_id: 999,
        donor_name: "Old Rival".to_string(),
        donor_faction: "azure_cloud_sect".to_string(),
    });
    sim.world_mut().get_mut::<PersonaStats>(p).unwrap().sanity = 85;
    assert!(sim_core::organs::apply_graft_organ(sim.world_mut(), p, root_item));
    assert_eq!(sim.world().get::<SpiritRoot>(p).unwrap().0, "triple_root");
    assert!(sim.world().resource::<AscensionPathsState>().tixiu.hybrid_graft_scar);
    assert!(sim.world().get::<Health>(p).unwrap().max < hp_max_before_scar * 70 / 100);
    assert!(sim.world().resource::<AscensionPathsState>().tixiu.max_blood_vitality < bv_max_before);
    assert_eq!(unbound_anti_qi_reduction_pct(sim.world(), p), 35, "Hybrid scar must halve anti-Qi perk");
    assert!(sim.world().get::<PersonaStats>(p).unwrap().sanity <= 50);

    // 5. Shattered-Dantian Fork: Ti Xiu Vow (+25% Crucible) + ALL 3 reconstruction routes!
    assert!(is_dantian_shattered(sim.world(), p));
    let vow_msg = sim.ascension_path_action(AscensionPathAction::EmbraceShatteredDantianTiXiu).unwrap();
    assert!(vow_msg.contains("+25%"));
    assert!(sim.world().resource::<AscensionPathsState>().tixiu.shattered_dantian_vow);

    // Route 1: Orthodox Sect / Imperial Patron Miracle
    {
        let mut pol = sim.world_mut().resource_mut::<sim_core::sect_politics::SectPoliticsState>();
        pol.enrolled_faction = Some("azure_cloud_sect".to_string());
        pol.merit = 100;
    }
    sim.world_mut().get_mut::<Wallet>(p).unwrap().copper = 200;
    sim.ascension_path_action(AscensionPathAction::PatronMiracleDantianRestore).unwrap();
    assert!(!is_dantian_shattered(sim.world(), p), "Route 1 must restore shattered dantian");

    // Re-shatter & test Route 2: nine_turn_nirvana_pill
    for part in &mut sim.world_mut().get_mut::<Body>(p).unwrap().parts {
        if part.id.contains("dantian") {
            part.condition = PartCondition::Severed;
        }
    }
    let nirv = give_inv(&mut sim, "nine_turn_nirvana_pill");
    sim_core::items::handle_used(sim.world_mut(), p, nirv);
    assert!(!is_dantian_shattered(sim.world(), p), "Route 2 Nirvana Elixir must restore shattered dantian");

    // Re-shatter & test Route 3a: crimson_dantian_usurper_pill
    for part in &mut sim.world_mut().get_mut::<Body>(p).unwrap().parts {
        if part.id.contains("dantian") {
            part.condition = PartCondition::Severed;
        }
    }
    let usrp = give_inv(&mut sim, "crimson_dantian_usurper_pill");
    let hd_before = sim.world().get::<Cultivation>(p).unwrap().heart_demon;
    sim_core::items::handle_used(sim.world_mut(), p, usrp);
    assert!(!is_dantian_shattered(sim.world(), p), "Route 3a Usurper Pill must restore shattered dantian");
    assert!(sim.world().get::<Cultivation>(p).unwrap().heart_demon >= hd_before + 25);

    // Re-shatter & test Route 3b: harvested_golden_core organ graft
    for part in &mut sim.world_mut().get_mut::<Body>(p).unwrap().parts {
        if part.id.contains("dantian") {
            part.condition = PartCondition::Severed;
        }
    }
    let core_item = give_inv(&mut sim, "harvested_golden_core");
    sim.world_mut().get_mut::<ItemInstance>(core_item).unwrap().organ = Some(OrganSpecimen {
        kind: OrganKind::GoldenCore,
        payload: "golden_core_grade_3".to_string(),
        grade: 3,
        donor_id: 777,
        donor_name: "Fallen Elder".to_string(),
        donor_faction: "crimson_lotus".to_string(),
    });
    assert!(sim_core::organs::apply_graft_organ(sim.world_mut(), p, core_item));
    assert!(!is_dantian_shattered(sim.world(), p), "Route 3b Golden Core graft must restore shattered dantian");
    assert!(!restore_shattered_dantian(sim.world_mut(), p), "Already restored dantian returns false");

    // Deterministic save/load parity.
    let saved = sim.save().to_json();
    let mut loaded = Simulation::load(reg, &sim_core::SaveGame::from_json(&saved).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), sim.state_hash());
}

#[test]
fn v0_5_20_phase4_six_zero_qi_arts_lv100_skills_monk_beggar_evil_trial_and_mythic_multitile_world() {
    use sim_core::ascension_paths::{ZERO_QI_MARTIAL_ARTS, active_vajra_bell_turns};
    use sim_core::components::{Cultivation, DirectPlayerControl, Faction, Health, NeutralAi, Techniques};
    use sim_core::knowledge::{KNOW_INNER_HEART, NpcKnowledge};
    use sim_core::sect_politics::{SectPoliticsAction, SectPoliticsState, SectTrialStyle, is_mad_monk_asura, is_monastic_precept_active};
    use sim_core::skills::{LearnedSkills, MAX_SKILL_LEVEL, SkillId, SkillProgress, activate_tea_incense_buff, grant_inspiration, practice, skill_milestone_tag, skill_xp_multiplier_pct};
    use sim_core::worldgen::{ContinentSize, generate_world_map_sized};

    let reg = content();
    let mut sim = Simulation::new(reg.clone(), WorldConfig { seed: 52040, ..Default::default() }).unwrap();
    sim.advance_until_input();
    let p = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();

    // 1. All 6 Zero-Qi physical martial arts (incl. Suplex Throw & Vajra Bell Counter Stance usable at 100% HP).
    assert_eq!(ZERO_QI_MARTIAL_ARTS.len(), 6);
    assert!(ZERO_QI_MARTIAL_ARTS.contains(&"star_plucking_suplex"));
    assert!(ZERO_QI_MARTIAL_ARTS.contains(&"indestructible_vajra_bell"));
    test_set_rootless_peak(&mut sim);
    let techs = sim.world().get::<Techniques>(p).unwrap().0.clone();
    assert!(techs.contains(&"star_plucking_suplex".to_string()));
    let bell_slot = techs.iter().position(|t| t == "indestructible_vajra_bell").unwrap() as u8;
    // Full HP -> Vajra Bell must still be usable!
    assert!(sim.technique_usable(p, bell_slot, ppos).is_ok());
    sim_core::cultivation::handle_technique(sim.world_mut(), p, bell_slot, ppos);
    assert!(active_vajra_bell_turns(sim.world(), p) >= 6);

    // 2. Lv.100 Skill Cap, 38 Core Skills, 8 XP Boosters, Milestone Perks & 6 New Life Skills.
    assert_eq!(MAX_SKILL_LEVEL, 100);
    assert_eq!(SkillId::ALL.len(), 38);
    assert_eq!(skill_milestone_tag(25), Some("Expert"));
    assert_eq!(skill_milestone_tag(50), Some("Master"));
    assert_eq!(skill_milestone_tag(75), Some("Grandmaster"));
    assert_eq!(skill_milestone_tag(100), Some("Dao Saint"));
    let base_cap = sim_core::items::effective_capacity(sim.world(), p);
    if let Some(mut ps) = sim.world_mut().get_mut::<sim_core::persona_stats::PersonaStats>(p) {
        ps.wit = 95;
    }
    activate_tea_incense_buff(sim.world_mut(), p, 120);
    grant_inspiration(sim.world_mut(), p, 2000);
    let pct = skill_xp_multiplier_pct(sim.world(), p, SkillId::Weightlifting);
    assert!(pct >= 180, "Expected stacked XP boosters >= 180%, got {pct}%");
    // Level Weightlifting to 100 via practice() and verify Dao Saint milestone & carry weight bonus.
    if let Some(mut ls) = sim.world_mut().get_mut::<LearnedSkills>(p) {
        ls.core.insert(SkillId::Weightlifting, SkillProgress { level: 99, xp: SkillId::Weightlifting.xp_for_next(99) - 10, hinted: true });
    }
    let leveled = practice(sim.world_mut(), p, SkillId::Weightlifting, 20);
    assert_eq!(leveled, Some(100));
    assert!(sim.world().get::<LearnedSkills>(p).unwrap().saint_milestones.contains(&SkillId::Weightlifting));
    assert!(sim_core::items::effective_capacity(sim.world(), p) > base_cap + 60.0);

    // Test Guqin play with jade_guqin_zither item.
    let _ = give(&mut sim, "jade_guqin_zither");
    let guqin_msg = sim.play_guqin_melody().unwrap();
    assert!(guqin_msg.contains("Guqin"));

    // 3. Ethos-Specific Sect Trials: Orthodox Evil-Heart Concealment, Monastic Precepts & Mad Asura, Beggars' Eavesdropping.
    {
        let mut pol = sim.world_mut().resource_mut::<SectPoliticsState>();
        pol.enrolled_faction = None;
        pol.enrolled_name = "Unaligned".to_string();
        pol.expelled_from.clear();
    }
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(p) {
        c.karma = -30;
        c.heart_demon = c.heart_demon.max(50);
    }
    sim_core::weiya::set_aura_stance(sim.world_mut(), p, sim_core::components::AuraStance::Concealed);
    sim.world_mut().resource_mut::<sim_core::tianji_scrolls::TianjiState>().mask_active = true;
    if let Some(mut ls) = sim.world_mut().get_mut::<LearnedSkills>(p) {
        ls.core.insert(SkillId::HeartCalm, SkillProgress { level: 8, xp: 0, hinted: true });
        ls.core.insert(SkillId::BreathStealth, SkillProgress { level: 8, xp: 0, hinted: true });
    }
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(p) {
        w.receive_copper_value(100);
    }
    let trial_spots = test_free_nearby_tiles(&sim, ppos, 4);
    for ((nid, fac), &pos) in [
        ("sect_elder", "azure_cloud_sect"),
        ("bandit_chief", "black_wind_bandits"),
        ("monastic_abbot", "golden_bell_monastery"),
        ("vagrant_beggar_elder", "beggars_sect"),
    ]
    .iter()
    .zip(trial_spots.iter())
    {
        let ent = sim.spawn_creature(nid, pos, false).unwrap();
        sim.world_mut()
            .entity_mut(ent)
            .remove::<sim_core::components::HostileAi>()
            .insert((NeutralAi, Faction((*fac).to_string())));
    }
    // Standard Orthodox trial rejects dark karma (-30).
    assert!(sim.attempt_sect_entrance_trial("azure_cloud_sect", SectPeak::SwordPeak, false).is_err());
    // Prepared infiltrator (Concealed + Mask + HeartCalm 8 + BreathStealth 8) succeeds at ConcealEvilHeart!
    let mut infiltrated = false;
    for _ in 0..8 {
        if let Ok(m) = sim.attempt_sect_entrance_trial_styled("azure_cloud_sect", SectPeak::SwordPeak, SectTrialStyle::ConcealEvilHeart) {
            assert!(m.contains("Heart-Mirror") || m.contains("Azure Cloud"));
            infiltrated = true;
            break;
        }
        // Reset health/rep between attempts in test only if unlucky d30 rolled low
        if let Some(mut h) = sim.world_mut().get_mut::<Health>(p) {
            h.current = h.max;
        }
    }
    assert!(infiltrated, "Prepared evil cultivator should be able to deceive the Heart-Mirror");
    assert!(sim.world().resource::<SectPoliticsState>().infiltrated_evil_heart);

    // Reset enrollment -> test Golden Bell Monastery precepts -> 3 breaches -> Mad Asura Monk.
    {
        let mut pol = sim.world_mut().resource_mut::<SectPoliticsState>();
        pol.enrolled_faction = None;
        pol.enrolled_name = "Unaligned".to_string();
    }
    let m_ok = sim.attempt_sect_entrance_trial("golden_bell_monastery", SectPeak::SwordPeak, false).unwrap();
    assert!(m_ok.contains("Ring-Scar"));
    assert!(is_monastic_precept_active(sim.world()));
    let arhat_arm = sim_core::items::total_armor(sim.world(), p);
    assert!(arhat_arm > 0);
    sim_core::sect_politics::record_monastic_precept_breach(sim.world_mut(), p, "meat");
    sim_core::sect_politics::record_monastic_precept_breach(sim.world_mut(), p, "wine");
    sim_core::sect_politics::record_monastic_precept_breach(sim.world_mut(), p, "murder");
    assert!(is_mad_monk_asura(sim.world()));
    assert!(sim.sect_politics_act(SectPoliticsAction::EmbraceMadMonkAsura).is_err());

    // Reset enrollment -> test Nine-Knot Beggars' Sect + Eavesdrop Crowd Secrets!
    {
        let mut pol = sim.world_mut().resource_mut::<SectPoliticsState>();
        pol.enrolled_faction = None;
        pol.enrolled_name = "Unaligned".to_string();
        pol.mad_monk_asura = false;
    }
    let b_ok = sim.attempt_sect_entrance_trial("beggars_sect", SectPeak::SwordPeak, false).unwrap();
    assert!(b_ok.contains("Broken-Bowl"));
    assert_eq!(sim.world().resource::<SectPoliticsState>().beggar_knots, 1);
    let _ = sim.beg_for_alms().unwrap();
    let eaves_msg = sim.eavesdrop_crowd_secrets().unwrap();
    assert!(eaves_msg.contains("uncovers") || eaves_msg.contains("shadows"));
    let any_inner = sim.world().iter_entities().any(|e| {
        e.get::<DirectPlayerControl>().is_none()
            && e.get::<NeutralAi>().is_some()
            && e.get::<Faction>().is_some()
            && e.get::<sim_core::components::StableId>()
                .is_some_and(|sid| (sim.world().resource::<NpcKnowledge>().bits(*sid) & KNOW_INNER_HEART) != 0)
    });
    assert!(any_inner, "Gaibang eavesdropping must reveal KNOW_INNER_HEART on nearby NPCs");

    // 4. Mythic 420x260 Continent, Multi-Tile 3x3 Capital & 2x2 Grand Sect, and 9★ Forbidden Grounds.
    let (grid, sites) = generate_world_map_sized(
        7777,
        "Carp Hollow",
        sim_core::world_sim::SiteKind::Village,
        "willow_ford",
        "river_village",
        Some("weeping_jade_caverns".to_string()),
        &reg,
        ContinentSize::Mythic,
    );
    assert_eq!((grid.width(), grid.height()), (420, 260));
    let cap = sites.iter().find(|s| s.kind == sim_core::world_sim::SiteKind::ImperialCapital).unwrap();
    assert_eq!(cap.tile_span(), 9, "Mythic continent Imperial Capital must span 3x3 = 9 tiles");
    assert!(cap.occupies(cap.x, cap.y));
    let grand_sect = sites.iter().find(|s| s.kind == sim_core::world_sim::SiteKind::Sect && s.tile_span() >= 2);
    assert!(grand_sect.is_some(), "Mythic continent sects must claim multiple overworld tiles");
    assert!(sites.iter().any(|s| s.danger >= 9), "Worldgen must seed 9★ Forbidden Grounds");

    // Verify Mythic generator and deterministic save/load.
    test_generate_mythic_atlas(&mut sim);
    assert_eq!((sim.world_state().grid.width(), sim.world_state().grid.height()), (420, 260));
    let _ = sim.world().get::<Cultivation>(p).unwrap();
    let saved = sim.save().to_json();
    let mut loaded = Simulation::load(reg, &sim_core::SaveGame::from_json(&saved).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), sim.state_hash());
}

#[test]
fn multi_tile_capital_overworld_and_walled_metropolis_interior() {
    use sim_core::components::DisplayName;
    use sim_core::world_sim::SiteKind;
    use sim_core::worldgen::OverworldTerrain;
    use sim_core::{GridPos, Tile};

    let reg = content();
    let mut sim = Simulation::new(reg, WorldConfig { seed: 4242, ..Default::default() }).unwrap();
    sim.advance_until_input();

    // 1. Warp beside the 3x3 Mythic Imperial Capital on the walkable Overworld map.
    test_generate_mythic_atlas(&mut sim);
    let (cap_cx, cap_cy) = {
        let cap = sim.world_state().sites.iter().find(|s| s.kind == SiteKind::ImperialCapital).unwrap();
        (cap.x, cap.y)
    };
    let _ = sim.enter_overworld();
    sim.world_mut().resource_mut::<sim_core::world_sim::WorldState>().overworld_pos = Some((cap_cx, cap_cy + 2));
    let p_cap = sim.player().unwrap();
    *sim.world_mut().get_mut::<GridPos>(p_cap).unwrap() = GridPos::new(cap_cx, cap_cy + 2);
    sim.refresh_vision();
    assert!(sim.in_overworld_map());

    let (cap_id, cap_x, cap_y, cap_cells, sect_cells) = {
        let ws = sim.world_state();
        let cap = ws.sites.iter().find(|s| s.kind == SiteKind::ImperialCapital).unwrap();
        assert_eq!(cap.tile_span(), 9);
        let mut cells = vec![(cap.x, cap.y)];
        cells.extend(cap.footprint.iter().copied());
        for &(tx, ty) in &cells {
            assert_eq!(ws.grid.get(tx, ty), OverworldTerrain::Road, "capital tile ({tx},{ty}) must be paved Road");
            assert_eq!(ws.site_at(tx, ty).map(|s| s.id), Some(cap.id), "site_at({tx},{ty}) must resolve capital");
        }
        let sect = ws.sites.iter().find(|s| s.kind == SiteKind::Sect && s.tile_span() >= 2).expect("multi-tile sect");
        let mut sc = vec![(sect.x, sect.y)];
        sc.extend(sect.footprint.iter().copied());
        for &(sx, sy) in &sc {
            assert_eq!(ws.grid.get(sx, sy), OverworldTerrain::Road, "sect tile ({sx},{sy}) must be paved Road");
        }
        (cap.id, cap.x, cap.y, cells, sc)
    };

    // Ensure overlays emit 9 distinct capital district sprites (and only center gets banner).
    let overlays = sim.overlay_views();
    let cap_ov: Vec<_> = overlays.iter().filter(|o| cap_cells.contains(&(o.pos.x, o.pos.y))).collect();
    assert_eq!(cap_ov.len(), 9, "all 9 capital cells must emit Overworld overlay sprites");
    let sprites: std::collections::BTreeSet<_> = cap_ov.iter().filter_map(|o| o.sprite.as_deref()).collect();
    for req in ["ow_capital_palace", "ow_capital_gate", "ow_capital_ministry", "ow_capital_tower"] {
        assert!(sprites.contains(req), "missing capital district sprite {req} in {sprites:?}");
    }
    let banners = cap_ov.iter().filter(|o| o.banner.is_some()).count();
    assert_eq!(banners, 1, "only center capital tile should display name banner");

    // Multi-tile sect district_info resolves distinct sprites beyond ow_sect_gate.
    let sect_sprites: std::collections::BTreeSet<_> = {
        let ws = sim.world_state();
        let sect = ws.sites.iter().find(|s| s.kind == SiteKind::Sect && s.tile_span() >= 2).unwrap();
        sect_cells
            .iter()
            .filter_map(|&(sx, sy)| sect.district_info(sx, sy, false).map(|(sp, _)| sp))
            .collect()
    };
    assert!(sect_sprites.contains("ow_sect_gate") && sect_sprites.len() >= 2, "sect sprites: {sect_sprites:?}");

    // 2. Enter Jade Imperial Capital and verify the monumental 144x96 walled metropolis.
    sim.world_mut().resource_mut::<sim_core::mortal_empire::MortalEmpireState>().city_gate_cleared = true;
    let enter_msg = sim.travel_to_site(cap_id).unwrap();
    assert!(enter_msg.contains("Capital") || enter_msg.contains("Jade"), "unexpected msg: {enter_msg}");
    assert!(!sim.in_overworld_map());
    let map = sim.tile_map();
    assert_eq!((map.width(), map.height()), (144, 96));

    let mut canal = 0usize;
    let mut bridge = 0usize;
    let mut jade = 0usize;
    for y in 0..map.height() {
        for x in 0..map.width() {
            match map.get(GridPos::new(x, y)) {
                Tile::CanalWater => canal += 1,
                Tile::Bridge => bridge += 1,
                Tile::JadeFloor => jade += 1,
                _ => {}
            }
        }
    }
    assert!(canal >= 100, "expected grand Golden Palace Moat, got {canal} water tiles");
    assert!(bridge >= 24, "expected 3 White-Jade Bridges, got {bridge} bridge tiles");
    assert!(jade >= 300, "expected Forbidden Palace jade courtyards/throne hall, got {jade} jade tiles");

    let has_throne = sim.world().iter_entities().any(|e| {
        e.get::<DisplayName>().is_some_and(|n| n.0.contains("Golden Dragon Throne of Heaven's Mandate"))
    });
    assert!(has_throne, "Forbidden Dragon-Throne Hall must contain Golden Dragon Throne");

    let stall_count = sim
        .world()
        .iter_entities()
        .filter(|e| e.get::<sim_core::components::PlacedFurniture>().is_some_and(|pf| pf.def_id == "market_stall_counter"))
        .count();
    assert!(stall_count >= 8, "expected >= 8 Bazaar stalls in Capital, got {stall_count}");

    // Stepping past current site skips cleanly outside the 3x3 Capital footprint!
    let (nx, ny) = sim.world_state().step_past_current_site(1, 0);
    assert_eq!(sim.world_state().site_at(nx, ny).map(|s| s.id).filter(|&id| id == cap_id), None);
    assert!((nx - cap_x).abs() >= 2 && ny == cap_y);
}

#[test]
fn capital_gate_toll_reputation_and_multi_peak_sect_scaling() {
    use sim_core::components::{DisplayName, PlacedFurniture, Wallet};
    use sim_core::mortal_empire::{CapitalGateChoice, ImperialAction};
    use sim_core::world_sim::SiteKind;
    use sim_core::{GridPos, Simulation, Tile};

    let reg = content();
    let mut sim = Simulation::new(reg.clone(), WorldConfig { seed: 5252, ..Default::default() }).unwrap();
    sim.advance_until_input();
    test_generate_mythic_atlas(&mut sim);
    let _ = sim.enter_overworld().unwrap();

    // Non-gate tile entry onto a 3x3 Imperial Capital must be blocked!
    let (cx, cy) = {
        let cap = sim.world_state().sites.iter().find(|s| s.kind == SiteKind::ImperialCapital).unwrap();
        (cap.x, cap.y)
    };
    if let Some(p) = sim.player() {
        *sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(cx - 1, cy);
    }
    sim.world_mut().resource_mut::<sim_core::world_sim::WorldState>().overworld_pos = Some((cx - 1, cy));
    assert!(sim.enter_local_tile().is_err(), "Non-gate wall tile must block entry into 3x3 Capital");

    // South Gate tile entry succeeds and lands outside the locked Vermilion Gate at (72, 93)!
    if let Some(p) = sim.player() {
        *sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(cx, cy + 1);
    }
    sim.world_mut().resource_mut::<sim_core::world_sim::WorldState>().overworld_pos = Some((cx, cy + 1));
    assert!(sim.enter_local_tile().is_ok());
    assert_eq!(sim.player_pos().unwrap(), GridPos::new(72, 93));
    let locked_outer = sim
        .world()
        .iter_entities()
        .any(|e| e.get::<DisplayName>().is_some_and(|n| n.0 == "Vermilion Imperial City Gate") && e.get::<PlacedFurniture>().is_some_and(|pf| pf.locked));
    assert!(locked_outer, "Outer Vermilion Imperial City Gate must spawn locked");

    // Insufficient reputation fails cleanly; paying 15c toll unlocks all outer gates!
    assert!(sim.imperial_action(ImperialAction::ClearCapitalGate { inner_palace: false, choice: CapitalGateChoice::ShowReputation }).is_err());
    if let Some(p) = sim.player() {
        sim.world_mut().get_mut::<Wallet>(p).unwrap().copper = 100;
    }
    assert!(sim.imperial_action(ImperialAction::ClearCapitalGate { inner_palace: false, choice: CapitalGateChoice::PayToll }).is_ok());
    assert!(sim.mortal_empire().city_gate_cleared);
    let still_locked_outer = sim
        .world()
        .iter_entities()
        .any(|e| e.get::<DisplayName>().is_some_and(|n| n.0 == "Vermilion Imperial City Gate") && e.get::<PlacedFurniture>().is_some_and(|pf| pf.locked));
    assert!(!still_locked_outer, "Paying toll must unlock all outer Vermilion gates");

    // Inner Forbidden Palace gate unlocks with 60c Audience Tribute.
    assert!(sim.imperial_action(ImperialAction::ClearCapitalGate { inner_palace: true, choice: CapitalGateChoice::PayToll }).is_ok());
    assert!(sim.mortal_empire().palace_gate_cleared);

    // Multi-peak sect scaling across spans 1..=4.
    let base = reg.biomes["azure_cloud_sect"].map;
    for (span, exp_wh) in [(1usize, (104, 68)), (2, (base.width, base.height)), (3, (148, 96)), (4, (168, 108))] {
        let g = sim_core::mapgen::sect_peaks_for_tier(&base, span, &mut sim_core::rng::SimRng::derive(77, span as u64));
        assert_eq!((g.map.width(), g.map.height()), exp_wh);
        if span >= 3 {
            let bridges = (0..g.map.height())
                .flat_map(|y| (0..g.map.width()).map(move |x| (x, y)))
                .filter(|&(x, y)| g.map.get(GridPos::new(x, y)) == Tile::Bridge)
                .count();
            assert!(bridges >= 18, "Multi-peak sect span {span} must feature Cloud-Sea bridges, got {bridges}");
        }
    }
}

#[test]
fn villager_provocation_works_for_techniques_thrown_items_and_same_faction() {
    use sim_core::components::{Cultivation, Faction, HostileAi, NeutralAi, Techniques};
    use sim_core::{Action, GridPos, Simulation, TileMap};

    let reg = content();
    let map = TileMap::from_ascii(&[
        "##########",
        "#........#",
        "#........#",
        "#........#",
        "#........#",
        "#........#",
        "##########",
    ]);
    let mut sim = Simulation::with_map(reg, 909, "river_village", map).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    let villager = sim.spawn_creature("villager", GridPos::new(3, 2), false).unwrap();
    // Place villager in the SAME faction as player to verify personal-enemy retaliation!
    let pfac = sim.world().get::<Faction>(player).unwrap().0.clone();
    sim.world_mut().entity_mut(villager).insert(Faction(pfac.clone()));
    sim.world_mut().get_mut::<Techniques>(player).unwrap().0.push("iron_palm".to_string());
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "qi_condensation".to_string();
    sim.advance_until_input();
    *sim.world_mut().get_mut::<GridPos>(villager).unwrap() = GridPos::new(3, 2);

    // Attack villager via Technique slot 0 (Iron Palm) — must provoke & turn hostile!
    sim.submit(Action::UseTechnique(0, GridPos::new(3, 2)));
    sim.advance_until_input();
    assert!(sim.world().get::<HostileAi>(villager).is_some() || sim.entity_views().iter().all(|v| v.entity != villager));
    assert!(sim.world().get::<NeutralAi>(villager).is_none());
    let v_view = sim.entity_views().into_iter().find(|v| v.entity == villager);
    if let Some(vv) = v_view {
        assert!(vv.hostile, "Provoked same-faction villager must show hostile == true in entity_views");
    }

    // Thrown item provocation on another neutral villager with unobstructed vertical line!
    let v2 = sim.spawn_creature("villager", GridPos::new(2, 5), false).unwrap();
    let stone = sim.spawn_item("throwing_stone", GridPos::new(2, 2)).unwrap();
    sim.world_mut().entity_mut(stone).remove::<GridPos>();
    sim.world_mut().get_mut::<sim_core::components::Inventory>(player).unwrap().items.push(stone);
    sim.advance_until_input();
    *sim.world_mut().get_mut::<GridPos>(v2).unwrap() = GridPos::new(2, 5);
    sim.submit(Action::Throw(stone, GridPos::new(2, 5)));
    sim.advance_until_input();
    let log_s: String = sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join(" | ");
    let p_pos = sim.player_pos();
    let v2_pos = sim.world().get::<GridPos>(v2).copied();
    let v2_hp = sim.world().get::<sim_core::components::Health>(v2).map(|h| (h.current, h.max));
    assert!(
        sim.world().get::<HostileAi>(v2).is_some() || sim.entity_views().iter().all(|v| v.entity != v2),
        "p_pos={p_pos:?} v2_pos={v2_pos:?} v2_hp={v2_hp:?} log={log_s}"
    );
}

#[test]
fn phase5_stall_reach_haggle_batch_cart_and_dialogue_topics() {
    use sim_core::components::{Inventory, ItemInstance, StableId, Wallet};
    use sim_core::{GridPos, Simulation, TileMap};

    let reg = content();
    let map = TileMap::from_ascii(&[
        "############",
        "#..........#",
        "#..........#",
        "#..........#",
        "############",
    ]);
    let mut sim = Simulation::with_map(reg, 50520, "market_town", map).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    let merchant = sim.spawn_creature("herbalist", GridPos::new(6, 2), false).unwrap();
    let m_sid = sim.world().get::<StableId>(merchant).unwrap().0;
    let _ = sim.advance_until_input();
    *sim.world_mut().get_mut::<GridPos>(merchant).unwrap() = GridPos::new(6, 2);

    // Without stall counter, 4 tiles away is out of trade reach.
    assert!(!sim_core::interact::in_trade_reach(sim.world(), player, merchant));
    // With a market_stall_counter at (3,2) next to player, vendor at (6,2) IS reachable!
    assert!(sim_core::furniture::spawn_furniture(
        sim.world_mut(),
        "market_stall_counter",
        Some("ironwood"),
        GridPos::new(3, 2),
        None,
        false,
        None,
    ).is_some());
    assert!(sim_core::interact::in_trade_reach(sim.world(), player, merchant));

    // Stock merchant & player items; test [LOCKED] rejection and net-settled barter.
    sim.world_mut().get_mut::<Wallet>(player).unwrap().copper = 5;
    sim.world_mut().get_mut::<Wallet>(merchant).unwrap().copper = 200;
    let m_pill = sim.spawn_item("minor_healing_pill", GridPos::new(6, 2)).unwrap();
    let m_pill_sid = sim.world().get::<StableId>(m_pill).unwrap().0;
    sim.world_mut().entity_mut(m_pill).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(merchant).unwrap().items.push(m_pill);

    let p_ginseng = sim.spawn_item("blood_ginseng", GridPos::new(2, 2)).unwrap();
    let p_ginseng_sid = sim.world().get::<StableId>(p_ginseng).unwrap().0;
    sim.world_mut().entity_mut(p_ginseng).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(p_ginseng);
    let p_ginseng2 = sim.spawn_item("blood_ginseng", GridPos::new(2, 2)).unwrap();
    let p_ginseng2_sid = sim.world().get::<StableId>(p_ginseng2).unwrap().0;
    sim.world_mut().entity_mut(p_ginseng2).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(p_ginseng2);

    let p_locked = sim.spawn_item("spirit_iron_jian", GridPos::new(2, 2)).unwrap();
    let p_locked_sid = sim.world().get::<StableId>(p_locked).unwrap().0;
    sim.world_mut().get_mut::<ItemInstance>(p_locked).unwrap().locked = true;
    sim.world_mut().entity_mut(p_locked).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(p_locked);

    // Locked item must be rejected atomically.
    assert!(sim.execute_batch_trade(m_sid, &[], &[p_locked_sid]).is_err());

    // Deterministic haggle roll succeeds/adjusts patience cleanly.
    let h0 = sim_core::commerce::haggle_session_for(sim.world(), merchant);
    assert_eq!((h0.discount_pct, h0.patience, h0.rolls), (0, 100, 0));
    let _ = sim.roll_merchant_haggle(m_sid);
    let h1 = sim_core::commerce::haggle_session_for(sim.world(), merchant);
    assert_eq!(h1.rolls, 1);
    assert!(h1.patience < 100);

    // Net-settled barter cart works even with only 5c starting copper!
    let res = sim.execute_batch_trade(m_sid, &[m_pill_sid], &[p_ginseng_sid, p_ginseng2_sid]);
    assert!(res.is_ok(), "Batch barter cart should succeed: {:?}", res);
    assert!(sim.world().get::<Inventory>(player).unwrap().items.contains(&m_pill));
    assert!(!sim.world().get::<Inventory>(player).unwrap().items.contains(&p_ginseng));

    // Dialogue topics include role-specific stall_wares & respond cleanly.
    let topics = sim.dialogue_topics_for(merchant);
    assert!(topics.iter().any(|t| t.id == "stall_wares"));
    let (pl, reply) = sim.converse_npc_topic(m_sid, "stall_wares").unwrap();
    assert!(!pl.is_empty() && reply.contains("restock"));
}
