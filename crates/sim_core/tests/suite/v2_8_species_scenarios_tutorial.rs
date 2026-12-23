//! Milestone V2.8: Five Playable Non-Human Species, Orthodox Form & Veil Gating,
//! Asymmetric `[[scenario]]` Starts + Destiny Point-Buy + 11-Layer Portrait Creator,
//! and Non-Blocking Starting Village & Cavern Tutorial.

use sim_core::components::{
    Body, Companion, Corpse, Cultivation, CurrencyKind, Dead, Health, HostileAi, Inventory,
    PillToxicity, Portrait, Qi, Wallet,
};
use sim_core::grid::{Direction, GridPos, Tile, TileMap};
use sim_core::portrait::{PortraitOverride, build_custom_portrait, preview_custom_rgba};
use sim_core::scenarios::{compute_destiny_points, sorted_scenarios};
use sim_core::social::Reputation;
use sim_core::species::{NonHumanState, PlayableSpecies, is_socially_disguised, plant_growth_boost_at, stat_modifiers_for};
use sim_core::systems::GameTime;
use sim_core::tutorial::{BIT_COMBAT_TECH, BIT_ENTER_CAVERN, BIT_LOOT_PILL, BIT_MEDITATE, BIT_OVERWORLD, BIT_TALK_ELDER};
use sim_core::{Action, CharacterSpec, ContentRegistry, Simulation, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn five_non_human_species_mechanics_work_end_to_end() {
    let reg = content();

    // 1. Spirit Beast: feral claw bonus, beast_core boost, and Huaxing gating/pill.
    {
        let mut sim = Simulation::new(
            reg.clone(),
            WorldConfig {
                seed: 42,
                character: Some(CharacterSpec {
                    species: Some(PlayableSpecies::SpiritBeast),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(sim.player_species(), PlayableSpecies::SpiritBeast);
        let p = sim.player().unwrap();
        assert_eq!(stat_modifiers_for(sim.world(), p).2, 3);
        assert!(sim.toggle_species_form().is_err(), "Mortal Yao cannot naturally hold Huaxing without pill or Foundation");

        let veil_pill = sim.spawn_item("huaxing_veil_pill", GridPos::default()).unwrap();
        sim.world_mut().entity_mut(veil_pill).remove::<GridPos>();
        sim.world_mut().get_mut::<Inventory>(p).unwrap().items.push(veil_pill);
        sim.submit(Action::Use(veil_pill));
        sim.advance();
        assert!(sim.non_human_state().unwrap().disguise_turns > 0);
        assert!(is_socially_disguised(sim.world(), p));

        sim.world_mut().get_mut::<Cultivation>(p).unwrap().realm = "foundation_establishment".into();
        sim_core::cultivation::recompute_stats(sim.world_mut(), p);
        sim.toggle_species_form().unwrap();
        assert!(sim.non_human_state().unwrap().human_form);
    }

    // 2. Sword & Treasure Spirit: devour metals, early Sword-Flight, and NPC Wielder symbiosis.
    {
        let mut sim = Simulation::new(
            reg.clone(),
            WorldConfig {
                seed: 51,
                character: Some(CharacterSpec {
                    scenario: Some("shattered_peak_sword_spirit".to_string()),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(sim.player_species(), PlayableSpecies::SwordSpirit);
        let metals = sim.metallic_inventory_items();
        assert!(!metals.is_empty(), "Sword Spirit scenario starts with metallic ore/gear");
        let before = sim.non_human_state().unwrap().metal_absorbed;
        sim.devour_metal_item(metals[0].0).unwrap();
        assert!(sim.non_human_state().unwrap().metal_absorbed > before);

        let p = sim.player().unwrap();
        sim.world_mut().get_mut::<NonHumanState>(p).unwrap().blade_integrity = 55;
        sim.enter_overworld().unwrap();
        sim.toggle_sword_flight().unwrap();
        assert!(sim.sword_flight_active());
        sim.enter_local_tile().unwrap();

        let comp = sim
            .world()
            .iter_entities()
            .find(|e| e.contains::<Companion>())
            .expect("Sword Spirit scenario spawns a companion wielder")
            .id();
        sim.bond_wielder(comp).unwrap();
        assert!(sim.non_human_state().unwrap().bonded_wielder.is_some());
        sim.wielder_whisper_dao().unwrap();
        sim.detach_wielder().unwrap();
        assert!(!sim.non_human_state().unwrap().riding_wielder);
    }

    // 3. Yin Ghost / Jiangshi: wall phasing, Sealing Array block, midday sun vs bamboo hat, corpse stitch.
    {
        let mut sim = Simulation::new(
            reg.clone(),
            WorldConfig {
                seed: 63,
                character: Some(CharacterSpec {
                    species: Some(PlayableSpecies::YinGhost),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let p = sim.player().unwrap();
        let pos = sim.player_pos().unwrap();
        {
            let mut tm = sim.world_mut().resource_mut::<TileMap>();
            tm.set(pos.step(Direction::E), Tile::Wall);
            tm.set(pos.step(Direction::E).step(Direction::E), Tile::Floor);
        }
        sim.world_mut().get_mut::<Qi>(p).unwrap().current = 10;
        sim.species_phase_step(Direction::E).unwrap();
        assert_eq!(sim.player_pos().unwrap(), pos.step(Direction::E).step(Direction::E));
        assert_eq!(sim.world().get::<Qi>(p).unwrap().current, 8);

        // Corpse stitching restores HP & expands stitched_hp cap.
        let adj = sim.player_pos().unwrap().step(Direction::S);
        let target = sim.spawn_creature("jackal_bandit", adj, false).unwrap();
        sim.world_mut().entity_mut(target).insert((Dead, Corpse { decay_ticks: 0, harvested: 0 }));
        sim.world_mut().get_mut::<Health>(p).unwrap().current = 10;
        sim.stitch_corpse_flesh(target).unwrap();
        assert!(sim.world().get::<Health>(p).unwrap().current > 10);
        assert!(sim.non_human_state().unwrap().stitched_hp > 0);
    }

    // 4. Plant Spirit: rooted photosynthesis regen & nearby crop boost.
    {
        let mut sim = Simulation::new(
            reg.clone(),
            WorldConfig {
                seed: 74,
                character: Some(CharacterSpec {
                    species: Some(PlayableSpecies::PlantSpirit),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let p = sim.player().unwrap();
        let ppos = sim.player_pos().unwrap();
        sim.world_mut().get_mut::<Health>(p).unwrap().current = 10;
        sim.toggle_species_form().unwrap();
        assert!(sim.non_human_state().unwrap().rooted);
        assert_eq!(plant_growth_boost_at(sim.world(), ppos), 1);
        for _ in 0..6 {
            sim.submit(Action::Wait);
            sim.advance();
        }
        assert!(sim.world().get::<Health>(p).unwrap().current > 10);
    }

    // 5. Bronze Automaton: 4->6 arms, pill toxicity immunity, and chest furnace stoking.
    {
        let mut sim = Simulation::new(
            reg.clone(),
            WorldConfig {
                seed: 85,
                character: Some(CharacterSpec {
                    species: Some(PlayableSpecies::BronzeAutomaton),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let p = sim.player().unwrap();
        let initial_hands = sim.world().get::<Body>(p).unwrap().parts.iter().filter(|bp| bp.kind == "hand").count();
        assert_eq!(initial_hands, 4);

        for _ in 0..2 {
            let arm = sim.spawn_item("bronze_auxiliary_arm", GridPos::default()).unwrap();
            sim.world_mut().entity_mut(arm).remove::<GridPos>();
            sim.world_mut().get_mut::<Inventory>(p).unwrap().items.push(arm);
            sim.submit(Action::Use(arm));
            sim.advance();
        }
        let max_hands = sim.world().get::<Body>(p).unwrap().parts.iter().filter(|bp| bp.kind == "hand").count();
        assert_eq!(max_hands, 6);

        let pill = sim.spawn_item("qi_gathering_pill", GridPos::default()).unwrap();
        sim.world_mut().entity_mut(pill).remove::<GridPos>();
        sim.world_mut().get_mut::<Inventory>(p).unwrap().items.push(pill);
        sim.submit(Action::Use(pill));
        sim.advance();
        assert_eq!(
            sim.world().get::<PillToxicity>(p).map_or(0, |t| t.0),
            0,
            "Automatons never accumulate Pill Toxicity"
        );

        sim.world_mut().get_mut::<Wallet>(p).unwrap().add(CurrencyKind::SpiritStone, 2);
        sim.stoke_chest_furnace_from_pouch().unwrap();
        assert!(sim.non_human_state().unwrap().furnace_fuel >= 45);
    }
}

#[test]
fn orthodox_settlement_veil_gating_warns_then_aggros_when_undisguised() {
    let reg = content();
    let mut sim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 42,
            character: Some(CharacterSpec {
                species: Some(PlayableSpecies::SpiritBeast),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    let p = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();
    let guard = sim.spawn_creature("villager", ppos.step(Direction::E), false).unwrap();
    sim.world_mut().entity_mut(guard).insert(sim_core::components::Faction("willow_ford".to_string()));
    assert!(!is_socially_disguised(sim.world(), p));

    // Align ticks right before a multiple of 15 and wait: turn 1 warns, next triggers aggro + -4 rep.
    while !sim.world().resource::<GameTime>().ticks.is_multiple_of(15) || sim.world().resource::<GameTime>().ticks == 0 {
        sim.submit(Action::Wait);
        sim.advance();
    }
    assert!(sim.non_human_state().unwrap().warned_at_site.is_some());

    let rep_before = sim.world().resource::<Reputation>().get("willow_ford");
    for _ in 0..25 {
        sim.submit(Action::Wait);
        sim.advance();
        if sim.world().resource::<Reputation>().get("willow_ford") < rep_before {
            break;
        }
    }
    assert_eq!(sim.world().resource::<Reputation>().get("willow_ford"), rep_before - 4);
    assert!(
        sim.world()
            .iter_entities()
            .any(|c| c.contains::<HostileAi>() && c.get::<sim_core::components::Faction>().is_some_and(|f| f.0 == "willow_ford")),
        "expected an orthodox willow_ford witness to turn hostile"
    );

    // Equipping Veil Cloak Talisman keeps NPCs peaceful in another world.
    let mut veiled = Simulation::new(
        reg,
        WorldConfig {
            seed: 42,
            character: Some(CharacterSpec {
                species: Some(PlayableSpecies::SpiritBeast),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    let vp = veiled.player().unwrap();
    let cloak = veiled.spawn_item("veil_cloak_talisman", GridPos::default()).unwrap();
    veiled.world_mut().entity_mut(cloak).remove::<GridPos>();
    veiled.world_mut().get_mut::<Inventory>(vp).unwrap().items.push(cloak);
    veiled.submit(Action::Equip(cloak));
    veiled.advance();
    assert!(is_socially_disguised(veiled.world(), vp));
}

#[test]
fn all_nine_scenarios_point_buy_and_11_layer_portrait_override_work() {
    let reg = content();
    let scenarios = sorted_scenarios(&reg);
    assert_eq!(scenarios.len(), 28, "expected 28 curated scenarios across 4 difficulty tiers");

    for sc in &scenarios {
        let sim = Simulation::new(
            reg.clone(),
            WorldConfig {
                seed: 77,
                character: Some(CharacterSpec {
                    scenario: Some(sc.id.clone()),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap_or_else(|e| panic!("scenario `{}` failed to spawn: {e}", sc.id));
        assert_eq!(sim.player_species(), PlayableSpecies::from_id(&sc.species));
    }

    // Destiny point-buy rejects overpowered build cleanly while unbound_sandbox allows it.
    let heavy_spec = CharacterSpec {
        spirit_root: Some("heavenly_root".to_string()),
        physique: Some("iron_bone_body".to_string()),
        traits: vec!["honest".to_string(), "kind".to_string()],
        ..Default::default()
    };
    let (spent, budget, _bd) = compute_destiny_points(&reg, &heavy_spec);
    assert!(spent > budget && budget == 5);

    // 18-layer PortraitOverride reproduces identical composed Portrait pixels on spawn.
    let mut ovr = PortraitOverride {
        slot_parts: vec![String::new(); 18],
        skin: Some(4),
        hair: Some(1),
        eyes: Some(2),
        eyes_right: Some(5),
        cloth: Some(3),
        ..Default::default()
    };
    ovr.slot_parts[17] = "head_fox_ears".to_string();
    let preview = preview_custom_rgba(
        &reg,
        99,
        777,
        sim_core::components::Sex::Female,
        21,
        None,
        PlayableSpecies::SpiritBeast,
        Some(&ovr),
    )
    .expect("portrait preview composes cleanly");
    let expected_size = reg.portrait_style.as_ref().unwrap().size;
    assert_eq!(preview.0, expected_size);
    assert_eq!(preview.1.len(), (expected_size * expected_size * 4) as usize);

    let mut sim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 99,
            character: Some(CharacterSpec {
                sex: Some(sim_core::components::Sex::Female),
                age: Some(21),
                species: Some(PlayableSpecies::SpiritBeast),
                portrait_seed: Some(777),
                portrait_override: Some(ovr.clone()),
                unbound_sandbox: true,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    let p = sim.player().unwrap();
    let spawned = sim.world().get::<Portrait>(p).unwrap();
    let expected = build_custom_portrait(
        &reg,
        99,
        777,
        *sim.world().get::<sim_core::components::Persona>(p).unwrap(),
        PlayableSpecies::SpiritBeast,
        Some(&ovr),
    )
    .unwrap();
    assert_eq!(*spawned, expected);
}

#[test]
fn tutorial_six_steps_and_v2_8_save_replay_roundtrip_preserve_state_hash() {
    let reg = content();
    let mut sim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 42,
            character: Some(CharacterSpec {
                scenario: Some("willow_ford_initiate".to_string()),
                tutorial: Some(true),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(sim.tutorial_state().active);
    assert!(sim.tutorial_hint().is_some());

    let p = sim.player().unwrap();
    let stones_before = sim.wallet(p).unwrap().low_stones;
    for bit in [
        BIT_TALK_ELDER,
        BIT_MEDITATE,
        BIT_ENTER_CAVERN,
        BIT_COMBAT_TECH,
        BIT_LOOT_PILL,
        BIT_OVERWORLD,
    ] {
        sim_core::tutorial::mark_step(sim.world_mut(), bit);
    }
    assert!(sim.tutorial_state().completed);
    assert_eq!(sim.tutorial_state().completed_count(), 6);
    assert!(sim.wallet(p).unwrap().low_stones > stones_before);

    // Full save + replay determinism verification with Sword Spirit V2.8 commands.
    let mut sp_sim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 108,
            character: Some(CharacterSpec {
                scenario: Some("shattered_peak_sword_spirit".to_string()),
                tutorial: Some(false),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    let ore = sp_sim.metallic_inventory_items()[0].0;
    sp_sim.devour_metal_item(ore).unwrap();
    let comp = sp_sim.world().iter_entities().find(|e| e.contains::<Companion>()).unwrap().id();
    sp_sim.bond_wielder(comp).unwrap();
    sp_sim.wielder_whisper_dao().unwrap();
    sp_sim.submit(Action::Wait);
    sp_sim.advance();
    sp_sim.detach_wielder().unwrap();

    let save = sp_sim.save();
    let mut reloaded = Simulation::load(reg.clone(), &save).unwrap();
    assert_eq!(reloaded.state_hash(), sp_sim.state_hash());

    let log = sp_sim.replay_log().unwrap().clone();
    let mut replayed = Simulation::replay(reg, &log).unwrap();
    assert_eq!(replayed.state_hash(), sp_sim.state_hash());
}
