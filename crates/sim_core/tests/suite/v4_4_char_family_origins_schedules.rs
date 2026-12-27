//! Integration tests for V4.5: expanded roots/physiques/origins, custom family & clan designer,
//! and 4-phase NPC daily schedules with night sleeping vision vs. night-watch patrols.

use sim_core::components::{Companion, DisplayName, Inventory, NpcSchedule, StableId, Viewshed};
use sim_core::family::ClanState;
use sim_core::oaths::ObsessionLedger;
use sim_core::scenarios::sorted_scenarios;
use sim_core::social::{Bond, SocialGraph};
use sim_core::systems::{GameTime, TimeOfDay};
use sim_core::world_sim::WorldState;
use sim_core::{
    Action, CharacterSpec, ContentRegistry, CustomFamilyMemberSpec, CustomFamilyRelation, FamilyStartPlacement,
    GridPos, SaveGame, Simulation, WorldConfig, character_backgrounds,
};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn expanded_roots_physiques_backgrounds_and_scenarios_validate_and_spawn() {
    let reg = content();
    assert!(reg.spirit_roots.len() >= 21, "expected >= 21 spirit roots, got {}", reg.spirit_roots.len());
    assert!(reg.physiques.len() >= 18, "expected >= 18 physiques, got {}", reg.physiques.len());
    assert_eq!(character_backgrounds().len(), 16, "expected 16 character backgrounds");

    let scenarios = sorted_scenarios(&reg);
    assert_eq!(scenarios.len(), 32, "expected 32 curated scenarios");

    // Verify new roots, physiques, and a newly added scenario spawn cleanly together.
    let mut sim = Simulation::new(
        reg,
        WorldConfig {
            seed: 451,
            character: Some(CharacterSpec {
                scenario: Some("town_master_carpenter".to_string()),
                background: Some("master_artisan".to_string()),
                spirit_root: Some("metal_heavenly_root".to_string()),
                physique: Some("dragon_scale_marrow".to_string()),
                unbound_sandbox: true,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .expect("v4.5 expanded build spawns cleanly");
    sim.advance_until_input();
    assert!(sim.player().is_some());
}

#[test]
fn custom_family_and_clan_designer_populates_bonds_obsessions_world_npcs_and_tablets() {
    let reg = content();
    let spec = CharacterSpec {
        name: Some("Shen Wuming".to_string()),
        clan_name: Some("Shen of Willow Ford".to_string()),
        scenario: Some("lone_wanderer".to_string()),
        custom_family: vec![
            CustomFamilyMemberSpec {
                name: "Shen Yue".to_string(),
                sex: sim_core::components::Sex::Female,
                age: 19,
                relation: CustomFamilyRelation::SwornSibling,
                spirit_root: Some("dual_wood_water".to_string()),
                obsessive: true,
                placement: FamilyStartPlacement::TravelCompanion,
                ..Default::default()
            },
            CustomFamilyMemberSpec {
                name: "Lin Qinghe".to_string(),
                sex: sim_core::components::Sex::Female,
                age: 22,
                relation: CustomFamilyRelation::Spouse,
                spirit_root: Some("ice_root".to_string()),
                obsessive: false,
                placement: FamilyStartPlacement::HomeSettlement,
                ..Default::default()
            },
            CustomFamilyMemberSpec {
                name: "Elder Mu Cang".to_string(),
                sex: sim_core::components::Sex::Male,
                age: 66,
                relation: CustomFamilyRelation::Master,
                spirit_root: None,
                obsessive: false,
                placement: FamilyStartPlacement::DistantSect,
                ..Default::default()
            },
            CustomFamilyMemberSpec {
                name: "Patriarch Shen Lie".to_string(),
                sex: sim_core::components::Sex::Male,
                age: 88,
                relation: CustomFamilyRelation::Parent,
                spirit_root: None,
                obsessive: false,
                placement: FamilyStartPlacement::AncestralTablet,
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let mut sim = Simulation::new(
        reg,
        WorldConfig {
            seed: 452,
            character: Some(spec),
            ..Default::default()
        },
    )
    .expect("custom family simulation created");
    sim.advance_until_input();

    let player = sim.player().expect("player");
    let player_sid = sim.world().get::<StableId>(player).unwrap().0;

    // Clan name & ancestor tablet recorded + item in inventory.
    let clan = sim.world().resource::<ClanState>();
    assert_eq!(clan.name, "Shen of Willow Ford");
    assert!(clan.ancestors.iter().any(|a| a.name == "Patriarch Shen Lie"));
    let has_tablet = sim
        .world()
        .get::<Inventory>(player)
        .unwrap()
        .items
        .iter()
        .any(|&it| {
            sim.world()
                .get::<sim_core::components::ItemKind>(it)
                .is_some_and(|k| k.0 == "ancestral_spirit_tablet")
        });
    assert!(has_tablet, "ancestral_spirit_tablet should be placed in player's bag");

    // Distant Sect elder exists in WorldState.npcs and holds reciprocal Master bond.
    let master_bg = sim
        .world()
        .resource::<WorldState>()
        .npcs
        .iter()
        .find(|n| n.name == "Elder Mu Cang")
        .expect("distant master should exist in WorldState.npcs");
    let social = sim.world().resource::<SocialGraph>();
    assert!(
        social
            .get(StableId(player_sid), StableId(master_bg.id))
            .is_some_and(|r| r.bonds.contains(&Bond::Master)),
        "player -> Elder Mu Cang should hold Bond::Master"
    );

    // Local TravelCompanion holds Companion, SwornSibling bond, and ObsessionLedger entry.
    let yue = sim
        .world()
        .iter_entities()
        .find(|e| e.get::<DisplayName>().is_some_and(|n| n.0 == "Shen Yue"))
        .expect("Shen Yue spawned on local map");
    let yue_sid = yue.get::<StableId>().unwrap().0;
    assert_eq!(yue.get::<Companion>().map(|c| c.leader), Some(player_sid));
    assert!(social.get(StableId(player_sid), StableId(yue_sid)).is_some_and(|r| r.bonds.contains(&Bond::SwornSibling)));
    assert!(sim.world().resource::<ObsessionLedger>().0.contains_key(&yue_sid));

    // Local HomeSettlement Spouse exists without Companion attachment.
    let qinghe = sim
        .world()
        .iter_entities()
        .find(|e| e.get::<DisplayName>().is_some_and(|n| n.0 == "Lin Qinghe"))
        .expect("Lin Qinghe spawned in home settlement");
    let qinghe_sid = qinghe.get::<StableId>().unwrap().0;
    assert!(!qinghe.contains::<Companion>());
    assert!(social.get(StableId(player_sid), StableId(qinghe_sid)).is_some_and(|r| r.bonds.contains(&Bond::Spouse)));
}

#[test]
fn settlement_npcs_follow_four_phase_schedules_and_roundtrip_save() {
    let reg = content();
    let mut sim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 453,
            biome: Some("market_town".to_string()),
            ..Default::default()
        },
    )
    .expect("market_town spawns");
    sim.advance_until_input();

    let mut scheduled_raw: Vec<(sim_core::Entity, u64, NpcSchedule)> = sim
        .world()
        .iter_entities()
        .filter_map(|e| Some((e.id(), e.get::<StableId>().map_or(0, |s| s.0), *e.get::<NpcSchedule>()?)))
        .collect();
    scheduled_raw.sort_by_key(|(_, sid, _)| *sid);
    let scheduled: Vec<(sim_core::Entity, NpcSchedule)> =
        scheduled_raw.into_iter().map(|(id, _, s)| (id, s)).collect();
    assert!(scheduled.len() >= 3, "expected >= 3 scheduled settlement NPCs, got {}", scheduled.len());

    let (watch_ent, watch_sched) = scheduled
        .iter()
        .find(|(_, s)| s.night_watch)
        .copied()
        .expect("expected at least one night_watch patrol NPC");
    let (sleeper_ent, sleeper_sched) = scheduled
        .iter()
        .find(|(_, s)| !s.night_watch)
        .copied()
        .expect("expected a non-watch sleeping villager");

    // Place sleeper distant from work_pos during Day and advance turns to verify routing toward work_pos.
    let distant = GridPos::new(
        (sleeper_sched.work_pos.x + 4).min(sim.tile_map().width() - 3),
        sleeper_sched.work_pos.y,
    );
    if sim.tile_map().is_walkable(distant)
        && !sim.tile_map().get(distant).is_water()
        && let Some(path_before) = sim
            .tile_map()
            .find_dry_preferred_path(distant, sleeper_sched.work_pos, |_| false)
            .map(|p| p.len())
    {
        sim.world_mut().entity_mut(sleeper_ent).insert(distant);
        sim.world_mut().resource_mut::<GameTime>().ticks = 160;
        for _ in 0..8 {
            sim.submit(Action::Wait);
            sim.advance_until_input();
        }
        let after_pos = *sim.world().get::<GridPos>(sleeper_ent).unwrap();
        let path_after = sim
            .tile_map()
            .find_dry_preferred_path(after_pos, sleeper_sched.work_pos, |_| false)
            .map_or(usize::MAX, |p| p.len());
        assert!(
            path_after <= path_before,
            "scheduled NPC should follow path toward work_pos during Day (path {path_before} -> {path_after})"
        );
    }

    // Place sleeper next to their bed and jump to Night; advance one turn so update_vision runs.
    sim.world_mut().entity_mut(sleeper_ent).insert(sleeper_sched.bed_pos);
    sim.world_mut().resource_mut::<GameTime>().ticks = 720;
    assert_eq!(sim.world().resource::<GameTime>().time_of_day(), TimeOfDay::Night);

    sim.submit(Action::Wait);
    sim.advance_until_input();

    // Check computed night vision radius via Viewshed bounds on both NPCs.
    let sleeper_pos = *sim.world().get::<GridPos>(sleeper_ent).unwrap();
    let sleeper_vis = sim.world().get::<Viewshed>(sleeper_ent).unwrap();
    let max_sleeper_cheb = sleeper_vis
        .visible
        .iter()
        .map(|p| p.chebyshev(sleeper_pos))
        .max()
        .unwrap_or(0);
    assert!(
        max_sleeper_cheb <= 2,
        "sleeping villager indoor night vision must be <= 2, got {}",
        max_sleeper_cheb
    );

    let watch_pos = *sim.world().get::<GridPos>(watch_ent).unwrap();
    let watch_vis = sim.world().get::<Viewshed>(watch_ent).unwrap();
    let max_watch_cheb = watch_vis
        .visible
        .iter()
        .map(|p| p.chebyshev(watch_pos))
        .max()
        .unwrap_or(0);
    assert!(
        max_watch_cheb >= 5,
        "night-watch lantern patrol should retain extended vision radius >= 5, got {}",
        max_watch_cheb
    );

    // Save/load preserves NpcSchedule + GameTime cleanly.
    let save_json = sim.save().to_json();
    let mut loaded = Simulation::load(reg, &SaveGame::from_json(&save_json).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), sim.state_hash());
    let loaded_scheds: Vec<NpcSchedule> = loaded
        .world()
        .iter_entities()
        .filter_map(|e| e.get::<NpcSchedule>().copied())
        .collect();
    assert_eq!(loaded_scheds.len(), scheduled.len());
    assert!(watch_sched.work_pos != GridPos::new(-1, -1));
}
