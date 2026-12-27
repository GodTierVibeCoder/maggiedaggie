use sim_core::ascension_paths::{AscensionPathAction, AscensionPathsState, XinmoHostImpulse};
use sim_core::components::*;
use sim_core::content::ContentRegistry;
use sim_core::grid::{Direction, GridPos};
use sim_core::sim::WorldConfig;
use sim_core::species::{PlayableSpecies, is_socially_disguised};
use sim_core::{Action, CharacterSpec, Simulation};
use std::path::PathBuf;

fn mk_cult(realm: &str, stage: u8) -> Cultivation {
    Cultivation {
        realm: realm.to_string(),
        stage,
        progress: 0,
        method: None,
        breakthrough_aid: 0,
        heart_demon: 0,
        karma: 0,
        golden_core_grade: None,
        pill_repeats: Default::default(),
        last_spar_day: 0,
        last_train_day: 0,
    }
}

fn free_adj(sim: &Simulation, origin: GridPos) -> GridPos {
    let tm = sim.world().resource::<sim_core::grid::TileMap>();
    Direction::ALL
        .into_iter()
        .map(|d| origin.step(d))
        .find(|pos| {
            tm.is_walkable(*pos)
                && !sim
                    .world()
                    .iter_entities()
                    .any(|e| e.contains::<BlocksMovement>() && e.get::<GridPos>() == Some(pos))
        })
        .unwrap_or(origin)
}

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn xinmo_sim(seed: u64) -> Simulation {
    Simulation::new(
        content(),
        WorldConfig {
            seed,
            character: Some(CharacterSpec {
                name: Some("Night-Mirror".to_string()),
                scenario: Some("parasitic_heart_demon".to_string()),
                unbound_sandbox: true,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .expect("spawn parasitic_heart_demon")
}

#[test]
fn parasitic_scenario_starts_riding_real_host_invisible_to_guards_and_steerable() {
    let mut sim = xinmo_sim(20401);
    let p = sim.player().expect("player");
    assert_eq!(sim.player_species(), PlayableSpecies::HeartDemon);
    let ap = sim.ascension_paths();
    assert!(ap.xinmo.riding_host, "should start riding a live host");
    assert!(!ap.xinmo.seized_body);
    let hsid = ap.xinmo.host_sid.expect("host_sid set");
    assert!(is_socially_disguised(sim.world(), p), "riding host conceals parasite from orthodox guards");
    assert!(sim.world().get::<BlocksMovement>(p).is_none(), "riding parasite should not block movement");

    // Verify player sprite_tags include xinmo_riding_hidden and host gets aura_demonic.
    let views = sim.entity_views();
    let pview = views.iter().find(|v| v.is_player).expect("player view");
    assert!(pview.sprite_tags.iter().any(|t| t == "xinmo_riding_hidden"));
    let hview = views.iter().find(|v| v.id.0 == hsid).expect("host view");
    assert!(hview.sprite_tags.iter().any(|t| t == "aura_demonic"));

    // Steer host by moving onto a free adjacent tile.
    let start = sim.player_pos().unwrap();
    let mut moved_to = None;
    for dir in Direction::ALL {
        let next = start.step(dir);
        if sim.world().resource::<sim_core::grid::TileMap>().is_walkable(next)
            && !sim.world().iter_entities().any(|e| e.contains::<BlocksMovement>() && e.get::<GridPos>() == Some(&next))
        {
            sim.submit(Action::Move(dir));
            sim.advance();
            moved_to = Some(next);
            break;
        }
    }
    if let Some(target) = moved_to {
        assert_eq!(sim.player_pos().unwrap(), target);
        let hpos = sim
            .world()
            .iter_entities()
            .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == hsid))
            .and_then(|e| e.get::<GridPos>().copied())
            .expect("host still alive");
        assert_eq!(hpos, target, "host should follow steered footsteps");
    }

    // Set host impulse and confirm detach/re-enter.
    sim.set_xinmo_host_impulse(XinmoHostImpulse::SeekSolitude).expect("set impulse");
    assert_eq!(sim.ascension_paths().xinmo.whisper_impulse, XinmoHostImpulse::SeekSolitude);
    sim.detach_from_live_host().expect("detach");
    assert!(!sim.ascension_paths().xinmo.riding_host);
    assert!(sim.world().get::<BlocksMovement>(p).is_some());
}

#[test]
fn conquering_mind_sea_steals_real_npc_body_portrait_realm_gear_and_despawns_original() {
    let mut sim = xinmo_sim(20402);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().unwrap();
    let spot = free_adj(&sim, ppos);

    let target = sim.spawn_creature("sect_elder", spot, false).expect("spawn target elder");
    let target_sid = sim.world().get::<StableId>(target).unwrap().0;
    let elder_port = sim_core::portrait::build_custom_portrait(sim.content(), 99123, 0, Persona { sex: Sex::Male, age: 68 }, PlayableSpecies::Human, None).expect("portrait");
    let loot_item = sim.spawn_item("spirit_stone", GridPos::default()).expect("spawn stone");
    let loot_item_sid = sim.world().get::<StableId>(loot_item).unwrap().0;
    sim.world_mut().entity_mut(loot_item).remove::<GridPos>();
    sim.world_mut().entity_mut(target).insert((
        DisplayName("Elder Mu Chen".to_string()),
        mk_cult("core_formation", 2),
        Faction("azure_cloud_sect".to_string()),
        Wallet { copper: 77, ..Default::default() },
        elder_port.clone(),
    ));
    sim.world_mut().get_mut::<Inventory>(target).unwrap().items.push(loot_item);
    let friend = sim.spawn_creature("villager", ppos.step(Direction::W), false).expect("spawn friend");
    let friend_sid = sim.world().get::<StableId>(friend).unwrap().0;
    sim.world_mut()
        .resource_mut::<sim_core::social::SocialGraph>()
        .bond(StableId(target_sid), StableId(friend_sid), sim_core::social::Bond::Friend);

    sim.anchor_live_host_target(target_sid).expect("anchor elder");
    assert!(sim.ascension_paths().xinmo.riding_host);
    // Push erosion >= 85% via whispers.
    for _ in 0..4 {
        sim.ascension_path_action(AscensionPathAction::WhisperHostFlaw).expect("whisper");
    }
    assert!(sim.ascension_paths().xinmo.erosion >= 85);

    let copper_before = sim.world().get::<Wallet>(p).map_or(0, |w| w.copper);
    sim.ascension_path_action(AscensionPathAction::EnterMindSea).expect("enter mind sea");
    sim.ascension_path_action(AscensionPathAction::ConquerOrExitMindSea).expect("conquer mind sea");

    let ap = sim.ascension_paths();
    assert!(!ap.xinmo.riding_host);
    assert!(ap.xinmo.seized_body);
    assert!(ap.xinmo.stolen_identity_active);
    assert_eq!(ap.xinmo.vessels_claimed, 1);
    assert_eq!(sim.world().get::<DisplayName>(p).unwrap().0, "Elder Mu Chen");
    assert_eq!(sim.world().get::<Cultivation>(p).unwrap().realm, "core_formation");
    assert_eq!(sim.world().get::<Faction>(p).unwrap().0, "azure_cloud_sect");
    assert_eq!(sim.world().get::<Portrait>(p).unwrap(), &elder_port);
    assert!(sim.world().get::<Wallet>(p).unwrap().copper >= copper_before + 77);
    let has_stolen_loot = sim
        .world()
        .get::<Inventory>(p)
        .unwrap()
        .items
        .iter()
        .any(|&it| sim.world().get::<StableId>(it).is_some_and(|s| s.0 == loot_item_sid));
    assert!(has_stolen_loot, "victim's carried item must transfer into player's inventory by StableId");
    let original_still_exists = sim
        .world()
        .iter_entities()
        .any(|e| e.id() != p && e.get::<StableId>().is_some_and(|s| s.0 == target_sid));
    assert!(!original_still_exists, "original NPC must be despawned after takeover");

    let psid = sim.world().get::<StableId>(p).unwrap().0;
    let remapped = sim
        .world()
        .resource::<sim_core::social::SocialGraph>()
        .get(StableId(psid), StableId(friend_sid))
        .is_some_and(|r| r.bonds.contains(&sim_core::social::Bond::Friend));
    assert!(remapped, "victim's Friend bond must transfer onto the player");
}

#[test]
fn real_npc_demon_seeds_ripen_allow_targeted_body_hop_and_cheat_death() {
    let mut sim = xinmo_sim(20403);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().unwrap();
    let s1 = sim.spawn_creature("merchant", ppos.step(Direction::N), false).expect("spawn merchant");
    let s1_sid = sim.world().get::<StableId>(s1).unwrap().0;
    sim.world_mut().entity_mut(s1).insert((
        DisplayName("Merchant Zhou".to_string()),
        mk_cult("foundation_establishment", 1),
    ));

    let s2 = sim.spawn_creature("herbalist", ppos.step(Direction::S), false).expect("spawn herbalist");
    let s2_sid = sim.world().get::<StableId>(s2).unwrap().0;
    sim.world_mut().entity_mut(s2).insert((
        DisplayName("Herbalist Lin".to_string()),
        mk_cult("core_formation", 1),
    ));

    sim.plant_demon_seed_on(s1_sid).expect("plant seed 1");
    sim.plant_demon_seed_on(s2_sid).expect("plant seed 2");
    assert_eq!(sim.ascension_paths().xinmo.seeded_hosts.len(), 2);
    assert_eq!(sim.ascension_paths().xinmo.demon_seeds, 2);

    // Advance one day and confirm ripening (+10%).
    sim_core::world_depth::tick_world_depth_day(sim.world_mut(), 2);
    let r1 = sim.ascension_paths().xinmo.seeded_hosts[0].ripeness;
    assert_eq!(r1, 25, "seeds should ripen +10% per day");

    // Ripen seed 2 above seed 1 so death-escape selects it automatically.
    sim.world_mut().resource_mut::<AscensionPathsState>().xinmo.seeded_hosts[1].ripeness = 80;
    sim.body_hop_to_seed(s1_sid).expect("targeted body hop into Merchant Zhou");
    assert_eq!(sim.world().get::<DisplayName>(p).unwrap().0, "Merchant Zhou");
    assert_eq!(sim.ascension_paths().xinmo.seeded_hosts.len(), 1);
    assert_eq!(sim.ascension_paths().xinmo.demon_seeds, 1);

    // Trigger lethal damage via seed escape helper and verify cheat-death works!
    sim.world_mut().get_mut::<Health>(p).unwrap().current = 0;
    let escaped = sim_core::ascension_paths::try_xinmo_seed_escape_on_death(sim.world_mut(), p);
    assert!(escaped, "Xinmo should escape death into remaining Demon-Seed");
    assert!(sim.world().get::<Dead>(p).is_none());
    assert_eq!(sim.world().get::<DisplayName>(p).unwrap().0, "Herbalist Lin");
    assert_eq!(sim.world().get::<Cultivation>(p).unwrap().realm, "core_formation");
    assert_eq!(sim.ascension_paths().xinmo.masquerade, 78);
    assert_eq!(sim.ascension_paths().xinmo.seeded_hosts.len(), 0);
    assert!(sim.world().get::<Health>(p).unwrap().current > 0);
}

#[test]
fn social_masquerade_decays_near_elders_and_demonic_casts_and_unmasks_below_35() {
    let mut sim = xinmo_sim(20404);
    let p = sim.player().expect("player");
    sim.detach_from_live_host().expect("detach");
    {
        let mut ap = sim.world_mut().resource_mut::<AscensionPathsState>();
        ap.xinmo.seized_body = true;
        ap.xinmo.stolen_identity_active = true;
        ap.xinmo.masquerade = 42;
    }
    let ppos = sim.player_pos().unwrap();
    let elder_spot = free_adj(&sim, ppos);
    let elder = sim.spawn_creature("sect_elder", elder_spot, false).expect("spawn elder");
    sim.world_mut().entity_mut(elder).insert(mk_cult("core_formation", 1));
    sim.world_mut().get_mut::<Qi>(p).unwrap().current = 20;

    // Witnessed demonic AoE cast drops masquerade -12% -> 30% (unmasked!).
    sim.cast_mass_whisper_aura().expect("cast mass whisper");
    assert_eq!(sim.ascension_paths().xinmo.masquerade, 30);
    assert!(!is_socially_disguised(sim.world(), p), "below 35% masquerade must expose Xinmo");

    // Verify social tick near an elder also decays masquerade at tick 40.
    sim.world_mut().resource_mut::<AscensionPathsState>().xinmo.masquerade = 60;
    sim.world_mut().resource_mut::<sim_core::systems::GameTime>().ticks = 40;
    sim_core::species::tick_species(sim.world_mut());
    assert!(sim.ascension_paths().xinmo.masquerade < 60, "elder scrutiny must erode masquerade");
}

#[test]
fn heart_demon_gets_turn1_dialogue_whispers_and_dialogue_chips_work() {
    let mut sim = xinmo_sim(20405);
    let p = sim.player().expect("player");
    sim.world_mut().get_mut::<Cultivation>(p).unwrap().heart_demon = 0;
    let ppos = sim.player_pos().unwrap();
    let npc = sim.spawn_creature("villager", ppos.step(Direction::E), false).expect("npc");
    let npc_sid = sim.world().get::<StableId>(npc).unwrap().0;

    let (_, reply) = sim
        .dialogue_heart_demon_whisper(npc_sid, 0)
        .expect("HeartDemon species must unlock Turn-1 crimson whispers even at 0 HD");
    assert!(reply.contains("18c"));

    // Plant seed and re-anchor via species API matching dialogue chips.
    sim.plant_demon_seed_on(npc_sid).expect("plant seed chip");
    assert!(sim.ascension_paths().xinmo.seeded_hosts.iter().any(|s| s.sid == npc_sid));
    sim.anchor_live_host_target(npc_sid).expect("anchor host chip");
    assert_eq!(sim.ascension_paths().xinmo.host_sid, Some(npc_sid));
    assert!(sim.ascension_paths().xinmo.riding_host);
}

#[test]
fn xinmo_overhaul_save_load_roundtrip_preserves_host_impulse_and_seeded_vessels() {
    let mut sim = xinmo_sim(20406);
    let p = sim.player().expect("player");
    let ppos = sim.player_pos().unwrap();
    let npc = sim.spawn_creature("merchant", ppos.step(Direction::N), false).expect("npc");
    let npc_sid = sim.world().get::<StableId>(npc).unwrap().0;
    sim.world_mut().entity_mut(npc).insert(DisplayName("Seeded Merchant".to_string()));
    sim.plant_demon_seed_on(npc_sid).expect("plant seed");
    sim.set_xinmo_host_impulse(XinmoHostImpulse::ProvokeRival).expect("set impulse");
    sim.world_mut().resource_mut::<AscensionPathsState>().xinmo.erosion = 68;
    let saved_host_sid = sim.ascension_paths().xinmo.host_sid;
    let _ = p;

    let save = sim.save();
    let json = save.to_json();
    let parsed = sim_core::SaveGame::from_json(&json).expect("deserialize");
    let loaded = Simulation::load(content(), &parsed).expect("load save");
    let ap = loaded.ascension_paths();
    assert!(ap.xinmo.riding_host);
    assert_eq!(ap.xinmo.host_sid, saved_host_sid);
    assert_eq!(ap.xinmo.whisper_impulse, XinmoHostImpulse::ProvokeRival);
    assert_eq!(ap.xinmo.erosion, 68);
    assert_eq!(ap.xinmo.seeded_hosts.len(), 1);
    assert_eq!(ap.xinmo.seeded_hosts[0].name, "Seeded Merchant");
    assert_eq!(ap.xinmo.demon_seeds, 1);
}
